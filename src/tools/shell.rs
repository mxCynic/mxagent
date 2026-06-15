use std::process::Command;

use crate::{
    PermissionDecision, PermissionPolicy, Tool, ToolCall, ToolError, ToolResult, ToolSpec,
};

pub struct ShellTool {
    policy: PermissionPolicy,
}

impl ShellTool {
    pub fn new(policy: PermissionPolicy) -> Self {
        Self { policy }
    }
}

impl Tool for ShellTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec::new(
            "shell",
            "Run a shell command in the workspace sandbox; elevated commands require user approval",
        )
        .parameter("command", "command to execute")
    }

    fn execute(&self, call: &ToolCall) -> Result<ToolResult, ToolError> {
        let command = super::registry::required_arg(&call.arguments, "command")?;
        match self.policy.check_shell(command) {
            PermissionDecision::Allow => {}
            PermissionDecision::Request(request) => {
                return Err(ToolError::PermissionRequired(request));
            }
            PermissionDecision::Deny(reason) => return Err(ToolError::PermissionDenied(reason)),
        }

        let output = Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(self.policy.workspace_root())
            .output()
            .map_err(|err| ToolError::Failed(err.to_string()))?;

        let mut content = String::new();
        if !output.stdout.is_empty() {
            content.push_str(&String::from_utf8_lossy(&output.stdout));
        }
        if !output.stderr.is_empty() {
            content.push_str(&String::from_utf8_lossy(&output.stderr));
        }
        if !output.status.success() {
            content.push_str(&format!("exit status: {}", output.status));
        }

        Ok(ToolResult::new(call.id.clone(), content))
    }
}
