use machine::status::{State, Status, parse_status};

fn pos(x: f64, y: f64, z: f64) -> Option<(f64, f64, f64)> {
    Some((x, y, z))
}

#[test]
fn an_idle_laser_with_overrides() {
    // Real, from the laser (docs/experiments/e3-laser-20261117.txt).
    let status =
        parse_status("<Idle|MPos:3.500,48.700,0.000|FS:0,0|Pn:Z0|Ov:100,100,100>").unwrap();

    assert_eq!(
        status,
        Status {
            state: State::Idle,
            position: pos(3.5, 48.7, 0.0),
            probe: false,
        }
    );
}

#[test]
fn an_alarm() {
    let status =
        parse_status("<Alarm|MPos:0.000,0.000,0.000|FS:0,0|Pn:Z0|WCO:0.000,0.000,0.000>").unwrap();

    assert_eq!(status.state, State::Alarm);
}

#[test]
fn the_door_state_and_the_message_before_it() {
    // The board sends the message and the report together after `$X`.
    let text = "[MSG:Check door]\r\n<Door:0|MPos:0.000,0.000,0.000|FS:0,0|Pn:Z0|Ov:99,5,99>";

    assert_eq!(parse_status(text).unwrap().state, State::Door);
    assert_eq!(
        parse_status("<Door:1|MPos:1.000,2.000,0.000>")
            .unwrap()
            .state,
        State::Door
    );
}

#[test]
fn run_and_hold_with_the_number_of_the_hold() {
    // Real, from grbl-sim.
    let run =
        parse_status("<Run|MPos:3.244,3.244,0.000|FS:707,0|Pn:PXYZRHS|WCO:0.000,0.000,0.000>")
            .unwrap();
    assert_eq!(
        run,
        Status {
            state: State::Run,
            position: pos(3.244, 3.244, 0.0),
            probe: true,
        }
    );

    assert_eq!(
        parse_status("<Hold:0|MPos:0.000,0.000,0.000>")
            .unwrap()
            .state,
        State::Hold(0)
    );
    assert_eq!(
        parse_status("<Hold:1|MPos:0.000,0.000,0.000>")
            .unwrap()
            .state,
        State::Hold(1)
    );
}

#[test]
fn a_state_that_is_not_known_is_kept_by_name() {
    assert_eq!(
        parse_status("<Jog|MPos:0.000,0.000,0.000>").unwrap().state,
        State::Other("Jog".to_string())
    );
    assert_eq!(
        parse_status("<Check>").unwrap().state,
        State::Other("Check".to_string())
    );
}

#[test]
fn a_report_without_a_position_has_none() {
    assert_eq!(parse_status("<Idle|FS:0,0>").unwrap().position, None);
}

#[test]
fn work_position_counts_as_a_position_too() {
    assert_eq!(
        parse_status("<Idle|WPos:1.500,-2.000,0.000>")
            .unwrap()
            .position,
        pos(1.5, -2.0, 0.0)
    );
}

#[test]
fn the_last_report_in_a_text_wins() {
    let text = "<Run|MPos:1.000,0.000,0.000>\r\nok\r\n<Idle|MPos:2.000,0.000,0.000>";

    assert_eq!(parse_status(text).unwrap().state, State::Idle);
}

#[test]
fn something_that_is_not_a_report_is_nothing() {
    assert_eq!(parse_status("ok"), None);
    assert_eq!(parse_status(""), None);
    assert_eq!(parse_status("<Idle|MPos:0.000"), None, "not closed");
    assert_eq!(parse_status("<>"), None);
}

#[test]
fn a_damaged_position_is_not_a_reason_to_lose_the_state() {
    let status = parse_status("<Run|MPos:1.0,xx,0.0|FS:0,0>").unwrap();

    assert_eq!(status.state, State::Run);
    assert_eq!(status.position, None);
}

#[test]
fn the_offset_of_the_work_coordinates_is_read_when_the_report_has_it() {
    use machine::status::parse_offset;

    assert_eq!(
        parse_offset("ok<Idle|MPos:3.500,48.700,0.000|FS:0,0|WCO:1.500,-2.000,0.000>"),
        pos(1.5, -2.0, 0.0)
    );
    assert_eq!(
        parse_offset("<Idle|MPos:3.500,48.700,0.000|FS:0,0|Ov:100,100,100>"),
        None
    );
    assert_eq!(parse_offset("<Idle|MPos:0,0,0|WCO:1.5,x,0>"), None);
    assert_eq!(parse_offset("WCO:1,2,3"), None);
}

#[test]
fn a_board_with_a_fourth_axis() {
    // The mill is built for an A axis ($103), and reports it after X, Y and Z.
    let text = "<Idle|MPos:10.000,20.000,-5.000,0.000|FS:0,0|WCO:1.000,2.000,-15.000,0.000>";

    assert_eq!(parse_status(text).unwrap().position, pos(10.0, 20.0, -5.0));
    assert_eq!(machine::status::parse_offset(text), Some((1.0, 2.0, -15.0)));
}

#[test]
fn the_work_zero_from_the_parameters() {
    // Real, from the mill after Rezik set its origin and zero of Z.
    let lines: Vec<String> = [
        "[G54:0.000,-10.000,-39.900,0.000]",
        "[G55:0.000,0.000,0.000,0.000]",
        "[G92:1.000,0.000,0.000,0.000]",
        "[TLO:0.500]",
        "[PRB:0.000,0.000,0.000,0.000:0]",
        "ok",
    ]
    .map(String::from)
    .to_vec();

    assert_eq!(
        machine::status::parse_parameters(&lines),
        Some((1.0, -10.0, -39.4))
    );
    assert_eq!(machine::status::parse_parameters(&["ok".to_string()]), None);
}

#[test]
fn the_pin_of_the_probe() {
    let touching = parse_status("<Idle|MPos:0.000,0.000,0.000,0.000|FS:0,0|Pn:PZ>").unwrap();
    assert!(touching.probe);
    // `Pn:Z0` of the laser has no probe in it, and with no `Pn` no pin is on.
    assert!(
        !parse_status("<Idle|MPos:0.000,0.000,0.000|Pn:Z0>")
            .unwrap()
            .probe
    );
    assert!(
        !parse_status("<Idle|MPos:0.000,0.000,0.000|FS:0,0>")
            .unwrap()
            .probe
    );
}

#[test]
fn the_feed_and_the_power_in_percent_are_read_when_they_are_there() {
    use machine::status::parse_adjusted;
    let text = "ok<Run|MPos:0.000,0.000,0.000|FS:500,0|Ov:110,100,90|A:S>";
    assert_eq!(parse_adjusted(text), Some((110, 90)));
    assert_eq!(parse_adjusted("<Idle|MPos:0,0,0|FS:0,0>"), None);
    assert_eq!(parse_adjusted("<Idle|Ov:110>"), None);
}
