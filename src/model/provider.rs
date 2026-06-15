use std::collections::VecDeque;

use crate::{Message, ToolCall, ToolSpec};

pub trait Provider {
    fn complete(&mut self, request: ProviderRequest<'_>) -> Result<ProviderResponse, String>;
}

impl<T> Provider for Box<T>
where
    T: Provider + ?Sized,
{
    fn complete(&mut self, request: ProviderRequest<'_>) -> Result<ProviderResponse, String> {
        (**self).complete(request)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProviderRequest<'a> {
    pub messages: &'a [Message],
    pub tools: &'a [ToolSpec],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderResponse {
    pub message: Option<String>,
    pub tool_calls: Vec<ToolCall>,
}

impl ProviderResponse {
    pub fn message(content: impl Into<String>) -> Self {
        Self {
            message: Some(content.into()),
            tool_calls: Vec::new(),
        }
    }

    pub fn tool_calls(tool_calls: Vec<ToolCall>) -> Self {
        Self {
            message: None,
            tool_calls,
        }
    }

    pub fn is_done(&self) -> bool {
        self.tool_calls.is_empty()
    }
}

#[derive(Default)]
pub struct MockProvider {
    responses: VecDeque<ProviderResponse>,
}

impl MockProvider {
    pub fn new(responses: impl IntoIterator<Item = ProviderResponse>) -> Self {
        Self {
            responses: responses.into_iter().collect(),
        }
    }
}

impl Provider for MockProvider {
    fn complete(&mut self, request: ProviderRequest<'_>) -> Result<ProviderResponse, String> {
        if let Some(response) = self.responses.pop_front() {
            return Ok(response);
        }

        let last = request
            .messages
            .iter()
            .rev()
            .find(|message| matches!(message.role, crate::MessageRole::User))
            .map(|message| message.content.as_str())
            .unwrap_or_default();

        Ok(ProviderResponse::message(format!(
            "Mock provider received: {last}"
        )))
    }
}
