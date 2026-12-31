//! Copies the programs, starts the agent with Windows and connects Smooth. All of it belongs to the
//! current user, needs no administrator, and `uninstall` takes it back.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::{Config, Source};
use crate::paths::Paths;
use crate::smooth::{self, Changes};
use crate::{agent, output};

const CLI: &str = "ai-usage-smooth.exe";
const AGENT: &str = "ai-usage-smooth-agent.exe";
#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const NAME: &str = "ai-usage-smooth";

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub url: Option<String>,
    pub token_file: Option<PathBuf>,
    pub replace_native: bool,
    pub no_autostart: bool,
}

pub fn install(paths: &Paths, opts: &Options) -> crate::Result<()> {
    // Look before touching anything.
    smooth::state(&paths.smooth_config(), "")?;
    let mut cfg = Config::load(&paths.config())?;
    if opts.url.is_some() || opts.token_file.is_some() {
        cfg.source = Source::Web;
        if let Some(url) = &opts.url {
            cfg.web.url = url.clone();
        }
        if let Some(file) = &opts.token_file {
            let full = std::path::absolute(file).map_err(|e| e.to_string())?;
            cfg.web.token_file = Some(full);
        }
        cfg.web.token()?;
    }
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let from = here.parent().unwrap_or(Path::new("."));
    if !from.join(AGENT).is_file() {
        return Err(format!("{AGENT} has to be next to {CLI}"));
    }

    agent::stop(paths)?;
    std::fs::create_dir_all(&paths.programs).map_err(|e| e.to_string())?;
    if from != paths.programs {
        for (file, to) in [(here.clone(), CLI), (from.join(AGENT), AGENT)] {
            let to = paths.programs.join(to);
            std::fs::copy(&file, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
    }
    cfg.save(&paths.config())?;

    let output = paths.output().to_string_lossy().into_owned();
    let changes = smooth::connect(
        &paths.smooth_config(),
        &output,
        opts.replace_native,
        &changes(paths),
    )?;
    let text = serde_json::to_string_pretty(&changes).map_err(|e| e.to_string())?;
    output::write_atomic(&paths.changes(), text.as_bytes())?;

    let program = paths.programs.join(AGENT);
    if !opts.no_autostart {
        autostart(Some(&program))?;
    }
    start(&program)
}

fn changes(paths: &Paths) -> Changes {
    std::fs::read_to_string(paths.changes())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn uninstall(paths: &Paths) -> crate::Result<()> {
    agent::stop(paths)?;
    autostart(None)?;
    smooth::disconnect(&paths.smooth_config(), &changes(paths))?;
    // By name: a folder chosen by a variable may hold more than our files.
    for f in [
        paths.changes(),
        paths.output(),
        paths.config(),
        paths.lock(),
        paths.log(),
        paths.programs.join(AGENT),
    ] {
        let _ = std::fs::remove_file(f);
    }
    let _ = std::fs::remove_dir(&paths.data);
    let own = paths.programs.join(CLI);
    if std::env::current_exe().is_ok_and(|e| e == own) {
        return remove_later(&own, &paths.programs);
    }
    let _ = std::fs::remove_file(own);
    let _ = std::fs::remove_dir(&paths.programs);
    Ok(())
}

fn quiet(c: &mut Command) -> &mut Command {
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

#[cfg(windows)]
fn start(program: &Path) -> crate::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED: u32 = 0x8 | 0x200;
    const BREAKAWAY: u32 = 0x0100_0000;
    // A terminal may put what it starts into a job that ends with it. Not every job lets go.
    let spawn = |flags| {
        quiet(&mut Command::new(program))
            .creation_flags(flags)
            .spawn()
    };
    spawn(DETACHED | BREAKAWAY)
        .or_else(|_| spawn(DETACHED))
        .map(drop)
        .map_err(|e| format!("{}: {e}", program.display()))
}
/// A running program cannot delete itself, so a command does it a moment later.
#[cfg(windows)]
fn remove_later(file: &Path, dir: &Path) -> crate::Result<()> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let line = format!(
        "/C ping -n 3 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"",
        file.display(),
        dir.display()
    );
    quiet(&mut Command::new("cmd.exe"))
        .raw_arg(line)
        .current_dir(std::env::temp_dir())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}
#[cfg(windows)]
fn autostart(program: Option<&Path>) -> crate::Result<()> {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let (run, _) = user.create_subkey(RUN).map_err(|e| e.to_string())?;
    match program {
        Some(p) => run.set_value(NAME, &format!("\"{}\"", p.display())),
        None => run.delete_value(NAME).or_else(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(e),
        }),
    }
    .map_err(|e| format!("start with Windows: {e}"))
}

#[cfg(not(windows))]
fn start(_: &Path) -> crate::Result<()> {
    Err("Smooth is a shell for Windows".into())
}
#[cfg(not(windows))]
fn remove_later(_: &Path, _: &Path) -> crate::Result<()> {
    Ok(())
}
#[cfg(not(windows))]
fn autostart(_: Option<&Path>) -> crate::Result<()> {
    Ok(())
}
