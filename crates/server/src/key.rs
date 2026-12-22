//! The key that a client on another computer needs.

use std::io;
use std::path::Path;

/// The key in the file `key` of the folder, if the server has made one.
pub fn read(dir: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(dir.join("key")) {
        Ok(text) => Ok(Some(text.trim().to_string()).filter(|key| !key.is_empty())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// The key of the folder; one is made at the first start, or after the file was deleted. It is
/// 64 random bits, short enough to be typed on another computer.
pub fn read_or_make(dir: &Path) -> io::Result<String> {
    if let Some(key) = read(dir)? {
        return Ok(key);
    }
    let key = format!("{:016x}", getrandom::u64().map_err(io::Error::other)?);
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("key"), format!("{key}\n"))?;
    Ok(key)
}
