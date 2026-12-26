use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatResponse {
    pub content: String,
}

pub trait ModelProvider {
    fn chat(
        &self,
        request: ChatRequest,
    ) -> impl std::future::Future<Output = Result<ChatResponse>> + Send;
}

#[derive(Debug, Clone)]
pub struct OpenAiCompatibleProvider {
    base_url: String,
    api_key: Option<String>,
    client: reqwest::Client,
}

impl OpenAiCompatibleProvider {
    pub fn new(base_url: String, api_key: Option<String>) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    fn endpoint(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }
}

impl ModelProvider for OpenAiCompatibleProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse> {
        let mut builder = self.client.post(self.endpoint()).json(&serde_json::json!({
            "model": request.model,
            "messages": request.messages,
            "stream": false
        }));
        if let Some(key) = &self.api_key {
            builder = builder.bearer_auth(key);
        }

        let response = builder
            .send()
            .await
            .context("could not connect to the model provider")?;
        let status = response.status();
        let body = response
            .text()
            .await
            .context("could not read provider response")?;
        if !status.is_success() {
            anyhow::bail!(
                "provider returned HTTP {status}: {}",
                redact_response(&body, self.api_key.as_deref())
            );
        }

        parse_chat_response(&body)
    }
}

fn redact_response(value: &str, api_key: Option<&str>) -> String {
    const LIMIT: usize = 500;
    let mut truncated = if value.len() > LIMIT {
        format!("{}...", &value[..LIMIT])
    } else {
        value.to_string()
    };
    if let Some(key) = api_key {
        truncated = truncated.replace(key, "[REDACTED]");
    }
    truncated.replace(['\n', '\r'], " ")
}

#[derive(Debug, Deserialize)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
}

#[derive(Debug, Deserialize)]
struct OpenAiChoice {
    message: OpenAiMessage,
}

#[derive(Debug, Deserialize)]
struct OpenAiMessage {
    content: serde_json::Value,
}

fn parse_chat_response(body: &str) -> Result<ChatResponse> {
    let response: OpenAiResponse =
        serde_json::from_str(body).context("provider returned malformed JSON")?;
    let content = response
        .choices
        .first()
        .and_then(|choice| choice.message.content.as_str())
        .context("provider response did not contain message content")?;
    Ok(ChatResponse {
        content: content.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_openai_compatible_response() {
        let body =
            r#"{"choices":[{"message":{"role":"assistant","content":"Hello from a model"}}]}"#;
        let response = parse_chat_response(body).unwrap();
        assert_eq!(response.content, "Hello from a model");
    }

    #[test]
    fn rejects_missing_choices() {
        let body = r#"{"choices":[]}"#;
        assert!(parse_chat_response(body).is_err());
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(parse_chat_response("{not json").is_err());
    }

    #[test]
    fn endpoint_is_bounded_and_compatible() {
        let provider = OpenAiCompatibleProvider::new("http://localhost:11434/v1/".into(), None);
        assert_eq!(
            provider.endpoint(),
            "http://localhost:11434/v1/chat/completions"
        );
    }

    #[test]
    fn redacts_credentials_from_error_bodies() {
        let redacted = redact_response("bad key sk-test-secret", Some("sk-test-secret"));
        assert!(!redacted.contains("sk-test-secret"));
        assert!(redacted.contains("[REDACTED]"));
    }
}
