//! The WebSocket client and the helpers that the tests of the server share.
#![allow(dead_code)] // every test binary uses a different part

use futures_util::{SinkExt, StreamExt};
use server::config::Config;
use server::protocol::*;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

/// The key of every server of the tests.
pub const KEY: &str = "0123456789abcdef";

const WAIT: Duration = Duration::from_secs(15);

pub struct Client {
    pub ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// Everything that has come, to say what happened when a test fails.
    pub seen: Vec<ServerMessage>,
}

impl Client {
    pub async fn connect(address: SocketAddr) -> Client {
        let (ws, _) = connect_async(format!("ws://{address}/ws")).await.unwrap();
        Client {
            ws,
            seen: Vec::new(),
        }
    }

    pub async fn send(&mut self, message: ClientMessage) {
        let text = serde_json::to_string(&message).unwrap();
        self.ws.send(Message::text(text)).await.unwrap();
    }

    pub async fn upload(&mut self, bytes: Vec<u8>) {
        self.ws.send(Message::binary(bytes)).await.unwrap();
    }

    pub async fn next(&mut self) -> ServerMessage {
        loop {
            let message = tokio::time::timeout(WAIT, self.ws.next())
                .await
                .unwrap_or_else(|_| panic!("nothing came, there were: {:#?}", self.seen))
                .expect("the server closed the connection")
                .unwrap();
            if let Message::Text(text) = message {
                let message: ServerMessage = serde_json::from_str(&text).unwrap();
                self.seen.push(message.clone());
                return message;
            }
        }
    }

    /// The latest state if `wanted` accepts it, or else the first later state that it accepts.
    pub async fn state_until(&mut self, wanted: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let latest = self.seen.iter().rev().find_map(|m| match m {
            ServerMessage::State { snapshot } => Some(snapshot.clone()),
            _ => None,
        });
        if let Some(snapshot) = latest
            && wanted(&snapshot)
        {
            return snapshot;
        }
        // The server says its state every second, so waiting for a message would never end when the state does not come.
        let mut last = None;
        let wait = async {
            loop {
                if let ServerMessage::State { snapshot } = self.next().await {
                    if wanted(&snapshot) {
                        return snapshot;
                    }
                    last = Some(snapshot);
                }
            }
        };
        match tokio::time::timeout(Duration::from_secs(60), wait).await {
            Ok(snapshot) => snapshot,
            Err(_) => panic!("the state did not come, the last one is {last:#?}"),
        }
    }

    /// The number of lines in the next answer to an upload.
    pub async fn uploaded(&mut self) -> u32 {
        loop {
            if let ServerMessage::Uploaded { lines } = self.next().await {
                return lines;
            }
        }
    }

    /// The text of the first error.
    pub async fn error(&mut self) -> String {
        loop {
            if let ServerMessage::Error { message, .. } = self.next().await {
                return message;
            }
        }
    }

    /// The kind of the first error.
    pub async fn fault(&mut self) -> Fault {
        loop {
            if let ServerMessage::Error { fault, .. } = self.next().await {
                return fault;
            }
        }
    }

    /// Makes the place of the head the origin, which a job needs.
    pub async fn set_origin(&mut self) {
        self.send(ClientMessage::SetOrigin).await;
        self.state_until(|s| s.origin_set).await;
    }

    pub async fn connect_machine(&mut self, port: &str) {
        self.send(ClientMessage::Connect {
            port: port.to_string(),
        })
        .await;
        self.state_until(|s| matches!(s.connection, Connection::Connected { .. }))
            .await;
    }
}

pub async fn start(fake: bool) -> SocketAddr {
    start_with(Config::from_toml(&format!("fake = {fake}")).unwrap()).await
}

pub async fn start_with(config: Config) -> SocketAddr {
    server::serve(config, ([127, 0, 0, 1], 0).into(), KEY)
        .await
        .unwrap()
        .address
}

/// The sample `square` of cam as the bytes of a toolpath, as a client would send it, and the
/// number of lines of its G-code.
pub fn square() -> (Vec<u8>, usize) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cam/tests/samples/square");
    let svg = std::fs::read_to_string(dir.join("input.svg")).unwrap();
    let operations = std::fs::read_to_string(dir.join("operations.json")).unwrap();
    let operations: Vec<cam::Operation> = serde_json::from_str(&operations).unwrap();
    let toolpath = cam::plan(&geom::svg::import(&svg).unwrap(), &operations).unwrap();
    let lines = post::gcode(&toolpath, &post::Profile::default())
        .unwrap()
        .len();
    (toolpath::to_bytes(&toolpath).unwrap(), lines)
}
