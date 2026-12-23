use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledGame {
    pub name: String,
    pub archive: PathBuf,
    pub install_dir: PathBuf,
    pub executable: PathBuf,
    pub proton: String,
    #[serde(default)]
    pub runner: String,
    pub installed_at: String,
    pub steam_appid: Option<u32>,
    #[serde(default)]
    pub launcher: Option<String>,
    #[serde(default)]
    pub launcher_id: Option<String>,
}

pub fn data_dir(explicit: Option<PathBuf>) -> PathBuf {
    explicit
        .or_else(|| env::var_os("FGEXT_DATA_DIR").map(PathBuf::from))
        .or_else(|| env::var_os("XDG_DATA_HOME").map(|p| PathBuf::from(p).join("fgext")))
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share/fgext")))
        .unwrap_or_else(|| PathBuf::from(".fgext"))
}

pub fn games_dir() -> PathBuf {
    env::var_os("FGEXT_GAMES_DIR")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join("Games/fgext")))
        .unwrap_or_else(|| PathBuf::from("games"))
}

pub fn load(root: &Path) -> Result<Vec<InstalledGame>> {
    let path = root.join("games.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    Ok(serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?)
}

pub fn save(root: &Path, games: &[InstalledGame]) -> Result<()> {
    fs::create_dir_all(root).with_context(|| format!("create {}", root.display()))?;
    let path = root.join("games.json");
    let temp = root.join("games.json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(games)?)
        .with_context(|| format!("write {}", temp.display()))?;
    fs::rename(&temp, &path).with_context(|| format!("replace {}", path.display()))?;
    Ok(())
}

pub fn list(explicit: Option<PathBuf>) -> Result<()> {
    let root = data_dir(explicit);
    let games = load(&root)?;
    if games.is_empty() {
        println!("No games recorded in {}", root.display());
        return Ok(());
    }
    for game in games {
        println!(
            "{}\n  executable: {}\n  directory: {}",
            game.name,
            game.executable.display(),
            game.install_dir.display()
        );
    }
    Ok(())
}

pub fn remove(name: &str, explicit: Option<PathBuf>) -> Result<()> {
    let root = data_dir(explicit);
    let mut games = load(&root)?;
    let before = games.len();
    games.retain(|game| game.name != name);
    if games.len() == before {
        anyhow::bail!("game not found in registry: {name}");
    }
    save(&root, &games)?;
    println!("Removed {name} from the fgext registry; installed files were left untouched.");
    Ok(())
}
