//! Configuration loading and structs.

use config::{Config, ConfigError, File};
use serde::Deserialize;

/// Root configuration structure.
#[derive(Debug, Deserialize, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub logging: LoggingConfig,
    pub groq: GroqConfig,
    pub budget: BudgetConfig,
}

/// Server configuration.
#[derive(Debug, Deserialize, Clone)]
pub struct ServerConfig {
    /// Port to listen on.
    pub port: u16,
    /// Host/IP to bind to.
    pub host: String,
}

/// Logging configuration.
#[derive(Debug, Deserialize, Clone)]
pub struct LoggingConfig {
    /// Log level (trace, debug, info, warn, error).
    pub level: String,
}

/// Groq API configuration.
#[derive(Debug, Deserialize, Clone)]
pub struct GroqConfig {
    /// Groq API key (can be overridden by GROQ_API_KEY env var).
    #[serde(default)]
    pub api_key: String,
    /// Groq API base URL.
    pub base_url: String,
    /// Model for dialogue.
    pub dialogue_model: String,
    /// Maximum tokens to generate.
    pub max_tokens_out: u32,
    /// Temperature for generation.
    pub temperature: f32,
    /// Request timeout in seconds.
    pub timeout_secs: u64,
}

/// Budget/rate limiting configuration.
#[derive(Debug, Deserialize, Clone)]
pub struct BudgetConfig {
    /// Maximum API calls per minute globally.
    pub max_calls_per_minute_global: u32,
    /// Maximum API calls per minute per NPC.
    pub max_calls_per_minute_per_npc: u32,
    /// Response when budget is exceeded.
    pub budget_exceeded_response: String,
}

impl AppConfig {
    /// Load configuration from config/default.toml.
    pub fn load() -> Result<Self, ConfigError> {
        let config = Config::builder()
            // Start with default.toml
            .add_source(File::with_name("config/default"))
            // Override with environment variables prefixed with NPC_SOCIETY_
            // e.g., NPC_SOCIETY_SERVER__PORT=50052
            .add_source(
                config::Environment::with_prefix("NPC_SOCIETY")
                    .separator("__")
                    .try_parsing(true),
            )
            .build()?;

        let mut app_config: AppConfig = config.try_deserialize()?;
        
        // Override Groq API key from environment if set
        if let Ok(api_key) = std::env::var("GROQ_API_KEY") {
            if !api_key.is_empty() {
                app_config.groq.api_key = api_key;
            }
        }
        
        Ok(app_config)
    }
    
    /// Check if Groq is configured (has API key).
    pub fn is_groq_configured(&self) -> bool {
        !self.groq.api_key.is_empty()
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                port: 50051,
                host: "0.0.0.0".to_string(),
            },
            logging: LoggingConfig {
                level: "info".to_string(),
            },
            groq: GroqConfig {
                api_key: String::new(),
                base_url: "https://api.groq.com/openai/v1".to_string(),
                dialogue_model: "llama-3.1-8b-instant".to_string(),
                max_tokens_out: 150,
                temperature: 0.7,
                timeout_secs: 10,
            },
            budget: BudgetConfig {
                max_calls_per_minute_global: 60,
                max_calls_per_minute_per_npc: 10,
                budget_exceeded_response: "I need a moment to think...".to_string(),
            },
        }
    }
}
