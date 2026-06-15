use std::collections::BTreeMap;

use crate::{PermissionRequest, ToolCall, ToolResult};

pub trait Tool {
    fn spec(&self) -> ToolSpec;
    fn execute(&self, call: &ToolCall) -> Result<ToolResult, ToolError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Vec<ToolParameter>,
}

impl ToolSpec {
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            parameters: Vec::new(),
        }
    }

    pub fn parameter(mut self, name: impl Into<String>, description: impl Into<String>) -> Self {
        self.parameters.push(ToolParameter {
            name: name.into(),
            description: description.into(),
            required: true,
        });
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolParameter {
    pub name: String,
    pub description: String,
    pub required: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub enum ToolError {
    MissingArgument(String),
    PermissionRequired(PermissionRequest),
    PermissionDenied(String),
    Failed(String),
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingArgument(name) => write!(f, "missing tool argument: {name}"),
            Self::PermissionRequired(request) => write!(f, "permission required: {request}"),
            Self::PermissionDenied(reason) => write!(f, "permission denied: {reason}"),
            Self::Failed(reason) => write!(f, "tool failed: {reason}"),
        }
    }
}

impl std::error::Error for ToolError {}

#[derive(Default)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Box<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<T>(&mut self, tool: T)
    where
        T: Tool + 'static,
    {
        self.tools.insert(tool.spec().name, Box::new(tool));
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools.values().map(|tool| tool.spec()).collect()
    }

    pub fn execute(&self, call: &ToolCall) -> Result<ToolResult, ToolError> {
        let Some(tool) = self.tools.get(&call.name) else {
            return Err(ToolError::Failed(format!("unknown tool: {}", call.name)));
        };

        tool.execute(call)
    }
}

pub(crate) fn required_arg<'a>(
    args: &'a BTreeMap<String, String>,
    name: &str,
) -> Result<&'a str, ToolError> {
    args.get(name)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ToolError::MissingArgument(name.to_string()))
}
