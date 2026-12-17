//! OpenAI 兼容 HTTP 适配器（detailed-design §6.4/D4）：
//! POST {endpoint}/chat/completions，SSE 流式（`data: {...}` / `data: [DONE]`）。
//! endpoint 应给出到 /v1 的 base（如 https://api.openai.com/v1）。

use async_trait::async_trait;
use futures_util::StreamExt;

use crate::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};

pub struct OpenAiAdapter {
    endpoint: String,
    /// 明文 API Key（决策 D17：来自工作区配置；不入日志/导出包）
    api_key: Option<String>,
    /// 供应商私有参数（深度合并进请求体；如 GLM thinking 开关）
    extra_json: Option<String>,
    client: reqwest::Client,
}

impl OpenAiAdapter {
    pub fn new(
        endpoint: impl Into<String>,
        api_key: Option<String>,
        extra_json: Option<String>,
    ) -> Self {
        Self {
            endpoint: endpoint.into(),
            api_key: api_key.filter(|s| !s.is_empty()),
            extra_json,
            client: reqwest::Client::new(),
        }
    }

    fn auth_header(&self) -> Option<String> {
        self.api_key.as_ref().map(|k| format!("Bearer {k}"))
    }

    fn map_status(status: u16) -> ModelError {
        match status {
            401 | 403 => ModelError::AuthFailed,
            429 => ModelError::RateLimit,
            _ => ModelError::BackendUnavailable(format!("HTTP {status}")),
        }
    }
}

#[async_trait]
impl ChatModel for OpenAiAdapter {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        let auth = self.auth_header();
        let messages: Vec<serde_json::Value> = req
            .messages
            .iter()
            .map(|m| serde_json::json!({"role": m.role.as_str(), "content": m.content}))
            .collect();
        let mut body = serde_json::json!({
            "model": req.model_ref,
            "messages": messages,
            "stream": true,
            "temperature": req.temperature,
            "max_tokens": req.max_output_tokens,
        });
        // 供应商私有参数深度合并（D17 决策附带：profile.extra_json）
        if let Some(extra) = &self.extra_json {
            if let Ok(serde_json::Value::Object(extra_map)) =
                serde_json::from_str::<serde_json::Value>(extra)
            {
                if let serde_json::Value::Object(body_map) = &mut body {
                    for (k, v) in extra_map {
                        body_map.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        let mut request = self
            .client
            .post(format!("{}/chat/completions", self.endpoint))
            .json(&body);
        if let Some(h) = auth {
            request = request.header("Authorization", h);
        }
        let response = request
            .send()
            .await
            .map_err(|e| ModelError::BackendUnavailable(e.to_string()))?;
        if !response.status().is_success() {
            return Err(Self::map_status(response.status().as_u16()));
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
                if let Some(content) = parse_sse_line(&line)? {
                    if !content.is_empty() {
                        sink(content);
                    }
                }
            }
        }
        Ok(FinishReason::Stop)
    }

    fn capabilities(&self) -> ModelCapabilities {
        ModelCapabilities {
            chat: true,
            streaming: true,
            // 工具调用解析随后续里程碑；如实声明
            tool_calls: false,
            context_window: 0, // 未知，由用户配置提供
            multimodal_input: false,
        }
    }
}

/// 解析一行 SSE：`data: {json}` → 增量文本；`[DONE]` → None 结束。
/// 纯函数便于契约测试（F-10）。
pub fn parse_sse_line(line: &str) -> Result<Option<String>, ModelError> {
    let Some(data) = line.strip_prefix("data: ") else {
        return Ok(None);
    };
    let data = data.trim();
    if data == "[DONE]" {
        return Ok(None);
    }
    let v: serde_json::Value =
        serde_json::from_str(data).map_err(|e| ModelError::InvalidResponse(e.to_string()))?;
    let content = v["choices"][0]["delta"]["content"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    Ok(Some(content))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_lines_parse_and_done_terminates() {
        let d = parse_sse_line(r#"data: {"choices":[{"delta":{"content":"你好"}}]}"#).unwrap();
        assert_eq!(d, Some("你好".to_string()));
        assert_eq!(parse_sse_line("data: [DONE]").unwrap(), None);
        assert_eq!(parse_sse_line(": keep-alive").unwrap(), None);
        assert!(parse_sse_line("data: {broken").is_err());
    }
}
