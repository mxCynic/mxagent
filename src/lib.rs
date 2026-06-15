mod agent;
mod config;
mod deepseek;
mod extension;
mod message;
mod permissions;
mod provider;
mod session;
mod tool;

pub mod tools;

pub use agent::{Agent, AgentConfig, AgentError};
pub use config::{Config, ConfigError, ModelConfig};
pub use deepseek::DeepSeekProvider;
pub use extension::{ExtensionPoint, ExtensionRegistry};
pub use message::{Message, MessageRole, ToolCall, ToolResult};
pub use permissions::{PermissionDecision, PermissionPolicy};
pub use provider::{MockProvider, Provider, ProviderRequest, ProviderResponse};
pub use session::{InMemorySession, Session};
pub use tool::{Tool, ToolError, ToolRegistry, ToolSpec};
