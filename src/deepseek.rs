use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Message, MessageRole, ModelConfig, Provider, ProviderRequest, ProviderResponse, ToolCall,
    ToolSpec,
};

pub struct DeepSeekProvider {
    config: ModelConfig,
}

impl DeepSeekProvider {
    pub fn new(config: ModelConfig) -> Self {
        Self { config }
    }

    fn endpoint(&self) -> String {
        let base_url = self
            .config
            .base_url
            .as_deref()
            .unwrap_or("https://api.deepseek.com")
            .trim_end_matches('/');
        format!("{base_url}/chat/completions")
    }
}

impl Provider for DeepSeekProvider {
    fn complete(&mut self, request: ProviderRequest<'_>) -> Result<ProviderResponse, String> {
        let api_key = self
            .config
            .resolved_api_key()
            .ok_or_else(|| "missing DeepSeek API key".to_string())?;

        let body = ChatCompletionRequest::from_parts(&self.config, request);
        let response = ureq::post(&self.endpoint())
            .set("Authorization", &format!("Bearer {api_key}"))
            .set("Content-Type", "application/json")
            .send_json(serde_json::to_value(body).map_err(|err| err.to_string())?)
            .map_err(|err| err.to_string())?;

        let completion: ChatCompletionResponse =
            response.into_json().map_err(|err| err.to_string())?;
        completion.into_provider_response()
    }
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ApiMessage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<ApiTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

impl ChatCompletionRequest {
    fn from_parts(config: &ModelConfig, request: ProviderRequest<'_>) -> Self {
        Self {
            model: config.model.clone(),
            messages: request.messages.iter().map(ApiMessage::from).collect(),
            tools: request.tools.iter().map(ApiTool::from).collect(),
            temperature: config.temperature,
            max_tokens: config.max_tokens,
        }
    }
}

#[derive(Debug, Serialize)]
struct ApiMessage {
    role: &'static str,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_calls: Vec<ApiToolCall>,
}

impl From<&Message> for ApiMessage {
    fn from(message: &Message) -> Self {
        Self {
            role: match message.role {
                MessageRole::System => "system",
                MessageRole::User => "user",
                MessageRole::Assistant => "assistant",
                MessageRole::Tool => "tool",
            },
            content: message.content.clone(),
            tool_call_id: message.tool_call_id.clone(),
            tool_calls: message.tool_calls.iter().map(ApiToolCall::from).collect(),
        }
    }
}

#[derive(Debug, Serialize)]
struct ApiTool {
    #[serde(rename = "type")]
    kind: &'static str,
    function: ApiFunction,
}

impl From<&ToolSpec> for ApiTool {
    fn from(spec: &ToolSpec) -> Self {
        Self {
            kind: "function",
            function: ApiFunction {
                name: spec.name.clone(),
                description: spec.description.clone(),
                parameters: ApiParameters::from(spec),
            },
        }
    }
}

#[derive(Debug, Serialize)]
struct ApiFunction {
    name: String,
    description: String,
    parameters: ApiParameters,
}

#[derive(Debug, Serialize)]
struct ApiParameters {
    #[serde(rename = "type")]
    kind: &'static str,
    properties: BTreeMap<String, ApiParameter>,
    required: Vec<String>,
}

impl From<&ToolSpec> for ApiParameters {
    fn from(spec: &ToolSpec) -> Self {
        let mut properties = BTreeMap::new();
        let mut required = Vec::new();

        for parameter in &spec.parameters {
            properties.insert(
                parameter.name.clone(),
                ApiParameter {
                    kind: "string",
                    description: parameter.description.clone(),
                },
            );
            if parameter.required {
                required.push(parameter.name.clone());
            }
        }

        Self {
            kind: "object",
            properties,
            required,
        }
    }
}

#[derive(Debug, Serialize)]
struct ApiParameter {
    #[serde(rename = "type")]
    kind: &'static str,
    description: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ApiToolCall {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    function: ApiToolCallFunction,
}

impl From<&ToolCall> for ApiToolCall {
    fn from(call: &ToolCall) -> Self {
        Self {
            id: call.id.clone(),
            kind: "function".to_string(),
            function: ApiToolCallFunction {
                name: call.name.clone(),
                arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
            },
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ApiToolCallFunction {
    name: String,
    arguments: String,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<Choice>,
}

impl ChatCompletionResponse {
    fn into_provider_response(self) -> Result<ProviderResponse, String> {
        let choice = self
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| "DeepSeek response had no choices".to_string())?;

        let tool_calls = choice
            .message
            .tool_calls
            .into_iter()
            .map(ToolCall::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(ProviderResponse {
            message: choice.message.content,
            tool_calls,
        })
    }
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ResponseMessage {
    content: Option<String>,
    #[serde(default)]
    tool_calls: Vec<ApiToolCall>,
}

impl TryFrom<ApiToolCall> for ToolCall {
    type Error = String;

    fn try_from(call: ApiToolCall) -> Result<Self, Self::Error> {
        let arguments = serde_json::from_str(&call.function.arguments)
            .map_err(|err| format!("invalid tool call arguments: {err}"))?;
        Ok(Self {
            id: call.id,
            name: call.function.name,
            arguments,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{Message, ModelConfig, ProviderRequest, ToolCall, ToolSpec};

    use super::{ApiMessage, ChatCompletionRequest};

    #[test]
    fn serializes_tools_as_openai_compatible_schema() {
        let spec = ToolSpec::new("read_file", "read a file").parameter("path", "file path");
        let request = ChatCompletionRequest::from_parts(
            &ModelConfig::deepseek(),
            ProviderRequest {
                messages: &[Message::user("read Cargo.toml")],
                tools: &[spec],
            },
        );
        let json = serde_json::to_value(request).unwrap();

        assert_eq!(json["model"], "deepseek-chat");
        assert_eq!(json["tools"][0]["type"], "function");
        assert_eq!(json["tools"][0]["function"]["name"], "read_file");
        assert_eq!(
            json["tools"][0]["function"]["parameters"]["required"][0],
            "path"
        );
    }

    #[test]
    fn serializes_assistant_tool_calls() {
        let call = ToolCall {
            id: "call-1".to_string(),
            name: "read_file".to_string(),
            arguments: BTreeMap::from([("path".to_string(), "Cargo.toml".to_string())]),
        };
        let message = Message::assistant_tool_calls("", vec![call]);
        let api_message = ApiMessage::from(&message);
        let json = serde_json::to_value(api_message).unwrap();

        assert_eq!(json["role"], "assistant");
        assert_eq!(json["tool_calls"][0]["function"]["name"], "read_file");
        assert_eq!(
            json["tool_calls"][0]["function"]["arguments"],
            r#"{"path":"Cargo.toml"}"#
        );
    }
}
