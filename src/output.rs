//! Files that are whole at every moment, because Smooth reads them the instant they change.

use std::path::Path;

use crate::convert::Limits;

pub fn write_atomic(path: &Path, bytes: &[u8]) -> crate::Result<()> {
    let told = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(told)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(name);
    let done = std::fs::write(&tmp, bytes).and_then(|()| replace(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.map_err(told)
}
/// Somebody may be reading the old one just now, and then Windows refuses for a moment.
fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if tries < 10 && e.kind() == std::io::ErrorKind::PermissionDenied => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            done => return done,
        }
    }
}

/// What was written last; nothing if there is none or it is broken.
pub fn read(path: &Path) -> Limits {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}
/// Whether there was something new to write.
pub fn write(path: &Path, limits: &Limits) -> crate::Result<bool> {
    let new = serde_json::to_string_pretty(limits).map_err(|e| e.to_string())? + "\n";
    if std::fs::read_to_string(path).is_ok_and(|old| old == new) {
        return Ok(false);
    }
    write_atomic(path, new.as_bytes())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::Account;

    #[test]
    fn writes_only_what_is_new() {
        let dir = std::env::temp_dir().join(format!("aius-out-{}", std::process::id()));
        let file = dir.join("limits.json");
        let one = Limits {
            accounts: vec![Account {
                name: "é".into(),
                ..Default::default()
            }],
        };
        assert_eq!(read(&file), Limits::default());
        assert!(write(&file, &one).unwrap());
        assert!(!write(&file, &one).unwrap());
        assert_eq!(read(&file), one);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
