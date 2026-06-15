use std::path::Path;

use crate::{PermissionPolicy, Tool, ToolCall, ToolError, ToolResult, ToolSpec};

pub struct ReadFileTool {
    policy: PermissionPolicy,
}

impl ReadFileTool {
    pub fn new(policy: PermissionPolicy) -> Self {
        Self { policy }
    }
}

impl Tool for ReadFileTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec::new("read_file", "Read a UTF-8 file inside the workspace")
            .parameter("path", "workspace-relative file path")
    }

    fn execute(&self, call: &ToolCall) -> Result<ToolResult, ToolError> {
        let path = super::registry::required_arg(&call.arguments, "path")?;
        let path = self
            .policy
            .resolve_path(Path::new(path))
            .map_err(ToolError::PermissionRequired)?;
        let content = std::fs::read_to_string(&path)
            .map_err(|err| ToolError::Failed(format!("{}: {err}", path.to_string_lossy())))?;
        Ok(ToolResult::new(call.id.clone(), content))
    }
}

pub struct WriteFileTool {
    policy: PermissionPolicy,
}

impl WriteFileTool {
    pub fn new(policy: PermissionPolicy) -> Self {
        Self { policy }
    }
}

impl Tool for WriteFileTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec::new("write_file", "Write a UTF-8 file inside the workspace")
            .parameter("path", "workspace-relative file path")
            .parameter("content", "complete file content")
    }

    fn execute(&self, call: &ToolCall) -> Result<ToolResult, ToolError> {
        let path = super::registry::required_arg(&call.arguments, "path")?;
        let content = super::registry::required_arg(&call.arguments, "content")?;
        let path = self
            .policy
            .resolve_path(Path::new(path))
            .map_err(ToolError::PermissionRequired)?;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| ToolError::Failed(format!("{}: {err}", parent.display())))?;
        }
        std::fs::write(&path, content)
            .map_err(|err| ToolError::Failed(format!("{}: {err}", path.display())))?;
        Ok(ToolResult::new(
            call.id.clone(),
            format!("wrote {}", path.to_string_lossy()),
        ))
    }
}
