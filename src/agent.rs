//! The loop: collect, convert, write, wait.

use std::fs::{File, TryLockError};
use std::io::Write;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::paths::Paths;
use crate::{convert, output, source};

/// One round. The accounts there are now, and whether the file changed.
pub fn once(paths: &Paths) -> crate::Result<(usize, bool)> {
    let cfg = Config::load(&paths.config())?;
    let report = source::collect(&cfg)?;
    let before = output::read(&paths.output());
    let limits = convert::convert(&report, &before, &cfg, chrono::Utc::now());
    let changed = output::write(&paths.output(), &limits)?;
    Ok((limits.accounts.len(), changed))
}

/// The lock lasts as long as the file is open, also when the process is killed.
fn lock(paths: &Paths) -> crate::Result<Option<File>> {
    std::fs::create_dir_all(&paths.data).map_err(|e| e.to_string())?;
    let file = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(paths.lock())
        .map_err(|e| format!("{}: {e}", paths.lock().display()))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e.to_string()),
    }
}
pub fn running(paths: &Paths) -> bool {
    paths.lock().exists() && matches!(lock(paths), Ok(None))
}

/// Goes on until somebody asks it to stop. `say` gets a line whenever something is different.
pub fn run(paths: &Paths, say: impl Fn(&str)) -> crate::Result<()> {
    let Some(_lock) = lock(paths)? else {
        return Err("it is running already".into());
    };
    let mut last = String::new();
    loop {
        let news = match once(paths) {
            Ok((n, _)) => format!("{n} accounts"),
            Err(e) => format!("error: {e}"),
        };
        if news != last {
            say(&news);
            last = news;
        }
        let every = Config::load(&paths.config()).unwrap_or_default().interval();
        let since = Instant::now();
        while since.elapsed() < every {
            if paths.stop().exists() {
                say("stopped");
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

/// Asks a running agent to leave and waits for it.
pub fn stop(paths: &Paths) -> crate::Result<()> {
    if !running(paths) {
        return Ok(());
    }
    output::write_atomic(&paths.stop(), b"")?;
    // It may be in the middle of asking the providers.
    let since = Instant::now();
    while running(paths) && since.elapsed() < Duration::from_secs(200) {
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = std::fs::remove_file(paths.stop());
    match running(paths) {
        true => Err("the agent does not stop".into()),
        false => Ok(()),
    }
}

/// For the agent, which has no console.
pub fn log(paths: &Paths, line: &str) {
    let path = paths.log();
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = File::options().create(true).append(true).open(path) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "{now} {line}");
    }
}
