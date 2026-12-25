//! API, job queue, configuration, pairing.
//!
//! The server speaks the protocol of [`protocol`] over one WebSocket, `/ws`. One task, the hub,
//! owns the machine, and a client only asks it to do things and watches its state, so a job goes
//! on when a client leaves. A client on another computer has to know the key of the server.

mod broken;
mod clock;
pub mod config;
mod hub;
pub mod key;
pub mod protocol;

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, RawQuery, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use config::Config;
use hub::{Action, Handle, Request};
use protocol::{ClientMessage, Fault, Job, PROTOCOL_VERSION, ServerMessage, Snapshot};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::{broadcast::error::RecvError, oneshot};
use tokio::task::JoinHandle;

#[derive(Clone)]
struct Shared {
    config: Arc<Config>,
    key: Arc<str>,
    hub: Handle,
}

/// Who is at the other end of a connection.
#[derive(Clone, Copy)]
struct Peer {
    /// The number of the connection.
    id: u64,
    /// It is on another computer.
    remote: bool,
}

/// Where the desktop application says it is from, on Linux and on Windows. A page of a browser
/// has another origin and is refused: it could otherwise move a machine of this computer.
const ORIGINS: [&str; 2] = ["tauri://localhost", "http://tauri.localhost"];
/// The dev server of Vite, for the work on the UI.
const DEV_ORIGIN: &str = "http://localhost:1420";

/// How long a client hears nothing at most.
const HEARTBEAT: Duration = Duration::from_secs(1);

/// A server that runs. It goes on when this is dropped, and ends with its runtime.
pub struct Server {
    /// Where it listens, with the real port when port 0 was asked for.
    pub address: SocketAddr,
    pub task: JoinHandle<()>,
    hub: Handle,
}

/// How long a machine may take to stand still when the server ends.
const STANDSTILL: Duration = Duration::from_secs(10);

impl Server {
    /// Stops the machine if it works, before the program ends: nobody would send it the rest of
    /// the job, nor switch its spindle off.
    pub async fn stop_machine(&mut self) {
        if !busy(&self.hub.state.borrow()) {
            return;
        }
        let (reply, _) = oneshot::channel();
        let stop = Request {
            action: Action::Stop,
            client: 0,
            reply,
        };
        if self.hub.requests.send(stop).await.is_ok() {
            let still = self.hub.state.wait_for(|snapshot| !busy(snapshot));
            let _ = tokio::time::timeout(STANDSTILL, still).await;
        }
    }
}

/// A job runs, or the machine moves on its own: it jogs, homes or probes.
fn busy(snapshot: &Snapshot) -> bool {
    matches!(snapshot.job, Job::Running { .. })
        || snapshot
            .status
            .as_ref()
            .is_some_and(|machine| !matches!(machine.state.as_str(), "Idle" | "Alarm"))
}

/// Starts the server. Clients on other computers need the `key`.
pub async fn serve(config: Config, listen: SocketAddr, key: &str) -> io::Result<Server> {
    let listener = tokio::net::TcpListener::bind(listen).await?;
    let address = listener.local_addr()?;
    let config = Arc::new(config);
    let (hub, hub_task) = hub::spawn(config.clone());
    let app = Router::new()
        .route("/ws", get(upgrade))
        .with_state(Shared {
            config,
            key: key.into(),
            hub: hub.clone(),
        })
        .into_make_service_with_connect_info::<SocketAddr>();
    let task = tokio::spawn(async move {
        tokio::select! {
            _ = axum::serve(listener, app) => {}
            _ = hub_task => {}
        }
    });
    Ok(Server { address, task, hub })
}

async fn upgrade(
    socket: WebSocketUpgrade,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    State(shared): State<Shared>,
) -> Response {
    // Only a browser sends an origin, and it cannot be made to lie.
    if let Some(origin) = headers.get(header::ORIGIN)
        && !ORIGINS.iter().any(|known| origin == known)
        && !(cfg!(debug_assertions) && origin == DEV_ORIGIN)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    static CONNECTIONS: AtomicU64 = AtomicU64::new(1);
    let peer = Peer {
        id: CONNECTIONS.fetch_add(1, Ordering::Relaxed),
        remote: !address.ip().to_canonical().is_loopback(),
    };
    let given = query.as_deref().and_then(|q| q.strip_prefix("key="));
    let admitted = !peer.remote || given == Some(&*shared.key);
    socket.on_upgrade(move |socket| session(socket, shared, peer, admitted))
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
    if config.fake {
        return ["fake:laser", "fake:mill", "fake:plotter"]
            .map(str::to_string)
            .to_vec();
    }
    tokio::task::spawn_blocking(machine::serial::list)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
}

