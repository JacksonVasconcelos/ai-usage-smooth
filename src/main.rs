use std::process::ExitCode;

use ai_usage_smooth::config::{Config, Source};
use ai_usage_smooth::install::{self, Options};
use ai_usage_smooth::paths::Paths;
use ai_usage_smooth::{Result, agent, output, smooth};

const HELP: &str = "\
AI plan limits on the bar of the Smooth shell.

ai-usage-smooth install [options]   copy to your programs, start with Windows, connect Smooth
    --replace-native                turn off Smooth's own reading of T3 Code, Claude and Codex,
                                    so that no account shows twice
    --url <address>                 take the limits from an ai-usage-web server
    --token-file <file>             its token: a file with the token alone, or a .env
    --no-autostart                  do not start with Windows
ai-usage-smooth uninstall           take all of that back
ai-usage-smooth status              what is connected and how old the numbers are
ai-usage-smooth once                collect once
ai-usage-smooth run                 keep collecting in this window
ai-usage-smooth --version";

fn options(args: &[String]) -> Result<Options> {
    let mut o = Options::default();
    let mut args = args.iter();
    while let Some(a) = args.next() {
        let mut next = || args.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--replace-native" => o.replace_native = true,
            "--no-autostart" => o.no_autostart = true,
            "--url" => o.url = Some(next()?.clone()),
            "--token-file" => o.token_file = Some(next()?.into()),
            _ => return Err(format!("unknown option {a}\n\n{HELP}")),
        }
    }
    Ok(o)
}

fn status(paths: &Paths) -> Result<()> {
    let cfg = Config::load(&paths.config())?;
    let from = match cfg.source {
        Source::Local => "the logins on this PC".to_string(),
        Source::Web => cfg.web.url.clone(),
    };
    println!("source    {from}, every {} s", cfg.interval().as_secs());
    let running = agent::running(paths);
    println!(
        "agent     {}",
        if running { "running" } else { "not running" }
    );
    match smooth::state(&paths.smooth_config(), &paths.output().to_string_lossy()) {
        Ok(s) => {
            println!(
                "smooth    {}",
                if s.connected {
                    "connected"
                } else {
                    "not connected"
                }
            );
            if s.connected && !s.native.is_empty() {
                println!(
                    "          also reads {} itself; accounts may show twice (install --replace-native)",
                    s.native.join(", ")
                );
            }
        }
        Err(e) => println!("smooth    {e}"),
    }
    let now = chrono::Utc::now().timestamp();
    for a in output::read(&paths.output()).accounts {
        let age = (now - a.seen).max(0) / 60;
        println!(
            "account   {}, {} limits, {age} min old",
            a.name,
            a.windows.len()
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let done = Paths::from_env().and_then(|paths| match args.first().map_or("", |a| a) {
        "install" => {
            let o = options(rest)?;
            install::install(&paths, &o)?;
            println!("Installed. The limits appear in the \"AI limits\" island of Smooth.");
            println!("If it is not on your bar: Smooth settings > Islands.");
            Ok(())
        }
        "uninstall" => install::uninstall(&paths).map(|()| println!("Removed.")),
        "status" => status(&paths),
        "once" => agent::once(&paths).map(|(n, changed)| {
            println!(
                "{n} accounts, {}",
                if changed { "updated" } else { "nothing new" }
            );
        }),
        "run" => agent::run(&paths, |line| println!("{line}")),
        "--version" | "-V" => {
            println!("ai-usage-smooth {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "" | "--help" | "-h" | "help" => {
            println!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command {other}\n\n{HELP}")),
    });
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ai-usage-smooth: {e}");
            ExitCode::FAILURE
        }
    }
}
