//! gRPC service implementation.

use std::pin::Pin;
use std::sync::Arc;

use tokio::sync::mpsc;
use tokio_stream::{wrappers::ReceiverStream, Stream, StreamExt};
use tonic::{Request, Response, Status, Streaming};
use tracing::{debug, error, info, warn};

use crate::dialogue;
use crate::proto::{
    npc_society_service_server::NpcSocietyService,
    client_message::Message as ClientMsg,
    server_message::Message as ServerMsg,
    ClientMessage, ServerMessage, SpeakDirective,
};
use crate::session::Session;
use crate::AppState;

/// The gRPC service implementation for NPC Society.
#[derive(Clone)]
pub struct NpcSocietyServer {
    state: Arc<AppState>,
}

impl NpcSocietyServer {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }
}

#[tonic::async_trait]
impl NpcSocietyService for NpcSocietyServer {
    type ConnectStream = Pin<Box<dyn Stream<Item = Result<ServerMessage, Status>> + Send>>;

    async fn connect(
        &self,
        request: Request<Streaming<ClientMessage>>,
    ) -> Result<Response<Self::ConnectStream>, Status> {
        let peer_addr = request
            .remote_addr()
            .map(|a| a.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        info!(peer = %peer_addr, "new plugin connection");

        let mut in_stream = request.into_inner();

        // Channel for sending responses back to plugin
        let (tx, rx) = mpsc::channel::<ServerMessage>(128);

        // Create session for this connection
        let session = Arc::new(tokio::sync::Mutex::new(Session::new(tx.clone())));

        // Clone state for the spawned task
        let state = self.state.clone();

        // Spawn task to process incoming messages
        let session_clone = session.clone();
        let peer_addr_clone = peer_addr.clone();
        
        tokio::spawn(async move {
            while let Some(result) = in_stream.next().await {
                match result {
                    Ok(msg) => {
                        if let Err(e) = process_message(&state, &session_clone, &tx, msg).await {
                            error!(peer = %peer_addr_clone, error = %e, "failed to process message");
                        }
                    }
                    Err(e) => {
                        error!(peer = %peer_addr_clone, error = %e, "stream error");
                        break;
                    }
                }
            }

            let session = session_clone.lock().await;
            info!(
                peer = %peer_addr_clone,
                server_id = %session.server_id,
                duration_secs = session.connection_duration().as_secs(),
                active_conversations = session.active_conversations.len(),
                "plugin disconnected"
            );
            
            // Log metrics on disconnect
            let snapshot = state.metrics.snapshot();
            info!(
                groq_calls = snapshot.groq_calls,
                tokens_in = snapshot.groq_tokens_in,
                tokens_out = snapshot.groq_tokens_out,
                budget_blocks = snapshot.budget_blocks,
                errors = snapshot.groq_errors,
                "session metrics"
            );
        });

        let out_stream = ReceiverStream::new(rx);
        Ok(Response::new(Box::pin(out_stream.map(Ok)) as Self::ConnectStream))
    }
}

/// Process a single client message.
async fn process_message(
    state: &Arc<AppState>,
    session: &Arc<tokio::sync::Mutex<Session>>,
    tx: &mpsc::Sender<ServerMessage>,
    msg: ClientMessage,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match msg.message {
        Some(ClientMsg::Hello(hello)) => {
            let mut session = session.lock().await;
            session.set_handshake(
                hello.server_id.clone(),
                hello.plugin_version.clone(),
                hello.minecraft_version.clone(),
            );

            info!(
                server_id = %hello.server_id,
                plugin_version = %hello.plugin_version,
                protocol_version = %hello.protocol_version,
                minecraft_version = %hello.minecraft_version,
                "handshake received"
            );
        }

        Some(ClientMsg::WorldTick(tick)) => {
            let mut session = session.lock().await;
            
            debug!(
                server_tick = tick.server_tick,
                npcs = tick.npcs.len(),
                players = tick.nearby_players.len(),
                entities = tick.nearby_entities.len(),
                "world tick received"
            );

            session.update_world_tick(tick);
        }

        Some(ClientMsg::ChatObservation(chat)) => {
            info!(
                npc_id = %chat.npc_id,
                player_name = %chat.player_name,
                player_uuid = %chat.player_uuid,
                message = %chat.message,
                distance = chat.distance,
                "chat observation received"
            );

            // Track the conversation
            {
                let mut session = session.lock().await;
                session.start_conversation(&chat.player_uuid, &chat.npc_id);
            }

            // Process through dialogue pipeline
            let response_text = dialogue::process_chat(
                &chat.npc_id,
                &chat.player_name,
                &chat.message,
                &state.groq,
                &state.budget,
                &state.metrics,
            )
            .await;

            // Send SpeakDirective with the response
            let speak = SpeakDirective {
                npc_id: chat.npc_id.clone(),
                text: response_text,
                emotion: "neutral".to_string(),
                duration_ms: 3000,
            };

            let response = ServerMessage {
                message: Some(ServerMsg::SpeakDirective(speak)),
            };

            tx.send(response).await?;
            
            debug!(
                npc_id = %chat.npc_id,
                player_name = %chat.player_name,
                "sent speak directive"
            );
        }

        Some(ClientMsg::EventObservation(event)) => {
            debug!(
                npc_id = %event.npc_id,
                event_type = ?event.event_type,
                "event observation received"
            );
            // TODO: Process events through autonomy engine
        }

        Some(ClientMsg::VoicePcmFrame(frame)) => {
            debug!(
                npc_id = %frame.npc_id,
                player_uuid = %frame.player_uuid,
                sequence = frame.sequence,
                bytes = frame.pcm_data.len(),
                "voice frame received"
            );
            // TODO: Buffer and process through ASR pipeline
        }

        Some(ClientMsg::ActionResult(result)) => {
            info!(
                directive_id = %result.directive_id,
                npc_id = %result.npc_id,
                success = result.success,
                error = %result.error_message,
                "action result received"
            );
            // TODO: Update action tracking in autonomy engine
        }

        None => {
            warn!("received empty client message");
        }
    }

    Ok(())
}
