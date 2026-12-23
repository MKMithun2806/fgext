use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result};
use log::{debug, info, warn};

use crate::{
    archive,
    cli::InstallArgs,
    error::{FgextError, io_at},
    launcher::LauncherBackend,
    registry::{self, InstalledGame},
};

const DENYLIST: &[&str] = &[
    "unins",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "directx",
    "dotnet",
    "redist",
    "crashreport",
];

pub fn run(args: InstallArgs) -> Result<()> {
    let archive_path = fs::canonicalize(&args.archive)
        .with_context(|| format!("archive not found: {}", args.archive.display()))?;
    let title = args
        .name
        .clone()
        .unwrap_or_else(|| infer_name(&archive_path));
    let install_dir = args
        .directory
        .clone()
        .unwrap_or_else(|| registry::games_dir().join(slugify(&title)));
    if install_dir.exists()
        && fs::read_dir(&install_dir)
            .map_err(|e| io_at(&install_dir, e))?
            .next()
            .is_some()
    {
        anyhow::bail!("install directory is not empty: {}", install_dir.display());
    }
    fs::create_dir_all(&install_dir).map_err(|e| io_at(&install_dir, e))?;

    let staging = archive::temp_dir("extract");
    info!("extracting {}", archive_path.display());
    archive::extract(&archive_path, &staging)?;
    let installer = choose_installer(&archive::files_recursively(&staging)?)
        .ok_or(FgextError::InstallerNotFound)?;
    info!("running installer {}", installer.display());
    run_proton(&args.proton, &installer, &staging, &install_dir)?;
    let executable = choose_game_executable(&archive::files_recursively(&install_dir)?)
        .ok_or_else(|| FgextError::GameExecutableNotFound(install_dir.clone()))?;
    info!("selected game executable {}", executable.display());
    let wine_prefix = install_dir.join(".compatdata/pfx");

    let steam_appid = if args.no_steam {
        None
    } else {
        let backend = crate::steam::SteamBackend::new(&args.proton_tool);
        match backend.register(&title, &executable, &wine_prefix) {
            Ok(registration) => {
                info!(
                    "registered with {} (id {})",
                    registration.backend, registration.id
                );
                registration.id.parse().ok()
            }
            Err(error) => {
                warn!("could not add Steam shortcut: {error:#}");
                None
            }
        }
    };
    let game = InstalledGame {
        name: title.clone(),
        archive: archive_path,
        install_dir: install_dir.clone(),
        executable: executable.clone(),
        proton: args.proton,
        installed_at: now(),
        steam_appid,
    };
    let root = registry::data_dir(None);
    let mut games = registry::load(&root)?;
    games.retain(|old| old.name != title);
    games.push(game);
    registry::save(&root, &games)?;
    let _ = fs::remove_dir_all(&staging);
    println!(
        "Installed {title}\nExecutable: {}\nDirectory: {}",
        executable.display(),
        install_dir.display()
    );
    Ok(())
}

fn run_proton(proton: &str, installer: &Path, staging: &Path, install_dir: &Path) -> Result<()> {
    let compat_data = install_dir.join(".compatdata");
    fs::create_dir_all(&compat_data).map_err(|e| io_at(&compat_data, e))?;
    let output = Command::new(proton)
        .arg("run")
        .arg(installer)
        .current_dir(staging)
        .env("STEAM_COMPAT_DATA_PATH", &compat_data)
        .env("WINEPREFIX", &compat_data.join("pfx"))
        .env("FGEXT_INSTALL_DIR", install_dir)
        .output()
        .with_context(|| format!("start Proton executable `{proton}`"))?;
    debug!(
        "installer stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    if !output.status.success() {
        return Err(FgextError::CommandFailed {
            program: proton.into(),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().into(),
        }
        .into());
    }
    Ok(())
}

fn choose_installer(files: &[PathBuf]) -> Option<PathBuf> {
    let mut candidates: Vec<_> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && !denied(p))
        .cloned()
        .collect();
    candidates.sort_by_key(|p| {
        let n = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if n == "setup.exe" {
            0
        } else if n.contains("install") {
            1
        } else {
            2
        }
    });
    candidates.into_iter().next()
}

fn choose_game_executable(files: &[PathBuf]) -> Option<PathBuf> {
    let mut candidates: Vec<_> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && !denied(p))
        .cloned()
        .collect();
    candidates.sort_by_key(|p| {
        let n = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        (
            n.contains("launcher") || n.contains("setup"),
            fs::metadata(p)
                .map(|m| std::cmp::Reverse(m.len()))
                .unwrap_or(std::cmp::Reverse(0)),
        )
    });
    candidates.into_iter().next()
}

fn denied(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    DENYLIST.iter().any(|word| lower.contains(word))
}
fn infer_name(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = name
        .split("[")
        .next()
        .unwrap_or(&name)
        .trim_end_matches(['-', '_', '.', ' ']);
    name.to_string()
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
    out.trim_matches('-').to_string().if_empty_then("game")
}
fn now() -> String {
    format!(
        "{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    )
}

trait EmptyFallback {
    fn if_empty_then(self, fallback: &str) -> String;
}
impl EmptyFallback for String {
    fn if_empty_then(self, fallback: &str) -> String {
        if self.is_empty() {
            fallback.into()
        } else {
            self
        }
    }
}
