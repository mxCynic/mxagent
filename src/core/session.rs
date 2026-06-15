use crate::Message;

pub trait Session {
    fn messages(&self) -> &[Message];
    fn push(&mut self, message: Message);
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

    fn push(&mut self, message: Message) {
        self.messages.push(message);
    }
}
