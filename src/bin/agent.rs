//! `ai-usage-smooth run` without a console window. Started with Windows by `install`.
#![windows_subsystem = "windows"]

use ai_usage_smooth::{agent, paths::Paths};

fn main() {
    let Ok(paths) = Paths::from_env() else {
        std::process::exit(2);
    };
    if let Err(e) = agent::run(&paths, |line| agent::log(&paths, line)) {
        agent::log(&paths, &e);
        std::process::exit(1);
    }
}
