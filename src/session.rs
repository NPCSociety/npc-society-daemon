//! Per-connection session state.

use std::collections::HashMap;
use std::time::Instant;
use tokio::sync::mpsc;

use crate::proto::{NpcSnapshot, PlayerSnapshot, ServerMessage, WorldTick};

/// Session holds the state for a single connected plugin.
#[derive(Debug)]
pub struct Session {
    /// Server ID from the Hello handshake.
    pub server_id: String,
    
    /// Plugin version from handshake.
    pub plugin_version: String,
    
    /// Minecraft version from handshake.
    pub minecraft_version: String,
    
    /// When this connection was established.
    pub connected_at: Instant,
    
    /// The most recent WorldTick received.
    pub last_world_tick: Option<WorldTick>,
    
    /// Last time we saw each NPC (npc_id -> timestamp).
    pub last_seen_npc: HashMap<String, Instant>,
    
    /// Last time we saw each player (player_uuid -> timestamp).
    pub last_seen_player: HashMap<String, Instant>,
    
    /// Current NPC snapshots by npc_id.
    pub npc_snapshots: HashMap<String, NpcSnapshot>,
    
    /// Current player snapshots by player_uuid.
    pub player_snapshots: HashMap<String, PlayerSnapshot>,
    
    /// Active conversations: player_uuid -> npc_id they're talking to.
    pub active_conversations: HashMap<String, String>,
    
    /// Channel to send messages back to the plugin.
    pub outgoing_tx: mpsc::Sender<ServerMessage>,
}

impl Session {
    /// Create a new session with the given outgoing channel.
    pub fn new(outgoing_tx: mpsc::Sender<ServerMessage>) -> Self {
        Self {
            server_id: String::new(),
            plugin_version: String::new(),
            minecraft_version: String::new(),
            connected_at: Instant::now(),
            last_world_tick: None,
            last_seen_npc: HashMap::new(),
            last_seen_player: HashMap::new(),
            npc_snapshots: HashMap::new(),
            player_snapshots: HashMap::new(),
            active_conversations: HashMap::new(),
            outgoing_tx,
        }
    }
    
    /// Update session with handshake info.
    pub fn set_handshake(&mut self, server_id: String, plugin_version: String, minecraft_version: String) {
        self.server_id = server_id;
        self.plugin_version = plugin_version;
        self.minecraft_version = minecraft_version;
    }
    
    /// Update session state from a WorldTick.
    pub fn update_world_tick(&mut self, tick: WorldTick) {
        let now = Instant::now();
        
        // Update NPC snapshots
        for npc in &tick.npcs {
            self.npc_snapshots.insert(npc.npc_id.clone(), npc.clone());
            self.last_seen_npc.insert(npc.npc_id.clone(), now);
        }
        
        // Update player snapshots
        for player in &tick.nearby_players {
            self.player_snapshots.insert(player.player_uuid.clone(), player.clone());
            self.last_seen_player.insert(player.player_uuid.clone(), now);
        }
        
        self.last_world_tick = Some(tick);
    }
    
    /// Track a conversation between a player and an NPC.
    pub fn start_conversation(&mut self, player_uuid: &str, npc_id: &str) {
        self.active_conversations.insert(player_uuid.to_string(), npc_id.to_string());
    }
    
    /// End a player's conversation.
    pub fn end_conversation(&mut self, player_uuid: &str) -> Option<String> {
        self.active_conversations.remove(player_uuid)
    }
    
    /// Get the NPC a player is talking to.
    pub fn get_conversation_npc(&self, player_uuid: &str) -> Option<&String> {
        self.active_conversations.get(player_uuid)
    }
    
    /// Send a message to the connected plugin.
    pub async fn send(&self, message: ServerMessage) -> Result<(), mpsc::error::SendError<ServerMessage>> {
        self.outgoing_tx.send(message).await
    }
    
    /// Get connection duration.
    pub fn connection_duration(&self) -> std::time::Duration {
        self.connected_at.elapsed()
    }
}
