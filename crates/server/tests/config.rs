use server::config::Config;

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

    assert_eq!(config.listen.to_string(), "127.0.0.1:7878");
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

    assert!(config.listen.ip().is_loopback());
    assert_eq!(config.listen.port(), 0, "a free port");
    assert!(!config.fake, "a fake machine only when asked for");
    assert_eq!(config.machine().port, None);
    assert_eq!(config.machine().baud, 115_200);
}

#[test]
fn the_server_does_not_listen_on_the_network() {
    for address in ["0.0.0.0:7878", "192.168.1.5:7878", "[::]:7878"] {
        let error = Config::from_toml(&format!("listen = \"{address}\"")).unwrap_err();

        assert!(error.to_string().contains("loopback"), "{address}: {error}");
    }
    assert!(Config::from_toml("listen = \"[::1]:7878\"").is_ok());
}

#[test]
fn a_misspelled_key_is_an_error_and_not_silently_ignored() {
    assert!(Config::from_toml("fak = true").is_err());
    assert!(Config::from_toml("[machine]\nprot = \"x\"").is_err());
}

#[test]
fn a_file_that_is_not_there_is_an_error() {
    let error = Config::load(std::path::Path::new("/nonexistent/rezik.toml")).unwrap_err();

    assert!(
        error.to_string().contains("/nonexistent/rezik.toml"),
        "{error}"
    );
}

#[test]
fn a_misspelled_key_of_the_profile_is_an_error_too() {
    // A calibration that is silently not applied would cut the wrong size.
    assert!(Config::from_toml("[machine.profile]\nscal_x = 1.01").is_err());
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
