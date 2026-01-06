//! Metrics counters for monitoring Groq API usage.

use std::sync::atomic::{AtomicU64, Ordering};

/// Metrics for tracking Groq API usage and budget enforcement.
#[derive(Debug, Default)]
pub struct Metrics {
    /// Total number of Groq API calls made.
    pub groq_calls: AtomicU64,
    
    /// Total input tokens sent to Groq.
    pub groq_tokens_in: AtomicU64,
    
    /// Total output tokens received from Groq.
    pub groq_tokens_out: AtomicU64,
    
    /// Number of times budget was exceeded and call was blocked.
    pub budget_blocks: AtomicU64,
    
    /// Number of Groq API errors.
    pub groq_errors: AtomicU64,
}

impl Metrics {
    /// Create a new metrics instance.
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Increment the Groq calls counter.
    pub fn inc_groq_calls(&self) {
        self.groq_calls.fetch_add(1, Ordering::Relaxed);
    }
    
    /// Add to the input tokens counter.
    pub fn add_tokens_in(&self, count: u64) {
        self.groq_tokens_in.fetch_add(count, Ordering::Relaxed);
    }
    
    /// Add to the output tokens counter.
    pub fn add_tokens_out(&self, count: u64) {
        self.groq_tokens_out.fetch_add(count, Ordering::Relaxed);
    }
    
    /// Increment the budget blocks counter.
    pub fn inc_budget_blocks(&self) {
        self.budget_blocks.fetch_add(1, Ordering::Relaxed);
    }
    
    /// Increment the Groq errors counter.
    pub fn inc_groq_errors(&self) {
        self.groq_errors.fetch_add(1, Ordering::Relaxed);
    }
    
    /// Get current snapshot of all metrics.
    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            groq_calls: self.groq_calls.load(Ordering::Relaxed),
            groq_tokens_in: self.groq_tokens_in.load(Ordering::Relaxed),
            groq_tokens_out: self.groq_tokens_out.load(Ordering::Relaxed),
            budget_blocks: self.budget_blocks.load(Ordering::Relaxed),
            groq_errors: self.groq_errors.load(Ordering::Relaxed),
        }
    }
}

/// A point-in-time snapshot of metrics.
#[derive(Debug, Clone)]
pub struct MetricsSnapshot {
    pub groq_calls: u64,
    pub groq_tokens_in: u64,
    pub groq_tokens_out: u64,
    pub budget_blocks: u64,
    pub groq_errors: u64,
}

