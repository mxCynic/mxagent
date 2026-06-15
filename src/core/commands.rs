#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlashCommand {
    Compact,
    Help,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlashCommandParse {
    NotCommand,
    Command(SlashCommand),
    Unknown(String),
}

impl SlashCommand {
    pub fn parse(input: &str) -> SlashCommandParse {
        let trimmed = input.trim();
        if !trimmed.starts_with('/') {
            return SlashCommandParse::NotCommand;
        }

        let name = trimmed
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_start_matches('/');

        match name {
            "compact" => SlashCommandParse::Command(Self::Compact),
            "help" => SlashCommandParse::Command(Self::Help),
            "" => SlashCommandParse::Unknown(trimmed.to_string()),
            other => SlashCommandParse::Unknown(format!("/{other}")),
        }
    }

    pub fn help_text() -> &'static str {
        "/compact  Compress older conversation context\n/help     Show available commands\n/exit     Quit mxagent"
    }
}

#[cfg(test)]
mod tests {
    use super::{SlashCommand, SlashCommandParse};

    #[test]
    fn parses_compact_command() {
        assert_eq!(
            SlashCommand::parse("/compact"),
            SlashCommandParse::Command(SlashCommand::Compact)
        );
    }

    #[test]
    fn ignores_normal_messages() {
        assert_eq!(SlashCommand::parse("hello"), SlashCommandParse::NotCommand);
    }
}
