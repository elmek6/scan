//! The user's settings on disk, and taking over ScanIt's.
//!
//! The names of the keys are `scanplus_settings`'s; this module keeps their values. The file is
//! plain text, one setting a line: the stored name, then its values, separated by tabs. A line
//! that cannot be read is skipped, a file that cannot be read is an empty one, and a file that
//! cannot be written is no reason to stop: settings are a convenience, never a cause of a crash.
//! (Taken over from PDF Touch+'s `store.rs`; no `unsafe` is needed, the registry is read with
//! `reg.exe` rather than the Win32 API.)
//!
//! ScanIt kept its settings in the registry (`QSettings('ScanIt', 'ScanIt')`,
//! `HKCU\Software\ScanIt\ScanIt`). The first time this program runs, without a file of its own,
//! it asks `reg.exe` for that key and takes over the main-window settings it shares a name with.
//! The adjust/print settings live in registry subkeys of their own and are not imported yet
//! (`ASAMALAR.md > Açık kalemler`): they arrive with the stages that use them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use scanplus_settings::{Setting, SettingKey};

/// The folder under `%LOCALAPPDATA%` the file lives in.
const FOLDER: &str = "Scan+";
/// The file's name.
const FILE: &str = "settings.txt";
/// The registry key ScanIt stored its settings under.
pub const QSETTINGS_KEY: &str = r"HKCU\Software\ScanIt\ScanIt";

/// The settings and where they are kept.
#[derive(Debug, Default)]
pub struct Store {
    values: BTreeMap<String, Vec<String>>,
    path: Option<PathBuf>,
}

impl Store {
    /// Settings kept in memory only: what tests and a window without a profile use.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// The settings of the person running the program, taking over ScanIt's when there is no
    /// file yet.
    #[must_use]
    pub fn open() -> Self {
        let Some(path) = default_path() else {
            return Self::in_memory();
        };
        let mut store = Self::load(&path);
        if !path.exists()
            && let Some(dump) = query_qsettings()
        {
            store.import_qsettings(&dump);
            store.save();
        }
        store
    }

    /// Read a settings file; one that is missing or unreadable gives an empty store that
    /// will write to that path.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        Self {
            values: parse(&text),
            path: Some(path.to_path_buf()),
        }
    }

    /// The values of a setting; empty when it was never set.
    #[must_use]
    pub fn list<K: SettingKey>(&self, key: K) -> Vec<String> {
        self.values
            .get(&normal(key.stored_name()))
            .cloned()
            .unwrap_or_default()
    }

    /// The first value of a setting.
    #[must_use]
    pub fn text<K: SettingKey>(&self, key: K) -> Option<String> {
        self.list(key).into_iter().next()
    }

    /// A yes/no setting, `default` when it was never set or is not one.
    #[must_use]
    pub fn flag<K: SettingKey>(&self, key: K, default: bool) -> bool {
        scanplus_settings::get_flag(self.text(key).as_deref(), default)
    }

    /// An integer setting, `default` when it was never set or is not one.
    #[must_use]
    pub fn int<K: SettingKey>(&self, key: K, default: i32) -> i32 {
        scanplus_settings::get_int(self.text(key).as_deref(), default)
    }

    /// A floating-point setting, `default` when it was never set or is not one.
    #[must_use]
    pub fn float<K: SettingKey>(&self, key: K, default: f64) -> f64 {
        scanplus_settings::get_float(self.text(key).as_deref(), default)
    }

    /// Set a setting to a list of values, and write the file.
    pub fn put_list<K: SettingKey>(&mut self, key: K, values: Vec<String>) {
        self.values.insert(normal(key.stored_name()), values);
        self.save();
    }

    /// Set a setting to one text.
    pub fn put_text<K: SettingKey>(&mut self, key: K, value: &str) {
        self.put_list(key, vec![value.to_owned()]);
    }

    /// Set a yes/no setting.
    pub fn put_flag<K: SettingKey>(&mut self, key: K, on: bool) {
        self.put_text(key, if on { "true" } else { "false" });
    }

    /// Write the file: to a neighbour first, then over the old one, so a crash in between
    /// leaves the old settings and not half of the new.
    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let temporary = path.with_extension("tmp");
        if std::fs::write(&temporary, render(&self.values)).is_ok()
            && std::fs::rename(&temporary, path).is_err()
        {
            let _ = std::fs::remove_file(&temporary);
        }
    }

    /// Take over what `reg query` printed for ScanIt's key: only the main-window settings
    /// (`Setting`), and only the ones that are not set here yet. `AdjustSetting`/`PrintSetting`
    /// live in registry subkeys and are left for the stage that uses them.
    pub fn import_qsettings(&mut self, dump: &str) {
        for (name, values) in parse_registry(dump) {
            let Some(key) = Setting::ALL
                .iter()
                .find(|k| k.stored_name().eq_ignore_ascii_case(&name))
            else {
                continue;
            };
            let stored = normal(key.stored_name());
            self.values.entry(stored).or_insert(values);
        }
    }
}

