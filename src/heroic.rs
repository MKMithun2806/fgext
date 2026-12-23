use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use log::debug;
use serde_json::{Map, Value, json};

use crate::launcher::{LauncherBackend, LauncherRegistration};

pub struct HeroicBackend {
    config_dir: PathBuf,
}

impl HeroicBackend {
    pub fn detect() -> Option<Self> {
        let config_dir = env::var_os("FGEXT_HEROIC_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                let home = env::var_os("HOME")?;
                [
                    ".var/app/com.heroicgameslauncher.hgl/config/heroic",
                    ".config/heroic",
                ]
                .into_iter()
                .map(|path| PathBuf::from(&home).join(path))
                .find(|path| path.is_dir())
            })?;
        Some(Self { config_dir })
    }

    pub fn new(config_dir: PathBuf) -> Self {
        Self { config_dir }
    }
}

impl LauncherBackend for HeroicBackend {
    fn name(&self) -> &'static str {
        "heroic"
    }

    fn register(
        &self,
        title: &str,
        executable: &Path,
        wine_prefix: &Path,
    ) -> Result<LauncherRegistration> {
        let app_name = unique_app_name(title);
        let library_path = self.config_dir.join("sideload_apps/library.json");
        let mut library = read_json_or_default(&library_path, json!({ "games": [] }))?;
        let games = library
            .get_mut("games")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Heroic library has no `games` array: {}",
                    library_path.display()
                )
            })?;
        games.retain(|game| game.get("title").and_then(Value::as_str) != Some(title));
        games.push(json!({
            "runner": "sideload",
            "app_name": app_name,
            "title": title,
            "install": { "executable": executable.to_string_lossy(), "platform": "Windows", "is_dlc": false },
            "folder_name": executable.parent().unwrap_or(Path::new(".")).to_string_lossy(),
            "art_cover": "",
            "art_square": "",
            "is_installed": true,
            "canRunOffline": true,
            "browserUrl": "",
            "customUserAgent": "",
            "launchFullScreen": false
        }));
        write_json_atomic(&library_path, &library)?;

        let games_config = self.config_dir.join("GamesConfig");
        let config_path = games_config.join(format!("{app_name}.json"));
        let mut config = Map::new();
        config.insert(
            app_name.clone(),
            json!({ "winePrefix": wine_prefix.to_string_lossy() }),
        );
        config.insert("version".into(), json!("v0"));
        config.insert("explicit".into(), json!(true));
        write_json_atomic(&config_path, &Value::Object(config))?;
        debug!(
            "registered {title} with Heroic at {}",
            self.config_dir.display()
        );
        Ok(LauncherRegistration {
            backend: self.name(),
            id: app_name,
        })
    }
}

fn unique_app_name(title: &str) -> String {
    let mut value = String::with_capacity(22);
    for byte in title
        .bytes()
        .filter(|byte| byte.is_ascii_alphanumeric())
        .take(10)
    {
        value.push(byte.to_ascii_lowercase() as char);
    }
    value.push_str(&format!(
        "{:x}{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    value.chars().take(22).collect()
}

fn read_json_or_default(path: &Path, default: Value) -> Result<Value> {
    if !path.exists() {
        return Ok(default);
    }
    let data = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(serde_json::from_str(&data).with_context(|| format!("parse {}", path.display()))?)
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
    use super::HeroicBackend;
    use crate::launcher::LauncherBackend;
    use std::{fs, path::PathBuf};

    #[test]
    fn writes_sideload_library_and_prefix_config() {
        let root = std::env::temp_dir().join(format!("fgext-heroic-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let backend = HeroicBackend::new(root.clone());
        let registration = backend
            .register(
                "Test Game",
                &PathBuf::from("/games/Test/game.exe"),
                &root.join("pfx"),
            )
            .expect("register Heroic game");
        assert_eq!(registration.backend, "heroic");
        assert!(root.join("sideload_apps/library.json").is_file());
        assert!(
            root.join("GamesConfig")
                .join(format!("{}.json", registration.id))
                .is_file()
        );
        let _ = fs::remove_dir_all(root);
    }
}
