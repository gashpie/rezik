//! A copy of the open project while it has changes that are not saved, so that a crash or a power cut does not take them.
//!
//! Each window that runs has a directory of its own, held by a lock that the system lets go when the program ends in
//! any way. A copy that lies in a directory which nobody holds was left by a program that did not end well.

use crate::session::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize)]
struct Copy {
    /// Where the project is saved, if it is.
    path: Option<PathBuf>,
    /// The project file as it would be saved.
    project: String,
}

pub struct Backup {
    dir: PathBuf,
    /// Held as long as the program runs.
    _lock: File,
    /// The copy of this window. The others in the directory were left by those before it.
    own: PathBuf,
}

const NAME: &str = "copy";

fn left_in(dir: &Path) -> Vec<PathBuf> {
    let mut copies: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ending| ending == NAME))
        .collect();
    // The names are times, so this is the newest first.
    copies.sort_by(|a, b| b.cmp(a));
    copies
}

impl Backup {
    /// Takes a directory that no running program holds, one with a copy left in it before the others.
    pub fn start(base: &Path) -> Result<Backup, String> {
        let wrong = |e: std::io::Error| format!("{}: {e}", base.display());
        let mut free = None;
        for k in 1..=100 {
            let dir = base.join(k.to_string());
            let is_new = !dir.exists();
            fs::create_dir_all(&dir).map_err(wrong)?;
            let lock = File::create(dir.join("lock")).map_err(wrong)?;
            if lock.try_lock().is_ok() {
                let found = !left_in(&dir).is_empty();
                if found || free.is_none() {
                    free = Some((dir, lock));
                }
                if found {
                    break;
                }
            }
            // The directories are taken in their order, so there is nothing after a new one.
            if is_new && free.is_some() {
                break;
            }
        }
        let (dir, lock) = free.ok_or_else(|| format!("{}: all are taken", base.display()))?;
        let mut now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let named = |now: u128| dir.join(format!("{now:020}.{NAME}"));
        // The copy of a program that began in the same millisecond is not this one.
        while named(now).exists() {
            now += 1;
        }
        let own = named(now);
        Ok(Backup {
            dir,
            _lock: lock,
            own,
        })
    }

    fn found(&self) -> Vec<PathBuf> {
        left_in(&self.dir)
            .into_iter()
            .filter(|path| *path != self.own)
            .collect()
    }

    /// The last copy that was left, for a question to the user: the name of its project and when it was made, in ms.
    pub fn last(&self) -> Value {
        let Some(path) = self.found().into_iter().next() else {
            return Value::Null;
        };
        let time = fs::metadata(&path)
            .and_then(|about| about.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|time| time.as_millis() as u64);
        let name = read(&path)
            .ok()
            .and_then(|copy| Some(copy.path?.file_name()?.to_string_lossy().into_owned()));
        json!({ "name": name, "time": time })
    }

    /// Writes the copy, or takes it away when there is nothing that is not saved.
    pub fn write(&self, session: &Mutex<Session>) -> Result<(), String> {
        let (document, path) = {
            let session = session.lock().unwrap();
            if !session.is_dirty() {
                return self.remove(&self.own);
            }
            (session.document().clone(), session.path().cloned())
        };
        let copy = Copy {
            path,
            project: doc::project::save(&document),
        };
        let text = serde_json::to_string(&copy).map_err(|e| e.to_string())?;
        // Beside it first, so that there is always a whole one.
        let partial = self.own.with_extension("partial");
        File::create(&partial)
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&partial, &self.own))
            .map_err(|e| format!("{}: {e}", self.own.display()))
    }

    /// Opens the last copy that was left. It is taken away once this window has its own.
    pub fn restore(&self, session: &Mutex<Session>) -> Result<Value, String> {
        let path = self.found().into_iter().next().ok_or("there is no copy")?;
        let copy = read(&path)?;
        let document =
            doc::project::load(&copy.project).map_err(|e| format!("{}: {e}", path.display()))?;
        let change = session.lock().unwrap().restore(document, copy.path);
        // The project is open now, whatever becomes of the copies; that the next one cannot be written is said then.
        if self.write(session).is_ok() {
            let _ = self.remove(&path);
        }
        Ok(change)
    }

    /// The user does not want the last copy that was left.
    pub fn forget(&self) -> Result<(), String> {
        self.found()
            .first()
            .map_or(Ok(()), |path| self.remove(path))
    }

    /// The program ends as it should.
    pub fn end(&self) {
        let _ = fs::remove_file(&self.own);
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        match fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {e}", path.display()))
            }
            _ => Ok(()),
        }
    }
}

