//! Who may connect, and what a client on another computer may do.

mod common;

use common::*;
use futures_util::StreamExt;
use server::config::Config;
use server::protocol::*;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// An address of this computer that is not loopback, so that a client there looks like one on
/// another computer. Nothing is sent: connecting a UDP socket only chooses the way.
fn network_address() -> IpAddr {
    let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
    socket
        .connect("192.0.2.1:9")
        .expect("this test needs a computer with a network");
    socket.local_addr().unwrap().ip()
}

async fn start_in_network(config: &str) -> SocketAddr {
    let config = Config::from_toml(config).unwrap();
    server::serve(config, (network_address(), 0).into(), KEY)
        .await
        .unwrap()
        .address
}

async fn client_with(address: SocketAddr, query: &str) -> Client {
    let (ws, _) = connect_async(format!("ws://{address}/ws{query}"))
        .await
        .unwrap();
    Client {
        ws,
        seen: Vec::new(),
    }
}

#[tokio::test]
async fn a_client_from_the_network_needs_the_key() {
    let address = start_in_network("fake = true").await;

    for query in [
        "",
        "?key=",
        "?key=0123456789abcdee",
        "?other=0123456789abcdef",
    ] {
        let mut client = client_with(address, query).await;
        // The version first, so that a client of another version learns that.
        assert!(matches!(client.next().await, ServerMessage::Hello { .. }));
        assert_eq!(client.fault().await, Fault::WrongKey, "{query}");
        assert!(!matches!(client.ws.next().await, Some(Ok(m)) if m.is_text()));
    }
    let mut client = client_with(address, &format!("?key={KEY}")).await;
    client.connect_machine("fake:laser").await;
}

#[tokio::test]
async fn a_client_on_this_computer_needs_no_key_but_a_web_page_is_refused() {
    let address = start(true).await;
    let from = async |origin: &str| {
        let mut request = format!("ws://{address}/ws").into_client_request().unwrap();
        request
            .headers_mut()
            .insert("origin", origin.parse().unwrap());
        connect_async(request).await
    };

    for origin in ["https://example.com", "http://localhost", "null"] {
        assert!(from(origin).await.is_err(), "{origin}");
    }
    for origin in ["tauri://localhost", "http://tauri.localhost"] {
        assert!(from(origin).await.is_ok(), "{origin}");
    }
}

#[tokio::test]
async fn a_server_may_forbid_other_computers_to_move_the_machine_but_not_to_stop_it() {
    let address = start_in_network("fake = true\nremote_motion = false").await;
    let mut client = client_with(address, &format!("?key={KEY}")).await;
    client.connect_machine("fake:mill").await;

    for message in [
        ClientMessage::Start,
        ClientMessage::Resume,
        ClientMessage::Continue,
        ClientMessage::Outline,
        ClientMessage::GoToOrigin,
        ClientMessage::Home,
        ClientMessage::ProbeZ,
        ClientMessage::Jog { dx: 1.0, dy: 0.0 },
        ClientMessage::JogZ { dz: 1.0 },
        ClientMessage::AdjustFeed { by: 10 },
        ClientMessage::AdjustPower { by: 0 },
    ] {
        client.send(message.clone()).await;
        let error = client.error().await;
        assert!(error.contains("remote_motion"), "{message:?}: {error}");
    }
    let (bytes, _) = square();
    client.upload(bytes).await;
    client.send(ClientMessage::AdjustFeed { by: -10 }).await;
    client.send(ClientMessage::Stop).await;
    client.send(ClientMessage::ListPorts).await;
    loop {
        match client.next().await {
            ServerMessage::Ports { .. } => break,
            ServerMessage::Error { message, .. } => {
                assert!(!message.contains("remote_motion"), "{message}")
            }
            _ => {}
        }
    }
}

#[tokio::test]
async fn only_the_client_that_prepared_a_job_starts_it() {
    let address = start(true).await;
    let mut first = Client::connect(address).await;
    let mut second = Client::connect(address).await;
    first.connect_machine("fake:laser").await;
    first.set_origin().await;
    first.upload(square().0).await;
    first.uploaded().await;
    second.upload(square().0).await;
    second.uploaded().await;

    first.send(ClientMessage::Start).await;
    assert!(first.error().await.contains("not prepared here"));
    second.send(ClientMessage::Start).await;
    second.state_until(|s| s.job == Job::Finished).await;
}

#[tokio::test]
async fn the_state_comes_also_when_nothing_changes() {
    let mut client = Client::connect(start(true).await).await;
    let begin = Instant::now();
    let mut states = 0;
    while states < 4 {
        if matches!(client.next().await, ServerMessage::State { .. }) {
            states += 1;
        }
    }
    // The first at once, one with the first tick, then one a second.
    assert!(begin.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn a_server_that_ends_stops_the_job_first() {
    let config = Config::from_toml("fake = true").unwrap();
    let mut server = server::serve(config, ([127, 0, 0, 1], 0).into(), KEY)
        .await
        .unwrap();
    // With nothing to stop it ends at once.
    server.stop_machine().await;
    let mut client = Client::connect(server.address).await;
    client.connect_machine("fake:laser?line_ms=200").await;
    client.set_origin().await;
    client.upload(square().0).await;
    client.uploaded().await;
    client.send(ClientMessage::Start).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;

    server.stop_machine().await;

    client.state_until(|s| s.job == Job::Stopped).await;
}

#[cfg(unix)]
#[tokio::test]
async fn the_program_ends_when_the_system_asks_it_to() {
    let dir = std::env::temp_dir().join(format!("rezik-term-{}", std::process::id()));
    let mut running = Program(
        Command::new(env!("CARGO_BIN_EXE_rezik-server"))
            .arg("--dir")
            .arg(&dir)
            .args(["--listen", "127.0.0.1:0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    let output = running.0.stdout.take().unwrap();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(output), &mut line).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    Command::new("kill")
        .arg(running.0.id().to_string())
        .status()
        .unwrap();

    assert!(running.0.wait().unwrap().success());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The program, ended with the test.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
async fn the_program_makes_its_key_once_and_tells_a_client_of_a_mistake_in_its_file() {
    use std::io::{BufRead, BufReader};
    let dir = std::env::temp_dir().join(format!("rezik-server-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rezik.toml"), "fake = \"yes\"").unwrap();
    let program = |arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rezik-server"));
        command.arg("--dir").arg(&dir).args(arguments);
        command
    };
    assert!(!program(&["key"]).output().unwrap().status.success());
    assert!(!program(&["--lisen"]).output().unwrap().status.success());

    let mut keys = Vec::new();
    for _ in 0..2 {
        let mut running = Program(
            program(&["--listen", "127.0.0.1:0"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut line = String::new();
        BufReader::new(running.0.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let address = line.trim().strip_prefix("listening on ").unwrap();
        let mut client = Client::connect(address.parse().unwrap()).await;
        let ServerMessage::Hello { problem, .. } = client.next().await else {
            panic!("no Hello")
        };
        assert!(problem.is_some_and(|p| p.contains("fake")));
        keys.push(String::from_utf8(program(&["key"]).output().unwrap().stdout).unwrap());
    }
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(keys[0].trim().len(), 16);
    assert_eq!(keys[0], keys[1]);
}
