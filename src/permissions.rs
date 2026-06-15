use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PermissionDecision {
    Allow,
    Deny(String),
}

impl PermissionDecision {
    pub fn into_result(self) -> Result<(), String> {
        match self {
            Self::Allow => Ok(()),
            Self::Deny(reason) => Err(reason),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PermissionPolicy {
    workspace_root: PathBuf,
    allow_shell: bool,
}

impl PermissionPolicy {
    pub fn workspace(root: impl Into<PathBuf>) -> Self {
        Self {
            workspace_root: root.into(),
            allow_shell: false,
        }
    }

    pub fn with_shell(mut self, allow_shell: bool) -> Self {
        self.allow_shell = allow_shell;
        self
    }

    pub fn check_path(&self, path: &Path) -> PermissionDecision {
        let full_path = self.full_path(path);

        if full_path.starts_with(&self.workspace_root) {
            PermissionDecision::Allow
        } else {
            PermissionDecision::Deny(format!(
                "path escapes workspace: {}",
                full_path.to_string_lossy()
            ))
        }
    }

    pub fn resolve_path(&self, path: &Path) -> Result<PathBuf, String> {
        self.check_path(path).into_result()?;
        Ok(self.full_path(path))
    }

    pub fn check_shell(&self, command: &str) -> PermissionDecision {
        if !self.allow_shell {
            return PermissionDecision::Deny("shell execution is disabled".to_string());
        }

        let denied = ["rm ", "sudo ", "mkfs", "dd ", ":(){", "chmod -R"];
        if denied.iter().any(|needle| command.contains(needle)) {
            return PermissionDecision::Deny(format!("blocked risky command: {command}"));
        }

        PermissionDecision::Allow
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

    use super::{PermissionDecision, PermissionPolicy};

    #[test]
    fn denies_paths_that_escape_workspace() {
        let policy = PermissionPolicy::workspace("/workspace/project");

        assert_eq!(
            policy.check_path(Path::new("../secret")),
            PermissionDecision::Deny("path escapes workspace: /workspace/secret".to_string())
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
}
