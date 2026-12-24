use server::config::Config;

// `listen` is of a file of 0.3.0 and is ignored.
const EXAMPLE: &str = r#"
listen = "127.0.0.1:7878"
fake = true

[machine]
port = "/dev/ttyUSB1"
baud = 57600

[machine.profile]
power_max = 1000
invert_y = true
scale_x = 1.002
"#;

#[test]
fn the_example_file_is_read() {
    let config = Config::from_toml(EXAMPLE).unwrap();

    assert!(config.fake);
    assert_eq!(config.machine().port.as_deref(), Some("/dev/ttyUSB1"));
    assert_eq!(config.machine().baud, 57600);
    assert_eq!(config.machine().profile.power_max, 1000);
    assert!(config.machine().profile.invert_y);
    assert!(!config.machine().profile.invert_x);
    assert_eq!(config.machine().profile.scale_x, 1.002);
}

#[test]
fn an_empty_file_gives_the_careful_defaults() {
    let config = Config::from_toml("").unwrap();

    assert!(config.remote_motion);
    assert!(!config.fake, "a fake machine only when asked for");
    assert_eq!(config.machine().port, None);
    assert_eq!(config.machine().baud, 115_200);
}

#[test]
fn a_key_that_is_not_known_is_ignored() {
    // A file written by another version must not stop the application.
    assert!(Config::from_toml("fak = true").is_ok());
    assert!(Config::from_toml("[machine]\nprot = \"x\"").is_ok());
    let config = Config::from_toml("[[machines]]\nname = \"Laser\"\nplay_x = 0.0").unwrap();
    assert_eq!(config.machine().name, "Laser");
}

#[test]
fn a_file_that_is_not_there_is_an_error() {
    let error = Config::load(std::path::Path::new("/nonexistent/rezik.toml")).unwrap_err();

    assert!(
        error.to_string().contains("/nonexistent/rezik.toml"),
        "{error}"
    );
}

fn example() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/acceptance/rezik.example.toml");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_example_file_of_the_checklist_is_valid_as_it_is() {
    let config = Config::from_toml(&example()).unwrap();

    assert_eq!(config.machine().port.as_deref(), Some("/dev/ttyUSB1"));
    assert_eq!(config.machine().baud, 115_200);
    assert_eq!(config.machine().profile.power_max, 1000);
    assert!(!config.fake, "the real laser is the default");
}

#[test]
fn every_option_in_the_example_file_is_valid_when_the_comment_is_taken_away() {
    // The options are written as `#key = value`, with no space, and the explanations as `# text`.
    let text: String = example()
        .lines()
        .map(|line| match line.strip_prefix('#') {
            Some(rest) if !rest.is_empty() && !rest.starts_with(' ') => format!("{rest}\n"),
            _ => format!("{line}\n"),
        })
        .collect();

    let config = Config::from_toml(&text).unwrap();

    assert!(
        config.machine().profile.invert_y
            || config.machine().profile.invert_x
            || config.machine().profile.swap_xy
            || config.machine().profile.scale_x != 1.0
            || config.machine().profile.scale_y != 1.0,
        "no option was uncommented"
    );
}

#[test]
fn a_file_with_a_mistake_gives_the_defaults_and_is_never_written() {
    let file = std::env::temp_dir().join(format!("rezik-mistake-{}.toml", std::process::id()));
    std::fs::write(&file, "fake = \"yes\"").unwrap();

    let config = Config::open(&file);
    config.save().unwrap();
    let after = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();

    assert!(config.problem.is_some_and(|p| p.contains("fake")));
    assert_eq!(config.machines.len(), 1);
    assert_eq!(after, "fake = \"yes\"");
    // A file that is not there yet is no mistake, and it is written at the first change.
    let first = Config::open(&file);
    assert_eq!((first.problem, first.file), (None, Some(file)));
}

#[test]
fn a_plotter_is_told_a_speed_in_whole_centimetres_per_second_and_never_more_than_is_set() {
    let plotter = |speed: f64, speed_control: bool| server::config::MachineConfig {
        speed,
        speed_control,
        ..server::config::MachineConfig::default()
    };
    assert_eq!(plotter(100.0, false).told_speed(), None);
    assert_eq!(plotter(100.0, true).told_speed(), Some(10.0));
    assert_eq!(plotter(109.0, true).told_speed(), Some(10.0));
    // The slowest that can be told is 1 cm/s, and a slower one is refused and not made faster.
    assert_eq!(plotter(10.0, true).told_speed(), Some(1.0));
    assert!(plotter(10.0, true).check().is_ok());
    assert!(plotter(9.0, true).check().is_err());
    assert!(plotter(9.0, false).check().is_ok());
    assert_eq!(plotter(5000.0, true).told_speed(), Some(127.0));
}
