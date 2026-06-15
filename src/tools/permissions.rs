use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PermissionDecision {
    Allow,
    Request(PermissionRequest),
    Deny(String),
}

impl PermissionDecision {
    pub fn into_result(self) -> Result<(), String> {
        match self {
            Self::Allow => Ok(()),
            Self::Request(request) => Err(request.to_string()),
            Self::Deny(reason) => Err(reason),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PermissionRequest {
    pub operation: String,
    pub reason: String,
}

impl PermissionRequest {
    pub fn new(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            operation: operation.into(),
            reason: reason.into(),
        }
    }
}

impl std::fmt::Display for PermissionRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} requires approval: {}", self.operation, self.reason)
    }
}

#[derive(Clone, Debug)]
pub struct PermissionPolicy {
    workspace_root: PathBuf,
    allow_elevated: bool,
}

impl PermissionPolicy {
    pub fn workspace(root: impl Into<PathBuf>) -> Self {
        Self {
            workspace_root: root.into(),
            allow_elevated: false,
        }
    }

    pub fn with_elevated_permissions(mut self, allow_elevated: bool) -> Self {
        self.allow_elevated = allow_elevated;
        self
    }

    pub fn check_path(&self, path: &Path) -> PermissionDecision {
        let full_path = self.full_path(path);

        if full_path.starts_with(&self.workspace_root) || self.allow_elevated {
            PermissionDecision::Allow
        } else {
            PermissionDecision::Request(PermissionRequest::new(
                "filesystem access",
                format!("path escapes workspace: {}", full_path.to_string_lossy()),
            ))
        }
    }

    pub fn resolve_path(&self, path: &Path) -> Result<PathBuf, PermissionRequest> {
        match self.check_path(path) {
            PermissionDecision::Allow => Ok(self.full_path(path)),
            PermissionDecision::Request(request) => Err(request),
            PermissionDecision::Deny(reason) => Err(PermissionRequest::new(
                "filesystem access",
                format!("denied: {reason}"),
            )),
        }
    }

    pub fn check_shell(&self, command: &str) -> PermissionDecision {
        let denied = ["mkfs", "dd if=", "dd of=", ":(){", "chmod -R /"];
        if denied.iter().any(|needle| command.contains(needle)) {
            return PermissionDecision::Deny(format!("blocked destructive command: {command}"));
        }

        let elevated = [
            "sudo ",
            "su ",
            "doas ",
            "rm -rf",
            "chmod -R",
            "chown -R",
            "mount ",
            "umount ",
            "systemctl ",
            "journalctl ",
            "nix-env ",
            "pacman ",
            "apt ",
            "dnf ",
        ];
        if elevated.iter().any(|needle| command.contains(needle)) {
            if self.allow_elevated {
                return PermissionDecision::Allow;
            }

            return PermissionDecision::Request(PermissionRequest::new(
                "elevated shell command",
                format!("command needs permissions outside the default sandbox: {command}"),
            ));
        }

        PermissionDecision::Allow
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    fn full_path(&self, path: &Path) -> PathBuf {
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.workspace_root.join(path)
        };

        normalize_path(&joined)
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Normal(part) => normalized.push(part),
            Component::RootDir | Component::Prefix(_) => normalized.push(component.as_os_str()),
        }
    }
    normalized
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{PermissionDecision, PermissionPolicy, PermissionRequest};

    #[test]
    fn requests_approval_for_paths_that_escape_workspace() {
        let policy = PermissionPolicy::workspace("/workspace/project");

        assert_eq!(
            policy.check_path(Path::new("../secret")),
            PermissionDecision::Request(PermissionRequest::new(
                "filesystem access",
                "path escapes workspace: /workspace/secret",
            ))
        );
    }

    #[test]
    fn allows_normalized_paths_inside_workspace() {
        let policy = PermissionPolicy::workspace("/workspace/project");

        assert_eq!(
            policy.check_path(Path::new("src/../Cargo.toml")),
            PermissionDecision::Allow
        );
    }

    #[test]
    fn requests_approval_for_elevated_shell_commands() {
        let policy = PermissionPolicy::workspace("/workspace/project");

        assert_eq!(
            policy.check_shell("sudo systemctl restart nginx"),
            PermissionDecision::Request(PermissionRequest::new(
                "elevated shell command",
                "command needs permissions outside the default sandbox: sudo systemctl restart nginx",
            ))
        );
    }

    #[test]
    fn allows_normal_shell_commands_in_default_sandbox() {
        let policy = PermissionPolicy::workspace("/workspace/project");

        assert_eq!(policy.check_shell("cargo test"), PermissionDecision::Allow);
    }
}
