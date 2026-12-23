use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use log::debug;
use serde_json::{Value, json};

use crate::launcher::{LauncherBackend, LauncherRegistration};

pub struct FaugusBackend {
    config_dir: PathBuf,
    data_dir: PathBuf,
}

impl FaugusBackend {
    pub fn detect() -> Option<Self> {
        if let (Some(config), Some(data)) = (
            env::var_os("FGEXT_FAUGUS_CONFIG_DIR"),
            env::var_os("FGEXT_FAUGUS_DATA_DIR"),
        ) {
            return Some(Self::new(config.into(), data.into()));
        }
        let home = env::var_os("HOME")?;
        [
            (".config/faugus-launcher", ".local/share/faugus-launcher"),
            (
                ".var/app/io.github.Faugus.faugus-launcher/config/faugus-launcher",
                ".var/app/io.github.Faugus.faugus-launcher/data/faugus-launcher",
            ),
        ]
        .into_iter()
        .map(|(config, data)| {
            (
                PathBuf::from(&home).join(config),
                PathBuf::from(&home).join(data),
            )
        })
        .find(|(config, data)| config.is_dir() || data.is_dir())
        .map(|(config, data)| Self::new(config, data))
    }

    pub fn new(config_dir: PathBuf, data_dir: PathBuf) -> Self {
        Self {
            config_dir,
            data_dir,
        }
    }
}

impl LauncherBackend for FaugusBackend {
    fn name(&self) -> &'static str {
        "faugus"
    }

    fn register(
        &self,
        title: &str,
        executable: &Path,
        wine_prefix: &Path,
    ) -> Result<LauncherRegistration> {
        let path = self.data_dir.join("games.json");
        let mut games = read_games(&path)?;
        let gameid = unique_game_id(title, &games);
        games.retain(|game| game.get("title").and_then(Value::as_str) != Some(title));
        games.push(json!({
            "gameid": gameid,
            "title": title,
            "path": executable.to_string_lossy(),
            "prefix": wine_prefix.to_string_lossy(),
            "launch_arguments": "",
            "game_arguments": "",
            "mangohud": "",
            "gamemode": "",
            "sdl_enabled": "",
            "protonfix": "",
            "runner": "Default",
            "addapp_enabled": "",
            "addapp": "",
            "addapp_bat": "",
            "addapp_delay": "",
            "addapp_first": false,
            "cover": "",
            "lossless_enabled": false,
            "lossless_multiplier": 1,
            "lossless_flow": 100,
            "lossless_performance": false,
            "lossless_hdr": false,
            "lossless_present": false,
            "playtime": 0,
            "hidden": false,
            "category": false,
            "icon": "",
            "steamgriddb_id": "",
            "pre_launch": "",
            "post_launch": "",
            "steam_user": "",
            "disable_umu": ""
        }));
        write_json_atomic(&path, &Value::Array(games))?;
        debug!(
            "registered {title} with Faugus using {}",
            self.config_dir.display()
        );
        Ok(LauncherRegistration {
            backend: self.name(),
            id: gameid,
        })
    }
}

fn read_games(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let data = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let value: Value =
        serde_json::from_str(&data).with_context(|| format!("parse {}", path.display()))?;
    value
        .as_array()
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("Faugus games file is not an array: {}", path.display()))
}

fn unique_game_id(title: &str, games: &[Value]) -> String {
    let base = slugify(title);
    let used: std::collections::HashSet<_> = games
        .iter()
        .filter_map(|game| game.get("gameid").and_then(Value::as_str))
        .collect();
    if !used.contains(base.as_str()) {
        return base;
    }
    for number in 2..10000 {
        let candidate = format!("{base}-{number}");
        if !used.contains(candidate.as_str()) {
            return candidate;
        }
    }
    format!("{base}-{}", std::process::id())
}

fn slugify(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "game".into() } else { out }
}

fn write_json_atomic(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let temp = path.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec_pretty(value)?)
        .with_context(|| format!("write {}", temp.display()))?;
    fs::rename(&temp, path).with_context(|| format!("replace {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::FaugusBackend;
    use crate::launcher::LauncherBackend;
    use std::{fs, path::PathBuf};

    #[test]
    fn writes_faugus_games_json() {
        let root = std::env::temp_dir().join(format!("fgext-faugus-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let backend = FaugusBackend::new(root.join("config"), root.join("data"));
        let registration = backend
            .register(
                "Test Game",
                &PathBuf::from("/games/Test/game.exe"),
                &root.join("pfx"),
            )
            .expect("register Faugus game");
        assert_eq!(registration.backend, "faugus");
        assert!(root.join("data/games.json").is_file());
        let _ = fs::remove_dir_all(root);
    }
}
