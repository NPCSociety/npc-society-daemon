//! Budget and rate limiting for Groq API calls.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::config::BudgetConfig;

/// Tracks API call budgets with rate limiting.
pub struct BudgetTracker {
    config: BudgetConfig,
    
    /// Global call timestamps (for rate limiting).
    global_calls: Mutex<Vec<Instant>>,
    
    /// Per-NPC call timestamps.
    npc_calls: Mutex<HashMap<String, Vec<Instant>>>,
}

impl BudgetTracker {
    /// Create a new budget tracker with the given config.
    pub fn new(config: BudgetConfig) -> Self {
        Self {
            config,
            global_calls: Mutex::new(Vec::new()),
            npc_calls: Mutex::new(HashMap::new()),
        }
    }
    
    /// Try to acquire a slot for an API call.
    /// Returns true if the call is allowed, false if budget exceeded.
    pub fn try_acquire(&self, npc_id: &str) -> bool {
        let now = Instant::now();
        let window = Duration::from_secs(60);
        
        // Check global rate limit
        {
            let mut global = self.global_calls.lock().unwrap();
            
            // Remove old entries outside the window
            global.retain(|t| now.duration_since(*t) < window);
            
            if global.len() >= self.config.max_calls_per_minute_global as usize {
                return false;
            }
        }
        
        // Check per-NPC rate limit
        {
            let mut npc_calls = self.npc_calls.lock().unwrap();
            let calls = npc_calls.entry(npc_id.to_string()).or_insert_with(Vec::new);
            
            // Remove old entries outside the window
            calls.retain(|t| now.duration_since(*t) < window);
            
            if calls.len() >= self.config.max_calls_per_minute_per_npc as usize {
                return false;
            }
        }
        
        // Budget available - record this call
        {
            let mut global = self.global_calls.lock().unwrap();
            global.push(now);
        }
        {
            let mut npc_calls = self.npc_calls.lock().unwrap();
            let calls = npc_calls.entry(npc_id.to_string()).or_insert_with(Vec::new);
            calls.push(now);
        }
        
        true
    }
    
    /// Get the response to use when budget is exceeded.
    pub fn budget_exceeded_response(&self) -> &str {
        &self.config.budget_exceeded_response
    }
    
    /// Get current global calls in the last minute.
    pub fn global_calls_count(&self) -> usize {
        let now = Instant::now();
        let window = Duration::from_secs(60);
        let global = self.global_calls.lock().unwrap();
        global.iter().filter(|t| now.duration_since(**t) < window).count()
    }
    
    /// Get current calls for a specific NPC in the last minute.
    pub fn npc_calls_count(&self, npc_id: &str) -> usize {
        let now = Instant::now();
        let window = Duration::from_secs(60);
        let npc_calls = self.npc_calls.lock().unwrap();
        
        npc_calls
            .get(npc_id)
            .map(|calls| calls.iter().filter(|t| now.duration_since(**t) < window).count())
            .unwrap_or(0)
    }
}

