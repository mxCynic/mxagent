mod core;
mod model;
mod prompts;

pub mod tools;
pub mod ui;

pub use core::CompactStats;
pub use core::{
    Agent, AgentConfig, AgentError, ExtensionPoint, ExtensionRegistry, InMemorySession, Message,
    MessageRole, Session, SlashCommand, SlashCommandParse, ToolCall, ToolResult,
};
pub use model::{
    Config, ConfigError, DeepSeekProvider, MockProvider, ModelConfig, Provider, ProviderRequest,
    ProviderResponse,
};
pub use prompts::PromptCatalog;
pub use tools::{
    PermissionDecision, PermissionPolicy, PermissionRequest, Tool, ToolError, ToolRegistry,
    ToolSpec,
};
