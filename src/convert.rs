//! From the report of `ai-usagebar usage --json` to the accounts Smooth reads.
//!
//! What Smooth understands is told in its README under "Limits from anywhere".

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Config;

/// A reading older than this is dropped instead of kept through errors.
const KEEP_SECS: i64 = 7 * 24 * 3600;
const DAY: i64 = 24 * 3600;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub accounts: Vec<Account>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// Ours, to find the account again. Smooth ignores it and goes by the name.
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub maker: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Unix seconds.
    pub seen: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Window {
    /// Empty for a limit on everything: Smooth names it by its length and puts it on the bar.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Per cent, or an amount if there is an `of`.
    pub used: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u64>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
}
fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v.get(key).and_then(Value::as_array).into_iter().flatten()
}
fn moment(v: &Value, key: &str) -> Option<i64> {
    let t = DateTime::parse_from_rfc3339(text(v, key)).ok()?.timestamp();
    // The report has the epoch where nothing is known.
    (t > 0).then_some(t)
}

/// The accounts of a report. `before` is what was written last: an account that failed this time
/// keeps its numbers from there, with their old time, so that Smooth says how old they are.
pub fn convert(report: &Value, before: &Limits, cfg: &Config, now: DateTime<Utc>) -> Limits {
    let mut accounts = vec![];
    for e in list(report, "entries") {
        let id = text(e, "id");
        let provider = id.split('@').next().unwrap_or(id);
        if id.is_empty() || cfg.exclude.iter().any(|x| x == id || x == provider) {
            continue;
        }
        let new = account(e, cfg, now).filter(|_| text(e, "status") != "error");
        let old = || {
            let old = before.accounts.iter().find(|a| a.id == id)?;
            (now.timestamp() - old.seen < KEEP_SECS).then(|| old.clone())
        };
        accounts.extend(new.or_else(old));
    }
    tell_apart(&mut accounts);
    Limits { accounts }
}

fn account(e: &Value, cfg: &Config, now: DateTime<Utc>) -> Option<Account> {
    let id = text(e, "id");
    let brand = match text(e, "brand") {
        "" => id.split('@').next().unwrap_or(id),
        b => b,
    };
    let name = match text(e, "display_name") {
        "" => id,
        n => n,
    };
    let mut windows: Vec<(Window, bool)> = vec![];
    let mut balance = None;
    for m in list(e, "metrics") {
        let label = text(m, "label");
        if text(m, "headline") == "value" && is_balance(label) {
            balance = balance.or_else(|| dollars(text(m, "value")));
            // Its percentage is of a limit somebody made up for the gauge.
            continue;
        }
        if !cfg.breakdown && !text(m, "group").is_empty() {
            continue;
        }
        windows.extend(window(m));
    }
    for s in list(e, "sections").filter(|s| text(s, "type") == "text") {
        if is_balance(text(s, "label")) {
            balance = balance.or_else(|| dollars(text(s, "value")));
        }
    }
    let windows = labels(windows);
    if windows.is_empty() && balance.is_none() {
        return None;
    }
    Some(Account {
        id: id.into(),
        name: name.into(),
        maker: maker(brand, name),
        windows,
        balance,
        currency: balance.map(|_| "USD".into()),
        seen: moment(e, "fetched_at").unwrap_or(now.timestamp()),
    })
}

/// One limit, and whether its label only says how long it is.
fn window(m: &Value) -> Option<(Window, bool)> {
    let percent = ["percent_precise", "percent"]
        .iter()
        .find_map(|k| m.get(k).and_then(Value::as_f64))
        .filter(|n| n.is_finite())?;
    let secs = m
        .get("window_secs")
        .and_then(Value::as_u64)
        .filter(|s| *s >= 60);
    let label = text(m, "label");
    let mut w = Window {
        label: label.into(),
        used: percent.clamp(0.0, 100.0),
        resets_at: moment(m, "reset_at"),
        minutes: secs.map(|s| s / 60),
        ..Default::default()
    };
    if text(m, "headline") == "value"
        && let Some((used, of)) = text(m, "value").split_once('/')
        && let (Some(used), Some(of)) = (dollars(used), dollars(of))
        && of > 0.0
    {
        (w.used, w.of, w.currency) = (used, Some(of), Some("USD".into()));
    }
    let plain = secs.is_some() && text(m, "group").is_empty() && only_length(label);
    Some((w, plain))
}

/// "Session (5h)", "Weekly usage", "7d": nothing but the length, which `minutes` says as well.
fn only_length(label: &str) -> bool {
    const WORDS: [&str; 16] = [
        "session", "weekly", "week", "daily", "day", "monthly", "month", "usage", "limit",
        "window", "5h", "7d", "24h", "30d", "5-hour", "7-day",
    ];
    let label = label.to_lowercase();
    let mut words = label
        .split(|c: char| c.is_whitespace() || "()·,".contains(c))
        .filter(|w| !w.is_empty())
        .peekable();
    words.peek().is_some() && words.all(|w| WORDS.contains(&w))
}

