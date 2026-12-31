//! Where everything lies. Each folder can be moved by a variable, which the tests use.

use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Paths {
    /// Settings, output, log.
    pub data: PathBuf,
    /// The installed programs.
    pub programs: PathBuf,
    /// The data folder of Smooth.
    pub smooth: PathBuf,
}

impl Paths {
    pub fn from_env() -> crate::Result<Self> {
        let var = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let local = var("LOCALAPPDATA");
        let place = |own: Option<PathBuf>, rest: &str| {
            own.or_else(|| Some(local.as_ref()?.join(rest)))
                .ok_or_else(|| "LOCALAPPDATA is not set".to_string())
        };
        Ok(Self {
            data: place(var("AI_USAGE_SMOOTH_HOME"), "ai-usage-smooth")?,
            programs: place(var("AI_USAGE_SMOOTH_PROGRAMS"), r"Programs\ai-usage-smooth")?,
            // The same variable Smooth itself looks at.
            smooth: place(var("SMOOTH_HOME"), "Smooth")?,
        })
    }
    pub fn config(&self) -> PathBuf {
        self.data.join("config.toml")
    }
    pub fn output(&self) -> PathBuf {
        self.data.join("limits.json")
    }
    /// What `install` changed in Smooth, for `uninstall`.
    pub fn changes(&self) -> PathBuf {
        self.data.join("smooth-changes.json")
    }
    pub fn lock(&self) -> PathBuf {
        self.data.join("agent.lock")
    }
    /// While this file is there, the agent leaves.
    pub fn stop(&self) -> PathBuf {
        self.data.join("agent.stop")
    }
    pub fn log(&self) -> PathBuf {
        self.data.join("agent.log")
    }
    pub fn smooth_config(&self) -> PathBuf {
        self.smooth.join("config.toml")
    }
}
