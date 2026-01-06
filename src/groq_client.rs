//! Groq API client for chat completions.

use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::{debug, error, warn};

use crate::config::GroqConfig;

/// Errors that can occur when calling the Groq API.
#[derive(Error, Debug)]
pub enum GroqError {
    #[error("HTTP request failed: {0}")]
    RequestFailed(#[from] reqwest::Error),
    
    #[error("API returned error: {status} - {message}")]
    ApiError { status: u16, message: String },
    
    #[error("No response content from API")]
    NoContent,
    
    #[error("Groq API key not configured")]
    NotConfigured,
}

/// A chat message for the API.
#[derive(Debug, Clone, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    /// Create a system message.
    pub fn system(content: &str) -> Self {
        Self {
            role: "system".to_string(),
            content: content.to_string(),
        }
    }
    
    /// Create a user message.
    pub fn user(content: &str) -> Self {
        Self {
            role: "user".to_string(),
            content: content.to_string(),
        }
    }
    
    /// Create an assistant message.
    pub fn assistant(content: &str) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.to_string(),
        }
    }
}

/// Request body for chat completions.
#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: u32,
    temperature: f32,
}

/// Response from chat completions.
#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<Choice>,
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ResponseMessage {
    content: String,
}

#[derive(Debug, Deserialize)]
struct Usage {
    prompt_tokens: u64,
    completion_tokens: u64,
    total_tokens: u64,
}

/// Error response from API.
#[derive(Debug, Deserialize)]
struct ErrorResponse {
    error: ErrorDetail,
}

#[derive(Debug, Deserialize)]
struct ErrorDetail {
    message: String,
}

/// Result of a successful chat completion.
#[derive(Debug)]
pub struct ChatCompletionResult {
    /// The generated text content.
    pub content: String,
    /// Number of input tokens used.
    pub tokens_in: u64,
    /// Number of output tokens generated.
    pub tokens_out: u64,
}

/// Client for the Groq API.
pub struct GroqClient {
    client: Client,
    config: GroqConfig,
    configured: bool,
}

impl GroqClient {
    /// Create a new Groq client with the given config.
    pub fn new(config: GroqConfig) -> Self {
        let configured = !config.api_key.is_empty();
        
        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .expect("Failed to create HTTP client");
        
        Self {
            client,
            config,
            configured,
        }
    }
    
    /// Check if the client is configured (has API key).
    pub fn is_configured(&self) -> bool {
        self.configured
    }
    
    /// Perform a chat completion request.
    pub async fn chat_completion(
        &self,
        messages: &[ChatMessage],
    ) -> Result<ChatCompletionResult, GroqError> {
        self.chat_completion_with_model(&self.config.dialogue_model, messages).await
    }
    
    /// Perform a chat completion request with a specific model.
    pub async fn chat_completion_with_model(
        &self,
        model: &str,
        messages: &[ChatMessage],
    ) -> Result<ChatCompletionResult, GroqError> {
        if !self.configured {
            return Err(GroqError::NotConfigured);
        }
        
        let url = format!("{}/chat/completions", self.config.base_url);
        
        let request_body = ChatCompletionRequest {
            model: model.to_string(),
            messages: messages.to_vec(),
            max_tokens: self.config.max_tokens_out,
            temperature: self.config.temperature,
        };
        
        debug!(
            model = model,
            messages = messages.len(),
            max_tokens = self.config.max_tokens_out,
            "sending chat completion request"
        );
        
        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.config.api_key))
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;
        
        let status = response.status();
        
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            
            // Try to parse error response
            let message = serde_json::from_str::<ErrorResponse>(&error_text)
                .map(|e| e.error.message)
                .unwrap_or(error_text);
            
            error!(status = status.as_u16(), message = %message, "Groq API error");
            
            return Err(GroqError::ApiError {
                status: status.as_u16(),
                message,
            });
        }
        
        let response_body: ChatCompletionResponse = response.json().await?;
        
        let content = response_body
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .ok_or(GroqError::NoContent)?;
        
        let (tokens_in, tokens_out) = response_body
            .usage
            .map(|u| (u.prompt_tokens, u.completion_tokens))
            .unwrap_or((0, 0));
        
        debug!(
            tokens_in = tokens_in,
            tokens_out = tokens_out,
            content_len = content.len(),
            "chat completion successful"
        );
        
        Ok(ChatCompletionResult {
            content,
            tokens_in,
            tokens_out,
        })
    }
}

