//! Jobs that are broken off and gone on with, through the server on the fake machines: what both parts did together is
//! what the whole job does.

mod common;

use common::*;
use server::config::Config;
use server::protocol::*;
use std::path::{Path, PathBuf};
use toolpath::{Op, Point, Toolpath};

type Line = [(f64, f64); 2];

/// A folder of a test, with the configuration, the last job and the pictures of what the machines did.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder =
            std::env::temp_dir().join(format!("rezik-broken-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    /// A server that has its files here, as one that was started again.
    async fn server(&self, machine: &str) -> Client {
        let mut config = Config::from_toml(machine).unwrap();
        config.fake = true;
        config.pictures = Some(self.0.clone());
        config.file = Some(self.0.join("rezik.toml"));
        Client::connect(start_with(config).await).await
    }

    /// The lines that the last job worked, from its picture.
    fn worked(&self, picture: &str) -> Vec<Line> {
        let text = std::fs::read_to_string(self.0.join(picture)).unwrap();
        let mut lines = Vec::new();
        for path in text.lines().filter(|line| line.contains("stroke=\"hsl")) {
            let way = path
                .split(" d=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            let points: Vec<(f64, f64)> = way[1..]
                .split('L')
                .map(|point| {
                    let (x, y) = point.split_once(' ').unwrap();
                    (x.parse().unwrap(), -y.parse::<f64>().unwrap())
                })
                .collect();
            lines.extend(points.windows(2).map(|two| [two[0], two[1]]));
        }
        lines
    }

    fn kept(&self) -> bool {
        self.0.join("last-job.json").exists()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn length(lines: &[Line]) -> f64 {
    lines
        .iter()
        .map(|[a, b]| (b.0 - a.0).hypot(b.1 - a.1))
        .sum()
}

fn far(p: (f64, f64), [a, b]: &Line) -> f64 {
    let d = (b.0 - a.0, b.1 - a.1);
    let t = ((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-12);
    let t = t.clamp(0.0, 1.0);
    (p.0 - a.0 - d.0 * t).hypot(p.1 - a.1 - d.1 * t)
}

/// Every place of `lines` is on one of `on`.
fn covered(lines: &[Line], on: &[Line], what: &str) {
    for [a, b] in lines {
        for k in 0..=20 {
            let share = f64::from(k) / 20.0;
            let p = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
            assert!(on.iter().any(|line| far(p, line) < 0.03), "{what}: {p:?}");
        }
    }
}

/// Two circles of 40 short lines each, 75 mm long together, with their way over the material at the height `up`.
fn circles(up: f64, down: f64, tools: bool, feed: f64) -> (Vec<u8>, Vec<Line>) {
    let mut ops = Vec::new();
    let mut lines = Vec::new();
    for middle in [10.0, 30.0] {
        let at = |k: i32, z: f64| {
            let (sin, cos) = (f64::from(k % 40) * std::f64::consts::TAU / 40.0).sin_cos();
            Point {
                x: middle + 6.0 * cos,
                y: 10.0 + 6.0 * sin,
                z,
            }
        };
        if tools || ops.is_empty() && up > 0.0 {
            ops.push(Op::Tool(if middle < 20.0 { 1 } else { 2 }));
        }
        let to = |to: Point| Op::Feed {
            to,
            power: 200,
            feed,
        };
        ops.push(Op::Rapid(at(0, up)));
        if up > 0.0 {
            ops.push(to(at(0, down)));
        }
        for k in 1..=40 {
            ops.push(to(at(k, down)));
            lines.push([
                (at(k - 1, 0.0).x, at(k - 1, 0.0).y),
                (at(k, 0.0).x, at(k, 0.0).y),
            ]);
        }
        ops.push(Op::Rapid(at(0, up)));
    }
    (toolpath::to_bytes(&Toolpath { ops }).unwrap(), lines)
}

const LASER: &str = "[[machines]]\nname = \"Laser\"\nkind = \"grbl-laser\"\n";
const PLOTTER: &str =
    "[[machines]]\nname = \"Plotter\"\nkind = \"hpgl-plotter\"\nspeed = 200.0\ntool_time = 0.0\n";

fn mill() -> String {
    let tool = |n: u32| {
        format!(
            "[[machines.tools]]\nnumber = {n}\nname = \"T{n}\"\nshape = \"flat\"\ndiameter = 3.0\nangle = 0.0\nfeed = 600.0\nplunge = 200.0\nrpm = 1000\npass_depth = 1.0\n"
        )
    };
    format!(
        "[[machines]]\nname = \"Mill\"\nkind = \"grbl-mill\"\n[machines.profile]\npower_max = 10000\n{}{}",
        tool(1),
        tool(2)
    )
}

async fn connect(client: &mut Client, port: &str) {
    client.connect_machine(port).await;
    let state = client.state_until(|s| s.status.is_some()).await;
    if state.abilities.unlock && state.status.unwrap().state == "Alarm" {
        client.send(ClientMessage::Unlock).await;
    }
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
}

async fn start_job(client: &mut Client, job: &[u8]) {
    client.upload(job.to_vec()).await;
    client.uploaded().await;
    let state = client.state_until(|_| true).await;
    if state.abilities.origin {
        client.set_origin().await;
    }
    if state.abilities.z {
        client.send(ClientMessage::SetZeroZ).await;
        client.state_until(|s| s.z_set).await;
    }
    client.send(ClientMessage::Start).await;
}

/// The state that is waited for, or what there is instead of it after a time in which every job here is long done.
async fn broken(client: &mut Client) -> BrokenJob {
    client
        .state_until(|s| s.broken.is_some())
        .await
        .broken
        .unwrap()
}

/// Goes on from the place that is shown.
async fn go_on(client: &mut Client, holds: bool) {
    let shown = client.state_until(|_| true).await.broken;
    let at = shown.map_or(0.0, |broken| broken.at);
    client.send(ClientMessage::GoOn { at, holds }).await;
}

/// How a job of a test ends too early.
#[derive(Debug, Clone, Copy)]
enum End {
    Stop,
    Alarm,
    Lost,
    /// The application ends and is started again.
    Quit,
}

async fn laser_in_two(name: String, end: End, after: u32) {
    let folder = Folder::new(&name);
    let mut client = folder.server(LASER).await;
    let (job, whole) = circles(0.0, 0.0, false, 5_000.0);
    // The machine counts also the lines before the job: what it is asked when it is connected, and the origin.
    let line = after + 6;
    let port = match end {
        End::Stop | End::Quit => "fake:laser".to_string(),
        End::Alarm => format!("fake:laser?alarm_on={line}:2"),
        End::Lost => format!("fake:laser?drop={line}"),
    };
    connect(&mut client, &port).await;
    start_job(&mut client, &job).await;
    if let End::Stop | End::Quit = end {
        client
            .state_until(|s| matches!(s.job, Job::Running { acked, .. } if acked >= after))
            .await;
        client.send(ClientMessage::Stop).await;
    }
    let ended = broken(&mut client).await;
    assert!(
        ended.chosen && ended.at <= ended.ended && ended.ended - ended.at <= 1.0 + 1e-6,
        "{ended:?}"
    );
    assert!((ended.length - length(&whole)).abs() < 0.1);
    let first = folder.worked("laser.svg");

    if let End::Quit = end {
        client = folder.server(LASER).await;
        assert_eq!(
            broken(&mut client).await,
            ended,
            "it is there after a new start"
        );
    }
    if let End::Lost | End::Quit = end {
        if let End::Lost = end {
            client
                .state_until(|s| matches!(s.connection, Connection::Lost { .. }))
                .await;
        }
        connect(&mut client, "fake:laser").await;
        // Nobody has said that the origin still holds.
        go_on(&mut client, false).await;
        assert!(client.error().await.contains("origin"));
    }
    if let End::Alarm = end {
        client.send(ClientMessage::Unlock).await;
    }
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    let holds = !matches!(end, End::Stop);
    go_on(&mut client, holds).await;
    client.state_until(|s| s.broken.is_none()).await;
    client.state_until(|s| s.job == Job::Finished).await;
    let second = folder.worked("laser.svg");

    let both = [first.clone(), second.clone()].concat();
    covered(&whole, &both, "left out");
    covered(&both, &whole, "cut beside the drawing");
    let twice = length(&both) - length(&whole);
    // One mm on purpose, a line of the drawing, and what the machine did between two reports.
    assert!(twice < 40.0, "{end:?} after {after}: {twice} mm twice");
    assert!(!folder.kept(), "the job is done");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_job_of_a_laser_goes_on_wherever_it_was_broken_off() {
    let mut all = Vec::new();
    for (k, end) in [End::Stop, End::Alarm, End::Lost, End::Quit]
        .into_iter()
        .enumerate()
    {
        for after in [8, 20, 43, 47, 48, 66] {
            all.push(tokio::spawn(laser_in_two(
                format!("laser-{k}-{after}"),
                end,
                after,
            )));
        }
    }
    for one in all {
        one.await.unwrap();
    }
}

async fn mill_in_two(after: u32, second_tool: bool) {
    let folder = Folder::new(&format!("mill-{after}-{second_tool}"));
    let mut client = folder.server(&mill()).await;
    let (job, whole) = circles(5.0, -1.0, true, 6_000.0);
    connect(&mut client, "fake:mill").await;
    start_job(&mut client, &job).await;
    if second_tool {
        client
            .state_until(|s| matches!(s.job, Job::ToolChange { .. }))
            .await;
        client.send(ClientMessage::SetZeroZ).await;
        client.state_until(|s| s.z_set).await;
        client.send(ClientMessage::Continue).await;
        client
            .state_until(|s| matches!(s.job, Job::Running { .. }))
            .await;
    }
    client
        .state_until(|s| matches!(s.job, Job::Running { acked, .. } if acked >= after))
        .await;
    client.send(ClientMessage::Stop).await;
    let ended = broken(&mut client).await;
    assert_eq!(
        (ended.tool, ended.same_tool),
        (Some(1 + u32::from(second_tool)), true)
    );
    let first = folder.worked("mill.svg");

    client
        .state_until(|s| {
            s.status
                .as_ref()
                .is_some_and(|s| s.state != "Run" && s.state != "Hold")
        })
        .await;
    client.send(ClientMessage::Unlock).await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    go_on(&mut client, true).await;
    client.state_until(|s| s.broken.is_none()).await;
    if !second_tool {
        // The next tool as in the whole job.
        client
            .state_until(|s| matches!(s.job, Job::ToolChange { tool: 2, .. }))
            .await;
        client.send(ClientMessage::SetZeroZ).await;
        client.state_until(|s| s.z_set).await;
        client.send(ClientMessage::Continue).await;
    }
    client.state_until(|s| s.job == Job::Finished).await;
    let both = [first, folder.worked("mill.svg")].concat();
    covered(&whole, &both, "left out");
    covered(&both, &whole, "cut beside the drawing");
    assert!(length(&both) - length(&whole) < 45.0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_job_of_a_mill_goes_on_with_the_tool_that_was_in() {
    let all: Vec<_> = [(14, false), (30, false), (14, true), (30, true)]
        .into_iter()
        .map(|(after, second)| tokio::spawn(mill_in_two(after, second)))
        .collect();
    for one in all {
        one.await.unwrap();
    }
}

#[tokio::test]
async fn another_tool_needs_its_own_zero_of_z() {
    let folder = Folder::new("tools");
    let mut client = folder.server(&mill()).await;
    let (job, whole) = circles(5.0, -1.0, true, 6_000.0);
    connect(&mut client, "fake:mill").await;
    start_job(&mut client, &job).await;
    client
        .state_until(|s| matches!(s.job, Job::ToolChange { .. }))
        .await;
    // Stopped while the tool is out: the second one is not in yet, whatever the user says.
    client.send(ClientMessage::Stop).await;
    let ended = broken(&mut client).await;
    assert_eq!((ended.tool, ended.same_tool), (Some(2), false));
    client.send(ClientMessage::Unlock).await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    go_on(&mut client, true).await;
    assert!(client.error().await.contains("zero of Z"));

    // A place that the first tool did.
    client
        .send(ClientMessage::ChoosePlaceNear { x: 10.0, y: 17.0 })
        .await;
    let chosen = client
        .state_until(|s| s.broken.as_ref().is_some_and(|b| b.tool == Some(1)))
        .await
        .broken
        .unwrap();
    assert!(
        (chosen.x - 10.0).hypot(chosen.y - 16.0) < 0.05,
        "{chosen:?}"
    );
    go_on(&mut client, true).await;
    assert!(client.error().await.contains("zero of Z"));

    client
        .send(ClientMessage::ChoosePlaceNear { x: 37.0, y: 10.0 })
        .await;
    client
        .state_until(|s| s.broken.as_ref().is_some_and(|b| b.tool == Some(2)))
        .await;
    client.send(ClientMessage::SetZeroZ).await;
    client.state_until(|s| s.z_set).await;
    go_on(&mut client, true).await;
    client.state_until(|s| s.job == Job::Finished).await;
    covered(
        &folder.worked("mill.svg"),
        &whole[40..],
        "the circle of the second tool",
    );
}

#[tokio::test]
async fn on_a_plotter_the_place_is_chosen_by_hand() {
    let folder = Folder::new("plotter");
    let mut client = folder.server(PLOTTER).await;
    let (job, whole) = circles(0.0, 0.0, false, 600.0);
    connect(&mut client, "fake:plotter").await;
    start_job(&mut client, &job).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { acked, .. } if acked >= 50))
        .await;
    client.send(ClientMessage::Stop).await;
    assert!(!broken(&mut client).await.chosen);
    go_on(&mut client, true).await;
    assert!(client.error().await.contains("choose the place"));

    client
        .send(ClientMessage::ChoosePlaceNear { x: 30.0, y: 16.0 })
        .await;
    let chosen = client
        .state_until(|s| s.broken.as_ref().is_some_and(|b| b.chosen))
        .await
        .broken
        .unwrap();
    assert!(
        (chosen.x - 30.0).hypot(chosen.y - 16.0) < 0.05,
        "{chosen:?}"
    );
    go_on(&mut client, false).await;
    client.state_until(|s| s.job == Job::Finished).await;
    // A quarter of the second circle was cut before the chosen place.
    let rest = folder.worked("plotter.svg");
    covered(&whole[50..], &rest, "left out");
    covered(&rest, &whole[50..], "not chosen");
}

#[tokio::test]
async fn a_broken_job_is_forgotten_when_it_is_not_wanted() {
    let folder = Folder::new("forget");
    let mut client = folder.server(LASER).await;
    let (job, _) = circles(0.0, 0.0, false, 5_000.0);
    connect(&mut client, "fake:laser").await;
    go_on(&mut client, true).await;
    assert!(client.error().await.contains("no job was broken off"));
    start_job(&mut client, &job).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { acked, .. } if acked >= 20))
        .await;
    // While it runs there is nothing to choose.
    client
        .send(ClientMessage::ChoosePlace { at: Some(5.0) })
        .await;
    assert!(client.error().await.contains("running"));
    client.send(ClientMessage::Stop).await;
    let offered = broken(&mut client).await;
    let length = offered.length;
    client
        .send(ClientMessage::ChoosePlace { at: Some(1e9) })
        .await;
    let chosen = client
        .state_until(|s| s.broken.as_ref().is_some_and(|b| b.at > length - 0.1))
        .await;
    assert!(chosen.broken.unwrap().at < length);
    client.send(ClientMessage::ChoosePlace { at: None }).await;
    client
        .state_until(|s| s.broken.as_ref() == Some(&offered))
        .await;
    // Another machine of this computer has nothing to do with it.
    let other = folder.server(PLOTTER).await.state_until(|_| true).await;
    assert_eq!(other.broken, None);

    assert!(folder.kept());
    client.send(ClientMessage::ForgetBroken).await;
    client.state_until(|s| s.broken.is_none()).await;
    assert!(!folder.kept());
    assert!(!Path::new(&folder.0).join("last-job-place.json").exists());
}

/// A mill whose first tool is done, and that waits for the second one.
async fn at_the_change(folder: &Folder) -> (Client, Vec<Line>) {
    let mut client = folder.server(&mill()).await;
    let (job, whole) = circles(5.0, -1.0, true, 6_000.0);
    connect(&mut client, "fake:mill").await;
    start_job(&mut client, &job).await;
    client
        .state_until(|s| matches!(s.job, Job::ToolChange { .. }))
        .await;
    (client, whole)
}

#[tokio::test]
async fn continue_that_comes_twice_or_too_early_skips_no_tool() {
    let folder = Folder::new("twice");
    let (mut client, whole) = at_the_change(&folder).await;
    client.send(ClientMessage::SetZeroZ).await;
    client.state_until(|s| s.z_set).await;
    // The machine moves still, so it refuses the program.
    client.send(ClientMessage::Jog { dx: 200.0, dy: 0.0 }).await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Jog"))
        .await;
    client.send(ClientMessage::Continue).await;
    assert!(client.error().await.contains("not idle"));
    client.send(ClientMessage::JogCancel).await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    client.send(ClientMessage::Continue).await;
    client.send(ClientMessage::Continue).await;
    assert!(client.error().await.contains("running"));
    client.state_until(|s| s.job == Job::Finished).await;
    covered(&whole, &folder.worked("mill.svg"), "left out");
}

#[tokio::test]
async fn a_job_that_was_moved_says_its_places_in_the_drawing() {
    let folder = Folder::new("laid");
    let mut client = folder.server(LASER).await;
    connect(&mut client, "fake:laser").await;
    let places = async |client: &mut Client, laid: Option<(f64, f64)>| {
        client.upload(circles(0.0, 0.0, false, 5_000.0).0).await;
        client.uploaded().await;
        if let Some((x, y)) = laid {
            client.send(ClientMessage::Laid { x, y }).await;
            client.state_until(|s| s.laid.is_some()).await;
        }
        client.set_origin().await;
        client.send(ClientMessage::Start).await;
        client
            .state_until(|s| matches!(s.job, Job::Running { acked, .. } if acked >= 20))
            .await;
        client.send(ClientMessage::Stop).await;
        broken(client).await;
        client
            .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
            .await;
        client
            .send(ClientMessage::ChoosePlace { at: Some(30.0) })
            .await;
        let shown = client
            .state_until(|s| s.broken.as_ref().is_some_and(|b| b.at == 30.0))
            .await;
        assert_eq!(shown.laid, laid);
        shown.broken.unwrap()
    };
    let drawn = places(&mut client, None).await;
    let moved = places(&mut client, Some((50.0, -30.0))).await;
    assert!((moved.x - drawn.x - 50.0).abs() < 1e-6 && (moved.y - drawn.y + 30.0).abs() < 1e-6);

    // A click beside the moved drawing chooses the place there, and the server knows it also after a new start.
    let chosen = async |client: &mut Client| {
        client
            .send(ClientMessage::ChoosePlace { at: Some(5.0) })
            .await;
        client
            .state_until(|s| s.broken.as_ref().is_some_and(|b| b.at == 5.0))
            .await;
        let (x, y) = (moved.x, moved.y);
        client.send(ClientMessage::ChoosePlaceNear { x, y }).await;
        let shown = client
            .state_until(|s| s.broken.as_ref().is_some_and(|b| b.at != 5.0))
            .await;
        shown.broken.unwrap().at
    };
    assert!((chosen(&mut client).await - 30.0).abs() < 0.1);
    let mut client = folder.server(LASER).await;
    broken(&mut client).await;
    assert!((chosen(&mut client).await - 30.0).abs() < 0.1);

    // Only who has uploaded a job may say where it lies.
    client.send(ClientMessage::Laid { x: 1.0, y: 1.0 }).await;
    assert!(client.error().await.contains("prepare"));
}

#[tokio::test]
async fn a_job_after_an_outline_that_ended_in_an_alarm_is_a_job() {
    let folder = Folder::new("alarmed");
    let mut client = folder.server(LASER).await;
    connect(&mut client, "fake:laser?alarm_on=8:2").await;
    client.upload(circles(0.0, 0.0, false, 5_000.0).0).await;
    client.uploaded().await;
    client.set_origin().await;
    client.send(ClientMessage::Outline).await;
    client
        .state_until(|s| matches!(s.job, Job::Failed { .. }))
        .await;
    client.send(ClientMessage::Unlock).await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    client.set_origin().await;
    client.send(ClientMessage::Start).await;
    // Of an outline it would be ready again and have no time.
    let done = client
        .state_until(|s| {
            matches!(s.job, Job::Finished)
                || matches!(s.job, Job::Loaded { .. })
                    && s.status.as_ref().is_some_and(|s| s.state == "Run")
        })
        .await;
    assert_eq!(done.job, Job::Finished);
    assert!(done.time.is_some());
}

#[tokio::test]
async fn an_outline_and_a_start_at_once_are_not_mixed_up() {
    let folder = Folder::new("mixed");
    let mut client = folder.server(&mill()).await;
    let (job, _) = circles(5.0, -1.0, true, 6_000.0);
    connect(&mut client, "fake:mill").await;
    client.upload(job).await;
    client.uploaded().await;
    client.set_origin().await;
    client.send(ClientMessage::SetZeroZ).await;
    client.state_until(|s| s.z_set).await;
    client.send(ClientMessage::Outline).await;
    client.send(ClientMessage::Start).await;
    assert!(client.error().await.contains("running"));
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    client
        .state_until(|s| matches!(s.job, Job::Loaded { .. }))
        .await;

    client.send(ClientMessage::Start).await;
    client.send(ClientMessage::Outline).await;
    assert!(client.error().await.contains("running"));
    client
        .state_until(|s| matches!(s.job, Job::ToolChange { tool: 2, .. }))
        .await;
}

#[tokio::test]
async fn nothing_takes_the_job_away_during_a_change_of_the_tool() {
    let folder = Folder::new("change");
    let (mut client, _) = at_the_change(&folder).await;
    let settings = client.state_until(|_| true).await.settings;
    client.send(ClientMessage::SetSettings { settings }).await;
    assert!(client.error().await.contains("tool change"));
    client.upload(circles(5.0, -1.0, true, 6_000.0).0).await;
    assert!(client.error().await.contains("tool change"));
    client.send(ClientMessage::Stop).await;
    assert_eq!(broken(&mut client).await.tool, Some(2));
}

#[tokio::test]
async fn a_zero_of_z_is_that_of_the_tool_it_was_set_for() {
    let folder = Folder::new("zero");
    let (mut client, _) = at_the_change(&folder).await;
    client.send(ClientMessage::Stop).await;
    broken(&mut client).await;
    client.send(ClientMessage::Unlock).await;
    client
        .state_until(|s| s.status.as_ref().is_some_and(|s| s.state == "Idle"))
        .await;
    client.send(ClientMessage::SetZeroZ).await;
    client
        .state_until(|s| s.broken.as_ref().is_some_and(|b| b.same_tool))
        .await;
    // Another client has chosen another place than the one that was seen.
    client
        .send(ClientMessage::GoOn {
            at: 3.0,
            holds: true,
        })
        .await;
    assert!(client.error().await.contains("another place"));
    // The first tool is needed there, and the zero is that of the second one.
    client
        .send(ClientMessage::ChoosePlaceNear { x: 10.0, y: 17.0 })
        .await;
    client
        .state_until(|s| {
            s.broken
                .as_ref()
                .is_some_and(|b| b.tool == Some(1) && !b.same_tool)
        })
        .await;
    go_on(&mut client, true).await;
    assert!(client.error().await.contains("zero of Z"));
}

#[tokio::test]
async fn a_plotter_goes_on_at_the_speed_of_the_settings_and_from_where_it_stands() {
    let folder = Folder::new("pace");
    let machine = PLOTTER.replace("speed = 200.0", "speed = 100.0\nspeed_control = true");
    let mut client = folder.server(&machine).await;
    // Far along the roll, and then many short lines at its beginning.
    let to = |x: f64, y: f64| Op::Feed {
        to: Point { x, y, z: 0.0 },
        power: 200,
        feed: 600.0,
    };
    let mut ops = vec![Op::Rapid(Point {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    })];
    ops.extend((1..200).map(|k| to(f64::from(k) * 0.5, f64::from(k % 2))));
    ops.extend((0..20).map(|k| to(400.0 + f64::from(k) * 5.0, 0.0)));
    let job = toolpath::to_bytes(&Toolpath { ops }).unwrap();
    connect(&mut client, "fake:plotter?speed=200").await;
    let mut settings = client.state_until(|_| true).await.settings;
    settings.speed = 200.0;
    start_job(&mut client, &job).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { acked, .. } if acked >= 206))
        .await;
    client.send(ClientMessage::Stop).await;
    broken(&mut client).await;
    client.send(ClientMessage::SetSettings { settings }).await;
    client.state_until(|s| s.settings.speed == 200.0).await;
    client
        .send(ClientMessage::ChoosePlaceNear { x: 1.0, y: 0.0 })
        .await;
    client
        .state_until(|s| s.broken.as_ref().is_some_and(|b| b.chosen))
        .await;
    go_on(&mut client, true).await;
    let ended = client
        .state_until(|s| matches!(s.job, Job::Finished | Job::Failed { .. }))
        .await;
    assert_eq!(ended.job, Job::Finished);
    let rest = folder.worked("plotter.svg");
    let short = rest.iter().filter(|line| length(&[**line]) < 2.0).count();
    assert_eq!(short, 197, "commands were lost");
}

#[cfg(unix)]
#[tokio::test]
async fn a_finished_job_is_not_offered_after_a_write_that_failed() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("unwritten");
    let mut client = folder.server(LASER).await;
    let (job, _) = circles(0.0, 0.0, false, 1_200.0);
    let may = |mode| {
        std::fs::set_permissions(&folder.0, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    connect(&mut client, "fake:laser").await;
    start_job(&mut client, &job).await;
    client
        .state_until(|s| matches!(s.job, Job::Running { .. }))
        .await;
    may(0o555);
    // Root writes anywhere.
    if std::fs::write(folder.0.join("try"), "").is_err() {
        assert!(client.error().await.contains("cannot be kept"));
    }
    may(0o755);
    client.state_until(|s| s.job == Job::Finished).await;
    assert!(!folder.kept(), "the job is done");
}
