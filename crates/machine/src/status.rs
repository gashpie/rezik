//! The report that GRBL gives to `?`: `<Idle|MPos:0.000,0.000,0.000|FS:0,0|...>`.

/// What the machine is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Idle,
    Run,
    /// Feed hold: 0 when the machine stands and is ready to resume, 1 while it is still slowing
    /// down.
    Hold(u8),
    Alarm,
    /// The door state, which ignores every line until a soft reset.
    Door,
    /// Another state, by its name: `Jog`, `Home`, `Check`, `Sleep`.
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub state: State,
    /// The position in mm (`MPos`, or `WPos` if that is what the machine reports).
    pub position: Option<(f64, f64, f64)>,
    /// The circuit of the probe is closed: `P` in the pins (`Pn:P`).
    pub probe: bool,
}

fn position(field: &str) -> Option<(f64, f64, f64)> {
    let numbers = field
        .strip_prefix("MPos:")
        .or_else(|| field.strip_prefix("WPos:"))?;
    xyz(numbers)
}

/// X, Y and Z, the first three of the numbers. A board built for more axes (the mill reports
/// `MPos:0.000,0.000,0.000,0.000`, with A) says them after these, and they are not used.
fn xyz(numbers: &str) -> Option<(f64, f64, f64)> {
    let mut parts = numbers.split(',').map(|part| part.parse::<f64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// The last report in `text`, which may have lines before it, such as `[MSG:Check door]`. A
/// number after the state (`Door:0`, `Hold:1`) is dropped. A position that cannot be read is
/// `None`, and the state is still known.
pub fn parse_status(text: &str) -> Option<Status> {
    let start = text.rfind('<')?;
    let report = &text[start + 1..];
    let report = &report[..report.find('>')?];
    let mut fields = report.split('|');
    let mut head = fields.next()?.split(':');
    let fields: Vec<&str> = fields.collect();
    let name = head.next()?;
    let number = head.next().and_then(|n| n.parse::<u8>().ok());
    if name.is_empty() {
        return None;
    }
    let state = match name {
        "Idle" => State::Idle,
        "Run" => State::Run,
        "Hold" => State::Hold(number.unwrap_or(1)),
        "Alarm" => State::Alarm,
        "Door" => State::Door,
        other => State::Other(other.to_string()),
    };
    Some(Status {
        state,
        position: fields.iter().find_map(|field| position(field)),
        probe: fields.iter().any(|field| {
            field
                .strip_prefix("Pn:")
                .is_some_and(|pins| pins.contains('P'))
        }),
    })
}

/// The offset of the work coordinates, if the report has it (`WCO:10.000,5.000,0.000`): where the
/// work zero is in the coordinates of the machine. GRBL sends it now and then, and after a change.
pub fn parse_offset(text: &str) -> Option<(f64, f64, f64)> {
    let start = text.rfind('<')?;
    let report = &text[start + 1..];
    let report = &report[..report.find('>')?];
    let numbers = report
        .split('|')
        .find_map(|field| field.strip_prefix("WCO:"))?;
    xyz(numbers)
}

/// The feed and the power in % of what is programmed, if the report has them (`Ov:110,100,90`, with the rapids in
/// the middle). GRBL sends them now and then, and after a change.
pub fn parse_adjusted(text: &str) -> Option<(u8, u8)> {
    let report = &text[text.rfind('<')? + 1..];
    let report = &report[..report.find('>')?];
    let mut numbers = report
        .split('|')
        .find_map(|field| field.strip_prefix("Ov:"))?
        .split(',')
        .map(|n| n.parse().ok());
    Some((numbers.next()??, numbers.nth(1)??))
}

/// The offset of the work coordinates from the answer to `$#`: `[G54:...]` and `[G92:...]` added,
/// and `[TLO:...]` on Z. None without G54.
pub fn parse_parameters(lines: &[String]) -> Option<(f64, f64, f64)> {
    let field = |name: &str| {
        lines
            .iter()
            .find_map(|line| line.trim().strip_prefix(name)?.strip_suffix(']'))
    };
    let g54 = xyz(field("[G54:")?)?;
    let g92 = field("[G92:").and_then(xyz).unwrap_or((0.0, 0.0, 0.0));
    let tlo = field("[TLO:")
        .and_then(|t| t.parse::<f64>().ok())
        .unwrap_or(0.0);
    Some((g54.0 + g92.0, g54.1 + g92.1, g54.2 + g92.2 + tlo))
}
