use crate::{
    Message, PermissionRequest, PromptCatalog, Provider, ProviderRequest, ProviderResponse,
    Session, ToolError, ToolRegistry,
};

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
            system_prompt: PromptCatalog::builtin().system_prompt().to_string(),
            max_tool_rounds: 8,
        }
    }
}

#[derive(Debug)]
pub enum AgentError {
    Provider(String),
    PermissionRequired(PermissionRequest),
    TooManyToolRounds,
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Provider(reason) => write!(f, "provider failed: {reason}"),
            Self::PermissionRequired(request) => write!(f, "{request}"),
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

    pub fn compact_context(&mut self, keep_recent: usize) -> crate::CompactStats {
        self.session.compact_context(keep_recent)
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
        if response.tool_calls.is_empty() {
            if let Some(content) = response.message {
                self.session.push(Message::assistant(content));
            }
            return Ok(());
        }

        self.session.push(Message::assistant_tool_calls(
            response.message.unwrap_or_default(),
            response.tool_calls.clone(),
        ));

        for call in response.tool_calls {
            let result = match self.tools.execute(&call) {
                Ok(result) => result,
                Err(ToolError::PermissionRequired(request)) => {
                    return Err(AgentError::PermissionRequired(request));
                }
                Err(err) => crate::ToolResult::new(call.id.clone(), format!("tool error: {err}")),
            };
            self.session.push(Message::tool_result(result));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{
        Agent, AgentError, InMemorySession, MockProvider, PermissionRequest, ProviderResponse,
        Tool, ToolCall, ToolError, ToolRegistry, ToolResult, ToolSpec,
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

    struct PermissionTool;

    impl Tool for PermissionTool {
        fn spec(&self) -> ToolSpec {
            ToolSpec::new("permission_tool", "requires permission")
        }

        fn execute(&self, _call: &ToolCall) -> Result<ToolResult, ToolError> {
            Err(ToolError::PermissionRequired(PermissionRequest::new(
                "elevated shell command",
                "command needs permissions outside the default sandbox: sudo true",
            )))
        }
    }

    #[test]
    fn default_prompt_declares_general_agent_identity() {
        let config = crate::AgentConfig::default();

        assert!(
            config
                .system_prompt
                .contains("general-purpose agent assistant")
        );
        assert!(config.system_prompt.contains("not your role"));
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

    #[test]
    fn stops_when_tool_requires_permission() {
        let call = ToolCall {
            id: "call-1".to_string(),
            name: "permission_tool".to_string(),
            arguments: BTreeMap::new(),
        };
        let provider = MockProvider::new([ProviderResponse::tool_calls(vec![call])]);
        let mut tools = ToolRegistry::new();
        tools.register(PermissionTool);
        let mut agent = Agent::new(provider, tools, InMemorySession::new());

        let err = agent.user_turn("restart nginx").unwrap_err();

        assert!(matches!(
            err,
            AgentError::PermissionRequired(PermissionRequest { operation, .. })
                if operation == "elevated shell command"
        ));
    }
}
