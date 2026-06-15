use serde::Deserialize;

const SYSTEM_PROMPTS: &str = include_str!("../../prompts/system.toml");
const COMMAND_PROMPTS: &str = include_str!("../../prompts/commands.toml");
const CONTEXT_PROMPTS: &str = include_str!("../../prompts/context.toml");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromptCatalog {
    system: SystemPrompts,
    commands: CommandPrompts,
    context: ContextPrompts,
}

impl PromptCatalog {
    pub fn builtin() -> Self {
        Self {
            system: parse_section::<SystemFile>(SYSTEM_PROMPTS).system,
            commands: parse_section::<CommandFile>(COMMAND_PROMPTS).commands,
            context: parse_section::<ContextFile>(CONTEXT_PROMPTS).context,
        }
    }

    pub fn system_prompt(&self) -> &str {
        self.system.default.trim()
    }

    pub fn command_help(&self) -> &str {
        self.commands.help.trim()
    }

    pub fn compact_success(&self, before: usize, after: usize, removed: usize) -> String {
        self.commands
            .compact_success
            .replace("{before}", &before.to_string())
            .replace("{after}", &after.to_string())
            .replace("{removed}", &removed.to_string())
    }

    pub fn unknown_command(&self, command: &str) -> String {
        self.commands.unknown.replace("{command}", command)
    }

    pub fn context_summary_header(&self) -> &str {
        &self.context.summary_header
    }

    pub fn tool_calls_note(&self) -> &str {
        &self.context.tool_calls_note
    }
}

impl Default for PromptCatalog {
    fn default() -> Self {
        Self::builtin()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct SystemFile {
    system: SystemPrompts,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct SystemPrompts {
    default: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct CommandFile {
    commands: CommandPrompts,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct CommandPrompts {
    help: String,
    compact_success: String,
    unknown: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct ContextFile {
    context: ContextPrompts,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct ContextPrompts {
    summary_header: String,
    tool_calls_note: String,
}

fn parse_section<T>(content: &str) -> T
where
    T: for<'de> Deserialize<'de>,
{
    toml::from_str(content).expect("built-in prompt TOML must be valid")
}

#[cfg(test)]
mod tests {
    use super::PromptCatalog;

    #[test]
    fn loads_builtin_system_prompt() {
        let prompts = PromptCatalog::builtin();

        assert!(
            prompts
                .system_prompt()
                .contains("general-purpose agent assistant")
        );
    }

    #[test]
    fn formats_compact_success_prompt() {
        let prompts = PromptCatalog::builtin();

        assert_eq!(
            prompts.compact_success(10, 4, 6),
            "Context compacted: 10 messages -> 4 messages (removed 6)."
        );
    }
}
