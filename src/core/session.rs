use crate::{Message, MessageRole, PromptCatalog};

pub trait Session {
    fn messages(&self) -> &[Message];
    fn replace_messages(&mut self, messages: Vec<Message>);
    fn push(&mut self, message: Message);

    fn compact_context(&mut self, keep_recent: usize) -> CompactStats {
        let original_count = self.messages().len();
        let mut system_messages = Vec::new();
        let mut compacted = Vec::new();
        let mut recent_plain = Vec::new();

        for message in self.messages() {
            match message.role {
                MessageRole::System => system_messages.push(message.clone()),
                MessageRole::User | MessageRole::Assistant
                    if message.tool_calls.is_empty() && message.tool_call_id.is_none() =>
                {
                    compacted.push(message.clone());
                }
                MessageRole::User | MessageRole::Assistant | MessageRole::Tool => {
                    compacted.push(message.clone());
                }
            }
        }

        while recent_plain.len() < keep_recent {
            let Some(message) = compacted.pop() else {
                break;
            };
            if matches!(message.role, MessageRole::User | MessageRole::Assistant)
                && message.tool_calls.is_empty()
                && message.tool_call_id.is_none()
            {
                recent_plain.push(message);
            }
        }
        recent_plain.reverse();

        let mut next_messages = system_messages;
        if !compacted.is_empty() {
            next_messages.push(Message::system(compaction_summary(&compacted)));
        }
        next_messages.extend(recent_plain);

        let new_count = next_messages.len();
        self.replace_messages(next_messages);

        CompactStats {
            before: original_count,
            after: new_count,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompactStats {
    pub before: usize,
    pub after: usize,
}

impl CompactStats {
    pub fn removed(self) -> usize {
        self.before.saturating_sub(self.after)
    }
}

#[derive(Clone, Debug, Default)]
pub struct InMemorySession {
    messages: Vec<Message>,
}

impl InMemorySession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_system_prompt(prompt: impl Into<String>) -> Self {
        let mut session = Self::new();
        session.push(Message::system(prompt));
        session
    }
}

impl Session for InMemorySession {
    fn messages(&self) -> &[Message] {
        &self.messages
    }

    fn replace_messages(&mut self, messages: Vec<Message>) {
        self.messages = messages;
    }

    fn push(&mut self, message: Message) {
        self.messages.push(message);
    }
}

fn compaction_summary(messages: &[Message]) -> String {
    let prompts = PromptCatalog::builtin();
    let mut summary = prompts.context_summary_header().to_string();
    summary.push('\n');

    for message in messages {
        let role = match message.role {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::Tool => "tool",
        };
        let content = message.content.replace('\n', " ");
        let truncated = truncate_chars(&content, 240);
        summary.push_str("- ");
        summary.push_str(role);
        summary.push_str(": ");
        summary.push_str(&truncated);
        if !message.tool_calls.is_empty() {
            summary.push_str(prompts.tool_calls_note());
        }
        summary.push('\n');
    }

    summary
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    let mut output = String::new();
    for (index, ch) in value.chars().enumerate() {
        if index >= max_chars {
            output.push_str("...");
            break;
        }
        output.push(ch);
    }
    output
}

#[cfg(test)]
mod tests {
    use crate::{Message, Session};

    use super::InMemorySession;

    #[test]
    fn compacts_older_messages_and_keeps_recent_plain_turns() {
        let mut session = InMemorySession::with_system_prompt("system");
        session.push(Message::user("old question"));
        session.push(Message::assistant("old answer"));
        session.push(Message::user("recent question"));
        session.push(Message::assistant("recent answer"));

        let stats = session.compact_context(2);

        assert_eq!(stats.before, 5);
        assert_eq!(stats.after, 4);
        assert!(session.messages()[1].content.contains("old question"));
        assert_eq!(session.messages()[2].content, "recent question");
        assert_eq!(session.messages()[3].content, "recent answer");
    }
}