/// A key as it is looked up: ScanIt's own registry keys may differ in letter case.
fn normal(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// `%LOCALAPPDATA%\Scan+\settings.txt`.
#[must_use]
pub fn default_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join(FOLDER).join(FILE))
}

/// The text of a settings file.
fn render(values: &BTreeMap<String, Vec<String>>) -> String {
    let mut text = String::new();
    for (name, list) in values {
        text.push_str(name);
        for value in list {
            text.push('\t');
            text.push_str(&escape(value));
        }
        text.push('\n');
    }
    text
}

/// The settings in the text of a file; what cannot be read is left out.
fn parse(text: &str) -> BTreeMap<String, Vec<String>> {
    let mut values = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        let Some(name) = parts.next().filter(|name| !name.is_empty()) else {
            continue;
        };
        values.insert(normal(name), parts.map(unescape).collect());
    }
    values
}

/// A value that may hold tabs, new lines and backslashes, written on one line.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// What [`escape`] wrote.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// The values of `reg query`'s output: `    name    REG_SZ    value` a line.
fn parse_registry(dump: &str) -> Vec<(String, Vec<String>)> {
    let mut found = Vec::new();
    for line in dump.lines() {
        let Some(line) = line.strip_prefix("    ") else {
            continue;
        };
        let mut parts = line.splitn(3, "    ");
        let (Some(name), Some(kind), Some(data)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let values = match kind.trim() {
            "REG_SZ" => vec![data.trim().to_owned()],
            "REG_MULTI_SZ" => data
                .trim()
                .split("\\0")
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect(),
            _ => continue,
        };
        found.push((name.trim().to_owned(), values));
    }
    found
}

/// Ask Windows for ScanIt's settings; `None` when there are none.
fn query_qsettings() -> Option<String> {
    let output = Command::new("reg")
        .args(["query", QSETTINGS_KEY])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_round_trips_through_escape_and_unescape() {
        let text = "a\tb\nc\\d";
        assert_eq!(unescape(&escape(text)), text);
    }

    #[test]
    fn a_saved_store_is_read_back() {
        let dir = std::env::temp_dir().join(format!("scanplus-store-test-{}", std::process::id()));
        let path = dir.join("settings.txt");
        let mut store = Store::load(&path);
        store.put_text(Setting::Folder, "C:\\Pictures");
        store.put_flag(Setting::FullScan, false);
        let loaded = Store::load(&path);
        assert_eq!(
            loaded.text(Setting::Folder),
            Some("C:\\Pictures".to_owned())
        );
        assert!(!loaded.flag(Setting::FullScan, true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_registry_dump_fills_in_only_unset_values() {
        let dump = "\n    device    REG_SZ    CanonScanner\n    source    REG_SZ    Flatbed\n";
        let mut store = Store::in_memory();
        store.put_text(Setting::Device, "Already set");
        store.import_qsettings(dump);
        assert_eq!(store.text(Setting::Device), Some("Already set".to_owned()));
        assert_eq!(store.text(Setting::Source), Some("Flatbed".to_owned()));
    }
}
