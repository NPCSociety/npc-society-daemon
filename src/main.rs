//! NPC Society Daemon
//!
//! The daemon is the brain of NPC Society, handling:
//! - gRPC communication with the Paper plugin
//! - Autonomy loops (fast/slow)
//! - Memory management
//! - ASR/TTS processing
//! - LLM orchestration via Groq

mod budget;
mod config;
mod dialogue;
mod groq_client;
mod metrics;
mod proto;
mod server;
mod session;

use std::net::SocketAddr;
use std::sync::Arc;

use tonic::transport::Server;
use tracing::{error, info, warn, Level};
use tracing_subscriber::EnvFilter;

use crate::budget::BudgetTracker;
use crate::config::AppConfig;
use crate::groq_client::GroqClient;
use crate::metrics::Metrics;
use crate::proto::npc_society_service_server::NpcSocietyServiceServer;
use crate::server::NpcSocietyServer;

/// Shared state passed to the gRPC service.
pub struct AppState {
    pub config: AppConfig,
    pub groq: GroqClient,
    pub budget: BudgetTracker,
    pub metrics: Metrics,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration
    let config = match AppConfig::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to load config: {}", e);
            eprintln!("Using default configuration");
            AppConfig::default()
        }
    };

    // Initialize tracing/logging
    let log_level = match config.logging.level.to_lowercase().as_str() {
        "trace" => Level::TRACE,
        "debug" => Level::DEBUG,
        "info" => Level::INFO,
        "warn" => Level::WARN,
        "error" => Level::ERROR,
        _ => Level::INFO,
    };

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env()
                .add_directive(format!("npc_society_daemon={}", log_level).parse()?)
                .add_directive(format!("tower_http={}", log_level).parse()?),
        )
        .with_target(true)
        .with_thread_ids(false)
        .with_file(false)
        .with_line_number(false)
        .init();

    // Log health message
    info!(
        version = env!("CARGO_PKG_VERSION"),
        port = config.server.port,
        host = %config.server.host,
        "/health - daemon starting"
    );

    // Check Groq configuration
    if config.is_groq_configured() {
        info!(
            model = %config.groq.dialogue_model,
            max_tokens = config.groq.max_tokens_out,
            "Groq API configured"
        );
    } else {
        warn!("Groq API key not configured - dialogue will use echo mode");
        warn!("Set GROQ_API_KEY environment variable or groq.api_key in config");
    }

    // Create shared state
    let groq = GroqClient::new(config.groq.clone());
    let budget = BudgetTracker::new(config.budget.clone());
    let metrics = Metrics::new();
    
    let state = Arc::new(AppState {
        config: config.clone(),
        groq,
        budget,
        metrics,
    });

    // Build server address
    let addr: SocketAddr = format!("{}:{}", config.server.host, config.server.port)
        .parse()
        .map_err(|e| {
            error!("Invalid server address: {}", e);
            e
        })?;

    // Create gRPC service with shared state
    let service = NpcSocietyServer::new(state);

    info!(address = %addr, "gRPC server listening");

    // Start the server
    Server::builder()
        .add_service(NpcSocietyServiceServer::new(service))
        .serve(addr)
        .await?;

    Ok(())
}
