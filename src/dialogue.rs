//! Dialogue processing pipeline.
//!
//! Handles chat observations, builds prompts, calls Groq, and returns responses.

use tracing::{debug, info, warn};

use crate::budget::BudgetTracker;
use crate::groq_client::{ChatMessage, GroqClient, GroqError};
use crate::metrics::Metrics;

/// Process a chat observation and generate a response.
///
/// This is the main entry point for dialogue processing.
/// It checks budgets, builds prompts, calls Groq, and returns the NPC's response.
pub async fn process_chat(
    npc_id: &str,
    player_name: &str,
    message: &str,
    groq: &GroqClient,
    budget: &BudgetTracker,
    metrics: &Metrics,
) -> String {
    // Check if Groq is configured
    if !groq.is_configured() {
        debug!(npc_id = npc_id, "Groq not configured, using echo response");
        return format!("I heard you say: {}", message);
    }
    
    // Check budget before making API call
    if !budget.try_acquire(npc_id) {
        metrics.inc_budget_blocks();
        info!(
            npc_id = npc_id,
            player = player_name,
            "budget exceeded, using template response"
        );
        return budget.budget_exceeded_response().to_string();
    }
    
    // Build the prompt
    let messages = build_dialogue_prompt(npc_id, player_name, message);
    
    // Call Groq
    match groq.chat_completion(&messages).await {
        Ok(result) => {
            metrics.inc_groq_calls();
            metrics.add_tokens_in(result.tokens_in);
            metrics.add_tokens_out(result.tokens_out);
            
            info!(
                npc_id = npc_id,
                player = player_name,
                tokens_in = result.tokens_in,
                tokens_out = result.tokens_out,
                "dialogue generated successfully"
            );
            
            // Clean up the response (remove quotes, trim whitespace)
            clean_response(&result.content)
        }
        Err(e) => {
            metrics.inc_groq_errors();
            warn!(
                npc_id = npc_id,
                player = player_name,
                error = %e,
                "Groq API error, using fallback response"
            );
            get_error_response(&e)
        }
    }
}

/// Build the dialogue prompt for an NPC responding to a player.
fn build_dialogue_prompt(npc_id: &str, player_name: &str, message: &str) -> Vec<ChatMessage> {
    // System prompt - stub persona for now
    // TODO: Load actual NPC persona from memory/config
    let system_prompt = format!(
        r#"You are {npc_id}, a friendly NPC in a Minecraft world. 
You are having a conversation with a player named {player_name}.
Keep your responses brief (1-2 sentences), natural, and in-character.
Do not use asterisks or roleplay actions. Just speak naturally.
Do not mention that you are an AI or an NPC."#,
        npc_id = npc_id,
        player_name = player_name
    );
    
    vec![
        ChatMessage::system(&system_prompt),
        ChatMessage::user(message),
    ]
}

/// Clean up the response from the LLM.
fn clean_response(content: &str) -> String {
    let mut result = content.trim().to_string();
    
    // Remove surrounding quotes if present
    if (result.starts_with('"') && result.ends_with('"'))
        || (result.starts_with('\'') && result.ends_with('\''))
    {
        result = result[1..result.len() - 1].to_string();
    }
    
    // Remove roleplay asterisks if present
    result = result.replace("*", "");
    
    // Trim again after cleaning
    result.trim().to_string()
}

/// Get an appropriate error response based on the error type.
fn get_error_response(error: &GroqError) -> String {
    match error {
        GroqError::NotConfigured => "I'm having trouble thinking right now.".to_string(),
        GroqError::RequestFailed(_) => "I seem to have lost my train of thought.".to_string(),
        GroqError::ApiError { status, .. } if *status == 429 => {
            "I need a moment to collect my thoughts.".to_string()
        }
        GroqError::ApiError { .. } => "Something's not quite right. Let me think.".to_string(),
        GroqError::NoContent => "I'm at a loss for words.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_clean_response() {
        assert_eq!(clean_response("  Hello there!  "), "Hello there!");
        assert_eq!(clean_response("\"Hello there!\""), "Hello there!");
        assert_eq!(clean_response("'Hello there!'"), "Hello there!");
        assert_eq!(clean_response("*waves* Hello!"), "waves Hello!");
    }
    
    #[test]
    fn test_build_prompt() {
        let messages = build_dialogue_prompt("guard_01", "Steve", "Hello!");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "system");
        assert_eq!(messages[1].role, "user");
        assert!(messages[0].content.contains("guard_01"));
        assert!(messages[0].content.contains("Steve"));
        assert_eq!(messages[1].content, "Hello!");
    }
}

