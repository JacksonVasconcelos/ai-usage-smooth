//! The one thing changed in Smooth: its settings file, which it reads again as soon as it is saved.
//! Everything else in there stays as it was, comments included.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use toml_edit::{Array, DocumentMut, Item, Table, value};

use crate::output::write_atomic;

/// The readings Smooth takes itself, which would show the same accounts twice.
const NATIVE: [&str; 3] = ["t3", "claude", "codex"];

/// What was changed, to be able to undo it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    /// The source that was added.
    pub source: Option<String>,
    /// Switches that were turned off. `None` for one that was not in the file.
    #[serde(default)]
    pub native: BTreeMap<String, Option<bool>>,
}

fn parse(path: &Path) -> crate::Result<(String, DocumentMut)> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "{}: {e}. Is Smooth installed, and was it started once?",
            path.display()
        )
    })?;
    let doc = text
        .parse()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((text, doc))
}
fn save(path: &Path, old: &str, doc: &DocumentMut) -> crate::Result<()> {
    let new = doc.to_string();
    if new == old {
        return Ok(());
    }
    write_atomic(
        &path.with_extension("toml.ai-usage-smooth.bak"),
        old.as_bytes(),
    )?;
    write_atomic(path, new.as_bytes())
}
fn ai(doc: &mut DocumentMut) -> crate::Result<&mut Table> {
    doc.entry("ai")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .ok_or_else(|| "[ai] in the settings of Smooth is not a table".to_string())
}
/// Windows does not care about case, nor which way the slashes lean.
fn same(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.replace('/', "\\").to_lowercase();
    plain(a) == plain(b)
}

pub fn connect(
    path: &Path,
    source: &str,
    replace_native: bool,
    was: &Changes,
) -> crate::Result<Changes> {
    let (text, mut doc) = parse(path)?;
    let ai = ai(&mut doc)?;
    let mut changes = was.clone();
    let list = ai
        .entry("sources")
        .or_insert_with(|| value(Array::new()))
        .as_array_mut()
        .ok_or_else(|| "ai.sources in the settings of Smooth is not a list".to_string())?;
    if !list
        .iter()
        .filter_map(|v| v.as_str())
        .any(|s| same(s, source))
    {
        list.push(source);
        changes.source = Some(source.into());
    }
    if replace_native {
        for k in NATIVE {
            let on = ai.get(k).and_then(Item::as_bool);
            // Smooth has them on unless told otherwise.
            if on != Some(false) {
                changes.native.insert(k.into(), on);
                set(ai, k, false);
            }
        }
    }
    save(path, &text, &doc)?;
    Ok(changes)
}
/// Changes the value and leaves what is written around it.
fn set(table: &mut Table, key: &str, to: bool) {
    match table.get_mut(key).and_then(Item::as_value_mut) {
        Some(v) => {
            let around = v.decor().clone();
            *v = to.into();
            *v.decor_mut() = around;
        }
        None => table[key] = value(to),
    }
}

/// Takes back what `connect` did, and only that: a switch somebody has touched since stays.
pub fn disconnect(path: &Path, changes: &Changes) -> crate::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let (text, mut doc) = parse(path)?;
    let ai = ai(&mut doc)?;
    if let (Some(source), Some(list)) = (
        &changes.source,
        ai.get_mut("sources").and_then(Item::as_array_mut),
    ) {
        list.retain(|v| !v.as_str().is_some_and(|s| same(s, source)));
    }
    for (k, was) in &changes.native {
        if ai.get(k).and_then(Item::as_bool) == Some(false) {
            match was {
                Some(was) => set(ai, k, *was),
                None => drop(ai.remove(k)),
            }
        }
    }
    save(path, &text, &doc)
}

#[derive(Debug, Default, PartialEq)]
pub struct State {
    pub connected: bool,
    /// Native readings that are on.
    pub native: Vec<&'static str>,
}
pub fn state(path: &Path, source: &str) -> crate::Result<State> {
    let (_, doc) = parse(path)?;
    let ai = doc.get("ai");
    let connected = ai
        .and_then(|a| a.get("sources")?.as_array())
        .is_some_and(|l| l.iter().filter_map(|v| v.as_str()).any(|s| same(s, source)));
    let on = |k: &&str| ai.and_then(|a| a.get(k)?.as_bool()) != Some(false);
    Ok(State {
        connected,
        native: NATIVE.into_iter().filter(on).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r"C:\Users\me\limits.json";

    struct Temp(std::path::PathBuf);
    impl Temp {
        fn new(name: &str, text: &str) -> Self {
            let d = std::env::temp_dir().join(format!("aius-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("config.toml"), text).unwrap();
            Self(d)
        }
        fn path(&self) -> std::path::PathBuf {
            self.0.join("config.toml")
        }
        fn text(&self) -> String {
            std::fs::read_to_string(self.path()).unwrap()
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const FULL: &str = "# mine\n[bar]\nsize = 1\n\n[ai]\nt3 = true # yes\nclaude = true\ncodex = false\nsources = []\nnumber = \"fullest\"\n\n[ai.accounts]\n\n[tools]\n";

    #[test]
    fn there_and_back_leaves_no_trace() {
        for (name, text) in [
            ("full", FULL),
            (
                "other",
                "[ai]\nsources = [\"D:\\\\x.json\"]\nclaude = true\n",
            ),
        ] {
            let t = Temp::new(name, text);
            let c = connect(&t.path(), FILE, true, &Changes::default()).unwrap();
            let s = state(&t.path(), FILE).unwrap();
            assert_eq!(
                s,
                State {
                    connected: true,
                    native: vec![]
                }
            );
            assert!(!c.native.contains_key("codex") || name != "full");
            disconnect(&t.path(), &c).unwrap();
            assert_eq!(t.text(), text);
        }
    }

    #[test]
    fn twice_is_like_once() {
        let t = Temp::new("twice", FULL);
        let one = connect(&t.path(), FILE, true, &Changes::default()).unwrap();
        let text = t.text();
        let slashes = FILE.replace('\\', "/").to_uppercase();
        let two = connect(&t.path(), &slashes, true, &one).unwrap();
        assert_eq!((one, text), (two, t.text()));
    }

    #[test]
    fn native_stays_on_unless_asked() {
        let t = Temp::new("native", FULL);
        connect(&t.path(), FILE, false, &Changes::default()).unwrap();
        assert_eq!(state(&t.path(), FILE).unwrap().native, ["t3", "claude"]);
    }

    #[test]
    fn a_switch_touched_since_stays() {
        let t = Temp::new("touched", FULL);
        let c = connect(&t.path(), FILE, true, &Changes::default()).unwrap();
        let text = t.text().replace("codex = false", "codex = true");
        std::fs::write(t.path(), text).unwrap();
        disconnect(&t.path(), &c).unwrap();
        assert!(t.text().contains("codex = true") && t.text().contains("claude = true"));
    }

    #[test]
    fn a_broken_or_missing_file_is_left_alone() {
        let t = Temp::new("broken", "[ai\n");
        assert!(connect(&t.path(), FILE, true, &Changes::default()).is_err());
        assert_eq!(t.text(), "[ai\n");
        let none = t.0.join("none.toml");
        assert!(connect(&none, FILE, true, &Changes::default()).is_err());
        assert!(!none.exists());
    }
}
