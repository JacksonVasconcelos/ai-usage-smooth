//! Our own settings, `%LOCALAPPDATA%\ai-usage-smooth\config.toml`. All of them are optional.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const TOKEN_VAR: &str = "AI_USAGE_SMOOTH_TOKEN";
const MIN_INTERVAL: u64 = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Ask the providers from here, with the logins of this PC.
    #[default]
    Local,
    /// Take the report of an ai-usage-web server.
    Web,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub source: Source,
    pub interval_secs: u64,
    /// Entry ids that stay off the bar, such as `copilot` or `anthropic@work`.
    pub exclude: Vec<String>,
    /// The parts of a limit, such as the products within SuperGrok's week.
    pub breakdown: bool,
    pub web: Web,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub url: String,
    /// A file with only the token, or a `.env` with `AIUW_TOKEN=…`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_file: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            source: Source::Local,
            interval_secs: 300,
            exclude: vec![],
            breakdown: true,
            web: Web::default(),
        }
    }
}
impl Default for Web {
    fn default() -> Self {
        Self {
            url: "http://127.0.0.1:8790".into(),
            token_file: None,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> crate::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }
    pub fn save(&self, path: &Path) -> crate::Result<()> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::output::write_atomic(path, text.as_bytes())
    }
    pub fn interval(&self) -> Duration {
        Duration::from_secs(self.interval_secs.max(MIN_INTERVAL))
    }
}

impl Web {
    /// The variable wins over the file. Errors name the place, never the token.
    pub fn token(&self) -> crate::Result<String> {
        if let Some(t) = std::env::var(TOKEN_VAR)
            .ok()
            .filter(|t| !t.trim().is_empty())
        {
            return Ok(t.trim().into());
        }
        let file = self
            .token_file
            .as_ref()
            .ok_or_else(|| format!("no token: set web.token_file or {TOKEN_VAR}"))?;
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        token_in(&text).ok_or_else(|| format!("{}: no token in it", file.display()))
    }
}

fn token_in(text: &str) -> Option<String> {
    let lines = || {
        text.trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
    };
    let named = lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == "AIUW_TOKEN").then(|| v.trim().trim_matches(['"', '\'']).to_string())
    });
    // Without a name it has to be the only thing there: another line of a `.env` is no token.
    let alone = || {
        let mut l = lines();
        l.next()
            .filter(|t| !t.contains('=') && l.next().is_none())
            .map(String::from)
    };
    named.or_else(alone).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_optional_and_slips_are_told() {
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c, Config::default());
        let c: Config = toml::from_str("source = \"web\"\ninterval_secs = 5").unwrap();
        assert_eq!(c.source, Source::Web);
        assert_eq!(c.interval(), Duration::from_secs(60));
        assert!(toml::from_str::<Config>("intervall = 5").is_err());
        let text = toml::to_string_pretty(&c).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), c);
    }

    #[test]
    fn finds_the_token() {
        assert_eq!(token_in("abc\r\n").as_deref(), Some("abc"));
        let env = "# x\nAIUW_PORT=1\nAIUW_TOKEN=\"abc\"\n";
        assert_eq!(token_in(env).as_deref(), Some("abc"));
        assert_eq!(token_in("OTHER_KEY=abc"), None);
        assert_eq!(token_in("one\ntwo"), None);
        assert_eq!(token_in("AIUW_TOKEN=\n"), None);
    }
}
