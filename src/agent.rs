use crate::{Message, Provider, ProviderRequest, ProviderResponse, Session, ToolRegistry};

pub struct Agent<P, S> {
    provider: P,
    tools: ToolRegistry,
    session: S,
    config: AgentConfig,
}

#[derive(Clone, Debug)]
pub struct AgentConfig {
    pub system_prompt: String,
    pub max_tool_rounds: usize,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            system_prompt: "You are a small Rust coding agent. Use tools when needed.".to_string(),
            max_tool_rounds: 8,
        }
    }
}

#[derive(Debug)]
pub enum AgentError {
    Provider(String),
    TooManyToolRounds,
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Provider(reason) => write!(f, "provider failed: {reason}"),
            Self::TooManyToolRounds => write!(f, "agent exceeded max tool rounds"),
        }
    }
}

impl std::error::Error for AgentError {}

impl<P, S> Agent<P, S>
where
    P: Provider,
    S: Session,
{
    pub fn new(provider: P, tools: ToolRegistry, session: S) -> Self {
        Self {
            provider,
            tools,
            session,
            config: AgentConfig::default(),
        }
    }

    pub fn with_config(mut self, config: AgentConfig) -> Self {
        self.config = config;
        self
    }

    pub fn user_turn(&mut self, input: impl Into<String>) -> Result<String, AgentError> {
        self.session.push(Message::user(input));
        self.run()
    }

    pub fn messages(&self) -> &[Message] {
        self.session.messages()
    }

    fn run(&mut self) -> Result<String, AgentError> {
        let tool_specs = self.tools.specs();

        for _ in 0..self.config.max_tool_rounds {
            let response = self
                .provider
                .complete(ProviderRequest {
                    messages: self.session.messages(),
                    tools: &tool_specs,
                })
                .map_err(AgentError::Provider)?;

            if response.is_done() {
                let content = response.message.unwrap_or_default();
                self.session.push(Message::assistant(content.clone()));
                return Ok(content);
            }

            self.apply_tool_calls(response)?;
        }

        Err(AgentError::TooManyToolRounds)
    }

    fn apply_tool_calls(&mut self, response: ProviderResponse) -> Result<(), AgentError> {
        if let Some(content) = response.message {
            self.session.push(Message::assistant(content));
        }

        for call in response.tool_calls {
            let result = self.tools.execute(&call).unwrap_or_else(|err| {
                crate::ToolResult::new(call.id.clone(), format!("tool error: {err}"))
            });
            self.session.push(Message::tool_result(result));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{
        Agent, InMemorySession, MockProvider, ProviderResponse, Tool, ToolCall, ToolError,
        ToolRegistry, ToolResult, ToolSpec,
    };

    struct EchoTool;

    impl Tool for EchoTool {
        fn spec(&self) -> ToolSpec {
            ToolSpec::new("echo", "echo a value").parameter("value", "value to echo")
        }

        fn execute(&self, call: &ToolCall) -> Result<ToolResult, ToolError> {
            Ok(ToolResult::new(
                call.id.clone(),
                call.arguments.get("value").cloned().unwrap_or_default(),
            ))
        }
    }

    #[test]
    fn runs_tool_calls_until_provider_returns_message() {
        let call = ToolCall {
            id: "call-1".to_string(),
            name: "echo".to_string(),
            arguments: BTreeMap::from([("value".to_string(), "done".to_string())]),
        };
        let provider = MockProvider::new([
            ProviderResponse::tool_calls(vec![call]),
            ProviderResponse::message("final answer"),
        ]);
        let mut tools = ToolRegistry::new();
        tools.register(EchoTool);
        let mut agent = Agent::new(provider, tools, InMemorySession::new());

        let answer = agent.user_turn("hello").unwrap();

        assert_eq!(answer, "final answer");
        assert!(
            agent
                .messages()
                .iter()
                .any(|message| message.content == "done")
        );
    }
}