/// Takes the label off a limit on everything, and tells those apart that would read the same.
fn labels(all: Vec<(Window, bool)>) -> Vec<Window> {
    let mut plain_lengths = vec![];
    let mut out: Vec<Window> = vec![];
    for (mut w, plain) in all {
        // Two of the same length without a label would be one and the same to Smooth.
        if plain && !plain_lengths.contains(&w.minutes) {
            plain_lengths.push(w.minutes);
            w.label.clear();
        } else if w.label.is_empty() {
            w.label = "Limit".into();
        }
        out.push(w);
    }
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for w in &out {
        *count.entry(w.label.clone()).or_default() += 1;
    }
    for w in out.iter_mut().filter(|w| !w.label.is_empty()) {
        if count[&w.label] > 1
            && let Some(m) = w.minutes
        {
            w.label = format!("{} ({})", w.label, length(m as i64 * 60));
        }
    }
    out
}
fn length(secs: i64) -> String {
    match secs {
        s if s % DAY == 0 => format!("{}d", s / DAY),
        s if s % 3600 == 0 => format!("{}h", s / 3600),
        s => format!("{}m", s / 60),
    }
}

fn is_balance(label: &str) -> bool {
    ["balance", "prepaid balance", "prepaid api"].contains(&label.to_lowercase().as_str())
}
/// `$1,234.50`, and nothing that says more than one amount.
fn dollars(s: &str) -> Option<f64> {
    let s = s.trim();
    let (minus, s) = match s.strip_prefix('-') {
        Some(s) => (-1.0, s),
        None => (1.0, s),
    };
    let digits = s.strip_prefix('$')?;
    let shape = |c: char| c.is_ascii_digit() || c == '.' || c == ',';
    if !digits.starts_with(|c: char| c.is_ascii_digit()) || !digits.chars().all(shape) {
        return None;
    }
    digits
        .replace(',', "")
        .parse::<f64>()
        .ok()
        .map(|n| n * minus)
}

/// Whose service it is. Smooth finds the symbol by this name and keeps accounts of one service together.
fn maker(brand: &str, name: &str) -> String {
    let known = match brand {
        "anthropic" | "anthropic_api" => "Claude",
        "openai" => "Codex",
        "copilot" => "GitHub Copilot",
        "cursor" => "Cursor",
        "opencode-go" => "OpenCode",
        "mistral" => "Mistral",
        "deepseek" => "DeepSeek",
        "openrouter" => "OpenRouter",
        "supergrok" => "SuperGrok",
        "antigravity" => "Antigravity",
        // "OpenRouter · work" is an account of OpenRouter.
        _ => name.split(" · ").next().unwrap_or(name),
    };
    known.into()
}

