//! Ollama 本地推理适配器（detailed-design §6.4/D4）：
//! POST {endpoint}/api/chat（NDJSON 流式：{"message":{"content":...},"done":bool}）。
//! 默认 endpoint http://127.0.0.1:11434，无鉴权。

use async_trait::async_trait;
use futures_util::StreamExt;

use crate::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};

pub const DEFAULT_ENDPOINT: &str = "http://127.0.0.1:11434";

pub struct OllamaAdapter {
    endpoint: String,
    client: reqwest::Client,
}

impl OllamaAdapter {
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl ChatModel for OllamaAdapter {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        let messages: Vec<serde_json::Value> = req
            .messages
            .iter()
            .map(|m| serde_json::json!({"role": m.role.as_str(), "content": m.content}))
            .collect();
        let body = serde_json::json!({
            "model": req.model_ref,
            "messages": messages,
            "stream": true,
        });
        let response = self
            .client
            .post(format!("{}/api/chat", self.endpoint))
            .json(&body)
            .send()
            .await
            .map_err(|e| ModelError::BackendUnavailable(format!("{e}（本地服务是否已启动？）")))?;
        if !response.status().is_success() {
            return match response.status().as_u16() {
                404 => Err(ModelError::ConfigMissing(format!(
                    "模型 {} 在 Ollama 中不存在（先 ollama pull）",
                    req.model_ref
                ))),
                s => Err(ModelError::BackendUnavailable(format!("HTTP {s}"))),
            };
        }

        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        while let Some(chunk) = stream
            .next()
            .await
            .transpose()
            .map_err(|e| ModelError::Transient(e.to_string()))?
        {
            buffer.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buffer.find('\n') {
                let line = buffer[..pos].trim_end_matches('\r').to_string();
                buffer.drain(..=pos);
                if let Some(content) = parse_ndjson_line(&line)? {
                    sink(content);
                }
            }
        }
        Ok(FinishReason::Stop)
    }

    fn capabilities(&self) -> ModelCapabilities {
        ModelCapabilities {
            chat: true,
            streaming: true,
            tool_calls: false,
            context_window: 0, // /api/show 探测随后续接入
            multimodal_input: false,
        }
    }
}

/// 解析一行 Ollama NDJSON；done=true 时返回 None。
pub fn parse_ndjson_line(line: &str) -> Result<Option<String>, ModelError> {
    if line.trim().is_empty() {
        return Ok(None);
    }
    let v: serde_json::Value =
        serde_json::from_str(line).map_err(|e| ModelError::InvalidResponse(e.to_string()))?;
    if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
        return Err(ModelError::BackendUnavailable(err.to_string()));
    }
    if v["done"].as_bool().unwrap_or(false) {
        return Ok(None);
    }
    Ok(Some(
        v["message"]["content"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ndjson_lines_parse_and_done_terminates() {
        let d = parse_ndjson_line(r#"{"message":{"content":"早上好"},"done":false}"#).unwrap();
        assert_eq!(d, Some("早上好".to_string()));
        assert_eq!(
            parse_ndjson_line(r#"{"done":true,"total_duration":1}"#).unwrap(),
            None
        );
        assert_eq!(
            crate::ports::chat_model::error_code(
                &parse_ndjson_line(r#"{"error":"model not found"}"#).unwrap_err()
            ),
            "E_BACKEND_UNAVAILABLE"
        );
    }
}
