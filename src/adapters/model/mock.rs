//! Mock 模型适配器：确定性回显，两段增量输出。
//! 仅用于离线开发与测试（F-10 契约录制的替代物，M0 阶段）；
//! 不得作为任何验收依据（testing.md §1）。

use async_trait::async_trait;

use crate::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};

pub struct MockAdapter {
    /// 每次调用递增，便于测试断言多轮行为
    counter: std::sync::atomic::AtomicU32,
}

impl MockAdapter {
    pub fn new() -> Self {
        Self {
            counter: std::sync::atomic::AtomicU32::new(0),
        }
    }

    pub fn calls(&self) -> u32 {
        self.counter.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl Default for MockAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ChatModel for MockAdapter {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        self.counter
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let last_user = req
            .messages
            .iter()
            .rev()
            .find(|m| m.role == crate::ports::chat_model::Role::User)
            .map(|m| m.content.clone())
            .unwrap_or_default();
        // 模拟流式：两段增量
        sink("[mock] ".to_string());
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        sink(format!("echo: {last_user}"));
        Ok(FinishReason::Stop)
    }

    fn capabilities(&self) -> ModelCapabilities {
        ModelCapabilities {
            chat: true,
            streaming: true,
            tool_calls: false,
            context_window: 8192,
            multimodal_input: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::chat_model::{ChatMessage, Role};
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn mock_streams_and_echoes_last_user_turn() {
        let adapter = MockAdapter::new();
        let collected = Arc::new(Mutex::new(String::new()));
        let sink_ref = collected.clone();
        let mut sink = move |delta: String| {
            sink_ref.lock().unwrap().push_str(&delta);
        };
        let req = ModelRequest {
            model_ref: "mock".into(),
            messages: vec![
                ChatMessage {
                    role: Role::System,
                    content: "persona".into(),
                },
                ChatMessage {
                    role: Role::User,
                    content: "你好".into(),
                },
            ],
            max_output_tokens: 256,
            temperature: 0.0,
        };
        let finish = adapter.complete(&req, &mut sink).await.unwrap();
        assert_eq!(finish, FinishReason::Stop);
        assert_eq!(collected.lock().unwrap().as_str(), "[mock] echo: 你好");
        assert_eq!(adapter.calls(), 1);
    }
}
