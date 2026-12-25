//! Crash-safe JSON storage: write to a temporary file, flush, swap into place and
//! keep the previous good copy.
use crate::config::{Config, SCHEMA};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::{fs, io::Write, path::{Path, PathBuf}};

/// `MIGRATIONS[n]` upgrades schema n to n+1.
type Step = fn(&mut Value);
pub const MIGRATIONS: [Step; SCHEMA as usize] = [
    // 0 -> 1: files written before versioning had no "schema" field.
    |v| { if let Some(o) = v.as_object_mut() { o.insert("schema".into(), 1.into()); } },
];
pub fn migrate(mut v: Value) -> Result<Value, String> {
    let from = v.get("schema").and_then(Value::as_u64).unwrap_or(0) as usize;
    if from > SCHEMA as usize { return Err(format!("settings were written by a newer version (schema {from})")); }
    for s in &MIGRATIONS[from..] { s(&mut v); }
    if let Some(o) = v.as_object_mut() { o.entry("preset_batch").or_insert(0.into()); }
    Ok(v)
}

pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() { fs::create_dir_all(d)?; }
    let tmp = path.with_extension("tmp");
    { let mut f = fs::File::create(&tmp)?; f.write_all(data)?; f.sync_all()?; }
    // std::fs::rename replaces the destination atomically on Windows and Unix.
    fs::rename(&tmp, path)
}

#[derive(Debug, PartialEq)]
pub enum Origin { Main, Backup, Fresh, Defaults }
pub struct Loaded { pub config: Config, pub origin: Origin, pub note: Option<String> }

fn parse(p: &Path) -> Result<Config, String> {
    let s = fs::read_to_string(p).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let mut c: Config = serde_json::from_value(migrate(v)?).map_err(|e| e.to_string())?;
    c.validate(); c.add_new_presets();
    Ok(c)
}
pub fn backup_path(p: &Path) -> PathBuf { p.with_extension("backup.json") }

/// Never fails: falls back to the backup, then to defaults. Unreadable files are kept for inspection.
pub fn load(path: &Path) -> Loaded {
    if !path.exists() && !backup_path(path).exists() { return Loaded { config: Config::default(), origin: Origin::Fresh, note: None }; }
    let err = match parse(path) { Ok(config) => return Loaded { config, origin: Origin::Main, note: None }, Err(e) => e };
    if path.exists() { let _ = fs::copy(path, path.with_extension("unreadable.json")); }
    match parse(&backup_path(path)) {
        Ok(config) => Loaded { config, origin: Origin::Backup, note: Some(format!("Settings could not be read ({err}); the last good copy was used.")) },
        Err(_) => Loaded { config: Config::default(), origin: Origin::Defaults, note: Some(format!("Settings could not be read ({err}); defaults were used. The old file was kept.")) },
    }
}
pub fn save(path: &Path, c: &Config) -> std::io::Result<()> {
    let data = serde_json::to_vec_pretty(c)?;
    if fs::read(path).map(|old| old == data).unwrap_or(false) { return Ok(()); }
    // Only a file that still parses is allowed to become the backup.
    if parse(path).is_ok() { let _ = write_atomic(&backup_path(path), &fs::read(path)?); }
    write_atomic(path, &data)
}
/// Reads settings from any file, with the same checks as the app's own.
pub fn read(p: &Path) -> Result<Config, String> { if fs::metadata(p).map_err(|e| e.to_string())?.len() > 32 << 20 { return Err("the file is too large".into()); } let s = fs::read_to_string(p).map_err(|e| e.to_string())?; let v: Value = serde_json::from_str(&s).map_err(|_| "it isn't a settings file".to_string())?; if !v["profiles"].is_array() || !v["widgets"].is_object() { return Err("it isn't a settings file".into()); } parse(p) }
/// Named copies of the settings. The newest seven stay.
pub const COPIES: usize = 7;
pub fn keep(dir: &Path, c: &Config, name: &str) -> std::io::Result<()> { let data = serde_json::to_vec_pretty(c)?; write_atomic(&dir.join(format!("{name}.json")), &data)?; for (p, ..) in copies(dir).into_iter().skip(COPIES) { let _ = fs::remove_file(p); } Ok(()) }
/// Newest first: (file, name, when it was written).
pub fn copies(dir: &Path) -> Vec<(PathBuf, String, std::time::SystemTime)> { let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| { let p = e.path(); if p.extension()? != "json" { return None; } Some((p.clone(), p.file_stem()?.to_string_lossy().to_string(), e.metadata().ok()?.modified().ok()?)) }).collect(); v.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1))); v }
pub fn load_json<T: DeserializeOwned + Default>(p: &Path) -> T {
    match fs::read(p) {
        Err(_) => T::default(),
        Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| { let _ = fs::copy(p, p.with_extension("unreadable.json")); T::default() }),
    }
}
pub fn save_json<T: Serialize>(p: &Path, v: &T) -> std::io::Result<()> { write_atomic(p, &serde_json::to_vec_pretty(v)?) }

#[cfg(test)]
mod t {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("ls-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d.join("config.json") }
    #[test] fn fresh_then_saved() { let p = dir("a"); assert_eq!(load(&p).origin, Origin::Fresh); let mut c = Config::default(); c.active = 2; save(&p, &c).unwrap(); let l = load(&p); assert_eq!(l.origin, Origin::Main); assert_eq!(l.config, c); }
    #[test] fn copies_are_kept_and_pruned() { let d = dir("copies").with_file_name("copies"); let mut c = Config::default(); for i in 0..10 { c.active = i % 3; keep(&d, &c, &format!("2026-01-{:02}", i + 1)).unwrap(); } let l = copies(&d); assert_eq!(l.len(), COPIES); assert_eq!(read(&l[0].0).unwrap(), c); let bad = d.join("x.json"); fs::write(&bad, "{\"a\":1}").unwrap(); assert!(read(&bad).is_err()); }
    #[test] fn corrupt_uses_backup() {
        let p = dir("b"); let mut c = Config::default(); c.active = 1; save(&p, &c).unwrap(); c.active = 3; save(&p, &c).unwrap();
        fs::write(&p, b"{ broken").unwrap(); let l = load(&p);
        assert_eq!(l.origin, Origin::Backup); assert_eq!(l.config.active, 1); assert!(p.with_extension("unreadable.json").exists());
    }
    #[test] fn both_corrupt_uses_defaults_and_backup_not_poisoned() {
        let p = dir("c"); fs::write(&p, b"\0\0\0").unwrap(); assert_eq!(load(&p).origin, Origin::Defaults);
        save(&p, &Config::default()).unwrap(); assert!(!backup_path(&p).exists()); assert_eq!(load(&p).origin, Origin::Main);
    }
    #[test] fn migrates_unversioned() { let v = migrate(serde_json::json!({"active":4})).unwrap(); assert_eq!(v["schema"], 1); }
    #[test] fn newer_is_kept_not_overwritten_silently() { let p = dir("d"); fs::write(&p, br#"{"schema":999}"#).unwrap(); let l = load(&p); assert_eq!(l.origin, Origin::Defaults); assert!(p.with_extension("unreadable.json").exists()); }
}