/// One client. It sends `Hello` and the current state, then answers its messages and passes the
/// changes of the state on.
async fn session(mut socket: WebSocket, shared: Shared, peer: Peer, admitted: bool) {
    let hello = ServerMessage::Hello {
        protocol: PROTOCOL_VERSION,
        server: format!("rezik {}", env!("CARGO_PKG_VERSION")),
        problem: shared.config.problem.clone().filter(|_| admitted),
    };
    if !admitted {
        // The version goes first, so that a client of another version is told that.
        let refusal = ServerMessage::Error {
            message: "the key of the server is wrong or missing".to_string(),
            fault: Fault::WrongKey,
        };
        let _ = send(&mut socket, &hello).await && send(&mut socket, &refusal).await;
        return;
    }
    let mut state = shared.hub.state.clone();
    let mut errors = shared.hub.errors.subscribe();
    let snapshot = state.borrow_and_update().clone();
    if !send(&mut socket, &hello).await
        || !send(&mut socket, &ServerMessage::State { snapshot }).await
    {
        return;
    }
    let mut heartbeat = tokio::time::interval(HEARTBEAT);
    // The answer that is being made. A large job takes seconds, and the client must hear
    // the server meanwhile; its next message waits.
    let mut pending = None;
    loop {
        let answer = tokio::select! {
            incoming = socket.recv(), if pending.is_none() => match incoming {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return,
                Some(Ok(message)) => {
                    pending = Some(Box::pin(handle(message, &shared, peer)));
                    None
                }
            },
            answer = async { pending.as_mut().expect("it is there").await }, if pending.is_some() => {
                pending = None;
                answer
            }
            changed = state.changed() => {
                if changed.is_err() {
                    return;
                }
                let snapshot = state.borrow_and_update().clone();
                Some(ServerMessage::State { snapshot })
            }
            _ = heartbeat.tick() => {
                let snapshot = state.borrow().clone();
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
async fn handle(message: Message, shared: &Shared, peer: Peer) -> Option<ServerMessage> {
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
            Ok(ClientMessage::Laid { x, y }) => Action::Laid(x, y),
            Ok(ClientMessage::Start) => Action::Start,
            Ok(ClientMessage::GoOn { at, holds }) => Action::GoOn(at, holds),
            Ok(ClientMessage::ChoosePlace { at }) => Action::ChoosePlace(at),
            Ok(ClientMessage::ChoosePlaceNear { x, y }) => Action::ChoosePlaceNear(x, y),
            Ok(ClientMessage::ForgetBroken) => Action::ForgetBroken,
            Ok(ClientMessage::Pause) => Action::Pause,
            Ok(ClientMessage::Resume) => Action::Resume,
            Ok(ClientMessage::Stop) => Action::Stop,
            Ok(ClientMessage::Unlock) => Action::Unlock,
            Ok(ClientMessage::SetOrigin) => Action::SetOrigin,
            Ok(ClientMessage::Continue) => Action::Continue,
            Ok(ClientMessage::SetZeroZ) => Action::SetZeroZ,
            Ok(ClientMessage::ProbeZ) => Action::ProbeZ,
            Ok(ClientMessage::JogZ { dz }) => Action::JogZ(dz),
            Ok(ClientMessage::Aim { x, y }) => Action::Aim(x, y),
            Ok(ClientMessage::Jog { dx, dy }) => Action::Jog(dx, dy),
            Ok(ClientMessage::JogCancel) => Action::JogCancel,
            Ok(ClientMessage::AdjustFeed { by }) => Action::AdjustFeed(by),
            Ok(ClientMessage::AdjustPower { by }) => Action::AdjustPower(by),
            Ok(ClientMessage::Outline) => Action::Outline,
            Ok(ClientMessage::GoToOrigin) => Action::GoToOrigin,
            Ok(ClientMessage::Home) => Action::Home,
            Ok(ClientMessage::SetSettings { settings }) => Action::SetSettings(settings),
            Ok(ClientMessage::SelectMachine { index }) => Action::SelectMachine(index as usize),
            Ok(ClientMessage::AddMachine { kind }) => Action::AddMachine(kind),
            Ok(ClientMessage::RemoveMachine { index }) => Action::RemoveMachine(index as usize),
            Ok(ClientMessage::SetMaterials { materials }) => Action::SetMaterials(materials),
        },
        _ => return None,
    };
    if peer.remote && !shared.config.remote_motion && moves(&action) {
        return Some(error(
            "this server does not let another computer move the machine (remote_motion = false in its rezik.toml)",
        ));
    }
    let (reply, answer) = oneshot::channel();
    if shared
        .hub
        .requests
        .send(Request {
            action,
            client: peer.id,
            reply,
        })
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

/// Whether the machine may move by it. What stops a machine is never among these.
fn moves(action: &Action) -> bool {
    match action {
        Action::Start
        | Action::GoOn(..)
        | Action::Resume
        | Action::Continue
        | Action::Outline
        | Action::GoToOrigin
        | Action::Home
        | Action::ProbeZ
        | Action::Aim(..)
        | Action::Jog(..)
        | Action::JogZ(_) => true,
        // Less is allowed as a pause is; back to 100 % may be more.
        Action::AdjustFeed(by) | Action::AdjustPower(by) => *by >= 0,
        Action::Connect(_)
        | Action::Disconnect
        | Action::Upload(_)
        | Action::Laid(..)
        | Action::ChoosePlace(_)
        | Action::ChoosePlaceNear(..)
        | Action::ForgetBroken
        | Action::Pause
        | Action::Stop
        | Action::Unlock
        | Action::SetOrigin
        | Action::SetZeroZ
        | Action::JogCancel
        | Action::SetSettings(_)
        | Action::SelectMachine(_)
        | Action::AddMachine(_)
        | Action::RemoveMachine(_)
        | Action::SetMaterials(_) => false,
    }
}