fn read(path: &Path) -> Result<Copy, String> {
    fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|e| e.to_string()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use doc::{Command, Cut, Layer, LayerId};

    fn base(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rezik-backup-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn changed(name: &str) -> Mutex<Session> {
        let mut session = Session::default();
        let layer = Layer {
            id: LayerId(1),
            name: name.to_string(),
            color: [0, 0, 0],
            cut: Cut::default(),
            plot: Default::default(),
            mill: Default::default(),
        };
        let insert = Command::InsertLayer(0, layer);
        session.apply(insert, &[]).unwrap();
        Mutex::new(session)
    }

    fn name(session: &Mutex<Session>) -> String {
        session.lock().unwrap().document().layers[0].name.clone()
    }

    #[test]
    fn work_that_was_not_saved_comes_back_after_a_crash() {
        let base = base("crash");
        let backup = Backup::start(&base).unwrap();
        assert_eq!(backup.last(), Value::Null);
        backup.write(&changed("first")).unwrap();
        backup.write(&changed("second")).unwrap();
        // The program is gone without its end.
        drop(backup);

        let next = Backup::start(&base).unwrap();
        assert!(next.last()["time"].as_u64().unwrap() > 0);
        let session = Mutex::new(Session::default());
        next.restore(&session).unwrap();
        assert_eq!(name(&session), "second");
        assert!(session.lock().unwrap().is_dirty());
        assert_eq!(next.last(), Value::Null);
        // And it is safe again.
        drop(next);
        assert_ne!(Backup::start(&base).unwrap().last(), Value::Null);
        fs::remove_dir_all(base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_is_opened_also_when_no_other_one_can_be_written() {
        let base = base("full");
        let left = Backup::start(&base).unwrap();
        left.write(&changed("left")).unwrap();
        drop(left);
        let next = Backup::start(&base).unwrap();
        // As on a full disk: something stands where the new copy is written.
        fs::create_dir(next.own.with_extension("partial")).unwrap();
        let session = Mutex::new(Session::default());
        assert!(next.restore(&session).unwrap()["reset"].as_bool().unwrap());
        assert_eq!(name(&session), "left");
        assert_ne!(next.last(), Value::Null, "the only copy stays");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn nothing_is_left_after_a_good_end_or_when_all_is_saved() {
        let base = base("end");
        let backup = Backup::start(&base).unwrap();
        backup.write(&changed("a")).unwrap();
        backup.write(&Mutex::new(Session::default())).unwrap();
        assert!(left_in(&backup.dir).is_empty());
        backup.write(&changed("a")).unwrap();
        backup.end();
        drop(backup);
        assert_eq!(Backup::start(&base).unwrap().last(), Value::Null);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_window_that_runs_keeps_its_copy_for_itself() {
        let base = base("two");
        let (one, two) = (Backup::start(&base).unwrap(), Backup::start(&base).unwrap());
        one.write(&changed("one")).unwrap();
        two.write(&changed("two")).unwrap();
        assert_eq!(two.last(), Value::Null);
        // The second one crashes while the first one runs.
        drop(two);
        let next = Backup::start(&base).unwrap();
        let session = Mutex::new(Session::default());
        next.restore(&session).unwrap();
        assert_eq!(name(&session), "two");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_copy_that_cannot_be_used_is_said_and_can_be_forgotten() {
        let base = base("bad");
        fs::create_dir_all(base.join("1")).unwrap();
        fs::write(base.join("1/0.copy"), "{ half").unwrap();
        let backup = Backup::start(&base).unwrap();
        assert_eq!(backup.last()["name"], Value::Null);
        let session = Mutex::new(Session::default());
        assert!(backup.restore(&session).unwrap_err().contains("0.copy"));
        backup.forget().unwrap();
        assert_eq!(backup.last(), Value::Null);

        // A place that cannot be written: here a file stands where the directory should be.
        fs::write(base.join("file"), "").unwrap();
        assert!(Backup::start(&base.join("file")).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
