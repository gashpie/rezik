//! API, job queue, configuration, pairing.
//!
//! The server listens on a loopback address and speaks the protocol of [`protocol`] over one
//! WebSocket, `/ws`. One task, the hub, owns the machine, and a client only asks it to do things
//! and watches its state, so a job goes on when a client leaves.

pub mod config;
mod hub;
pub mod protocol;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use config::Config;
use hub::{Action, Handle, Request};
use protocol::{ClientMessage, Fault, PROTOCOL_VERSION, ServerMessage};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{broadcast::error::RecvError, oneshot};
use tokio::task::JoinHandle;

#[derive(Clone)]
struct Shared {
    config: Arc<Config>,
    hub: Handle,
}

/// Starts the server and says where it listens (the port is the real one when the configuration
/// asked for port 0). It ends when the returned task is aborted or dropped with its runtime.
pub async fn serve(config: Config) -> io::Result<(SocketAddr, JoinHandle<()>)> {
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    let address = listener.local_addr()?;
    let config = Arc::new(config);
    let (hub, hub_task) = hub::spawn(config.clone());
    let app = Router::new()
        .route("/ws", get(upgrade))
        .with_state(Shared { config, hub });
    let task = tokio::spawn(async move {
        tokio::select! {
            _ = axum::serve(listener, app) => {}
            _ = hub_task => {}
        }
    });
    Ok((address, task))
}

async fn upgrade(socket: WebSocketUpgrade, State(shared): State<Shared>) -> Response {
    socket.on_upgrade(move |socket| session(socket, shared))
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> bool {
    let text = serde_json::to_string(message).expect("a message can be made into JSON");
    socket.send(Message::Text(text.into())).await.is_ok()
}

fn error(message: impl Into<String>) -> ServerMessage {
    ServerMessage::Error {
        message: message.into(),
        fault: Fault::Other,
    }
}

/// The names of the ports that a client may connect to.
async fn ports(config: &Config) -> Vec<String> {
    let mut ports = tokio::task::spawn_blocking(machine::serial::list)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    if config.fake {
        ports.extend(["fake:laser", "fake:mill", "fake:plotter"].map(str::to_string));
    }
    ports
}

/// One client. It sends `Hello` and the current state, then answers its messages and passes the
/// changes of the state on.
async fn session(mut socket: WebSocket, shared: Shared) {
    let hello = ServerMessage::Hello {
        protocol: PROTOCOL_VERSION,
        server: format!("rezik {}", env!("CARGO_PKG_VERSION")),
    };
    let mut state = shared.hub.state.clone();
    let mut errors = shared.hub.errors.subscribe();
    let snapshot = state.borrow_and_update().clone();
    if !send(&mut socket, &hello).await
        || !send(&mut socket, &ServerMessage::State { snapshot }).await
    {
        return;
    }
    loop {
        let answer = tokio::select! {
            incoming = socket.recv() => match incoming {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return,
                Some(Ok(message)) => handle(message, &shared).await,
            },
            changed = state.changed() => {
                if changed.is_err() {
                    return;
                }
                let snapshot = state.borrow_and_update().clone();
                Some(ServerMessage::State { snapshot })
            }
            failure = errors.recv() => match failure {
                Ok(message) => Some(error(message)),
                Err(RecvError::Lagged(_)) => None,
                Err(RecvError::Closed) => return,
            },
        };
        if let Some(answer) = answer
            && !send(&mut socket, &answer).await
        {
            return;
        }
    }
}

/// What a message of the client asks for, and the answer if there is one to send back at once.
async fn handle(message: Message, shared: &Shared) -> Option<ServerMessage> {
    let action = match message {
        Message::Binary(bytes) => Action::Upload(bytes.to_vec()),
        Message::Text(text) => match serde_json::from_str::<ClientMessage>(&text) {
            Err(e) => return Some(error(format!("bad message: {e}"))),
            Ok(ClientMessage::ListPorts) => {
                return Some(ServerMessage::Ports {
                    ports: ports(&shared.config).await,
                });
            }
            Ok(ClientMessage::Connect { port }) => Action::Connect(port),
            Ok(ClientMessage::Disconnect) => Action::Disconnect,
            Ok(ClientMessage::Start) => Action::Start,
            Ok(ClientMessage::Pause) => Action::Pause,
            Ok(ClientMessage::Resume) => Action::Resume,
            Ok(ClientMessage::Stop) => Action::Stop,
            Ok(ClientMessage::Unlock) => Action::Unlock,
            Ok(ClientMessage::SetOrigin) => Action::SetOrigin,
            Ok(ClientMessage::Continue) => Action::Continue,
            Ok(ClientMessage::SetZeroZ) => Action::SetZeroZ,
            Ok(ClientMessage::ProbeZ) => Action::ProbeZ,
            Ok(ClientMessage::JogZ { dz }) => Action::JogZ(dz),
            Ok(ClientMessage::Jog { dx, dy }) => Action::Jog(dx, dy),
            Ok(ClientMessage::JogCancel) => Action::JogCancel,
            Ok(ClientMessage::Outline) => Action::Outline,
            Ok(ClientMessage::GoToOrigin) => Action::GoToOrigin,
            Ok(ClientMessage::Home) => Action::Home,
            Ok(ClientMessage::SetSettings { settings }) => Action::SetSettings(settings),
            Ok(ClientMessage::SelectMachine { index }) => Action::SelectMachine(index as usize),
            Ok(ClientMessage::AddMachine { kind }) => Action::AddMachine(kind),
            Ok(ClientMessage::RemoveMachine { index }) => Action::RemoveMachine(index as usize),
        },
        _ => return None,
    };
    let (reply, answer) = oneshot::channel();
    if shared
        .hub
        .requests
        .send(Request { action, reply })
        .await
        .is_err()
    {
        return Some(error("the server is shutting down"));
    }
    match answer.await {
        Ok(Ok(Some(lines))) => Some(ServerMessage::Uploaded { lines }),
        Ok(Ok(None)) => None,
        Ok(Err((message, fault))) => Some(ServerMessage::Error { message, fault }),
        Err(_) => Some(error("the server is shutting down")),
    }
}