/// Smooth knows an account by its name, so no two may share one.
fn tell_apart(all: &mut [Account]) {
    let mut taken: Vec<String> = vec![];
    for a in all {
        if taken.contains(&a.name) {
            let base = match a.id.split_once('@') {
                Some((_, label)) => format!("{} · {label}", a.name),
                None => a.name.clone(),
            };
            let numbered = (2..).map(|n| format!("{base} {n}"));
            let free = std::iter::once(base.clone())
                .chain(numbered)
                .find(|n| !taken.contains(n));
            a.name = free.unwrap_or(base);
        }
        taken.push(a.name.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const REPORT: &str = include_str!("../tests/fixtures/report.json");

    fn now() -> DateTime<Utc> {
        "2026-12-31T16:05:00Z".parse().unwrap()
    }
    fn run(report: &Value) -> Vec<Account> {
        convert(report, &Limits::default(), &Config::default(), now()).accounts
    }
    fn fixture() -> Vec<Account> {
        run(&serde_json::from_str(REPORT).unwrap())
    }
    fn find<'a>(all: &'a [Account], id: &str) -> &'a Account {
        all.iter().find(|a| a.id == id).unwrap()
    }
    fn entry(id: &str, metrics: Value) -> Value {
        json!({"id": id, "display_name": id, "status": "ready",
               "fetched_at": "2026-12-31T16:00:00Z", "metrics": metrics})
    }

    #[test]
    fn session_and_week_lose_their_labels() {
        let all = fixture();
        let c = find(&all, "anthropic");
        assert_eq!((c.name.as_str(), c.maker.as_str()), ("Claude", "Claude"));
        let w: Vec<_> = c
            .windows
            .iter()
            .map(|w| (&*w.label, w.used, w.minutes))
            .collect();
        assert_eq!(w, [("", 9.0, Some(300)), ("", 12.5, Some(10080))]);
        assert_eq!(c.windows[0].resets_at, Some(1_798_745_400));
        assert_eq!(c.seen, 1_798_732_894);
    }

    #[test]
    fn parts_and_models_keep_theirs() {
        let all = fixture();
        let labels = |id| -> Vec<_> {
            find(&all, id)
                .windows
                .iter()
                .map(|w| w.label.as_str())
                .collect()
        };
        assert_eq!(labels("supergrok"), ["", "Cursor", "Grok Chat"]);
        assert_eq!(
            labels("antigravity"),
            [
                "Gemini (5h)",
                "Claude & GPT OSS (5h)",
                "Gemini (7d)",
                "Claude & GPT OSS (7d)"
            ]
        );
        let cfg = Config {
            breakdown: false,
            ..Default::default()
        };
        let report = serde_json::from_str(REPORT).unwrap();
        let all = convert(&report, &Limits::default(), &cfg, now()).accounts;
        assert_eq!(find(&all, "supergrok").windows.len(), 1);
    }

    #[test]
    fn money() {
        let all = fixture();
        assert_eq!(find(&all, "supergrok").balance, Some(20.0));
        let d = find(&all, "deepseek");
        assert_eq!(
            (d.balance, d.currency.as_deref()),
            (Some(1234.5), Some("USD"))
        );
        assert!(d.windows.is_empty());
        let c = &find(&all, "cursor").windows[1];
        assert_eq!((c.used, c.of, &*c.label), (1.25, Some(5.0), "On-Demand"));
        for no in ["$1 / $2", "12", "$", "$1.2.3", "¥5", "$5 left", ""] {
            assert_eq!(dollars(no), None, "{no}");
        }
        assert_eq!(dollars("-$3.10"), Some(-3.1));
    }

    #[test]
    fn a_failure_keeps_the_last_reading() {
        let good = entry("copilot", json!([{"label": "Premium", "percent": 40}]));
        let mut bad = entry("copilot", json!([]));
        bad["status"] = json!("error");
        bad["fetched_at"] = Value::Null;
        let first = convert(
            &json!({"entries": [good]}),
            &Limits::default(),
            &Config::default(),
            now(),
        );
        let report = json!({"entries": [bad]});
        let later = now() + chrono::Duration::hours(2);
        let kept = convert(&report, &first, &Config::default(), later);
        assert_eq!(kept, first);
        let much_later = now() + chrono::Duration::days(8);
        assert!(
            convert(&report, &first, &Config::default(), much_later)
                .accounts
                .is_empty()
        );
        // One that is no longer configured is gone at once.
        assert!(
            convert(&json!({"entries": []}), &first, &Config::default(), later)
                .accounts
                .is_empty()
        );
    }

    #[test]
    fn names_are_unique() {
        let m = json!([{"label": "Weekly", "percent": 1, "window_secs": 604800}]);
        let mut all = vec![
            entry("anthropic", m.clone()),
            entry("anthropic@work", m.clone()),
            entry("x", m),
        ];
        for e in &mut all {
            e["display_name"] = json!("Claude");
        }
        let all = run(&json!({"entries": all}));
        let names: Vec<_> = all.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Claude", "Claude · work", "Claude 2"]);
    }

    #[test]
    fn exclude_takes_a_provider_or_one_account() {
        let m = json!([{"label": "Weekly", "percent": 1}]);
        let report =
            json!({"entries": [entry("anthropic", m.clone()), entry("anthropic@work", m)]});
        let left = |x: &str| {
            let cfg = Config {
                exclude: vec![x.into()],
                ..Default::default()
            };
            convert(&report, &Limits::default(), &cfg, now())
                .accounts
                .len()
        };
        assert_eq!(
            (left("anthropic"), left("anthropic@work"), left("openai")),
            (0, 1, 2)
        );
    }

    #[test]
    fn odd_input_does_no_harm() {
        assert!(run(&Value::Null).is_empty());
        assert!(run(&json!({"entries": [{}, 5, {"id": "x", "metrics": "no"}]})).is_empty());
        let all = run(&json!({"entries": [entry("x", json!([
            {"label": "Weekly", "percent": 140, "window_secs": 604800, "reset_at": "1970-01-01T00:00:00Z"},
            {"label": "Weekly usage", "percent": 3, "window_secs": 604800},
            {"label": "", "percent": 3},
            {"label": "No number"}
        ]))]}));
        let w = &all[0].windows;
        assert_eq!(
            (w[0].used, w[0].resets_at, w[0].label.as_str()),
            (100.0, None, "")
        );
        assert_eq!(
            (w[1].label.as_str(), w[2].label.as_str(), w.len()),
            ("Weekly usage", "Limit", 3)
        );
    }

    #[test]
    fn only_lengths() {
        for yes in [
            "Session (5h)",
            "Weekly (7d)",
            "Weekly usage",
            "7d",
            "Monthly",
        ] {
            assert!(only_length(yes), "{yes}");
        }
        for no in ["", "Weekly Opus", "Gemini", "On-Demand", "Credits"] {
            assert!(!only_length(no), "{no}");
        }
    }
}
