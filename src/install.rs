use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use log::{info, warn};

use crate::{
    archive,
    cli::{InstallArgs, LauncherKind},
    error::{FgextError, io_at},
    launcher::LauncherBackend,
    registry::{self, InstalledGame},
    runner,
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

    let (staging, cleanup_staging) = if archive_path.is_dir() {
        info!(
            "using already-extracted installer directory {}",
            archive_path.display()
        );
        (archive_path.clone(), false)
    } else {
        let staging = archive::temp_dir("extract");
        info!("extracting {}", archive_path.display());
        archive::extract(&archive_path, &staging)?;
        (staging, true)
    };
    let installer = choose_installer(&archive::files_recursively(&staging)?)
        .ok_or(FgextError::InstallerNotFound)?;
    info!("running installer {}", installer.display());
    runner::run_installer(
        &args.runner,
        &args.proton,
        &args.umu_command,
        &installer,
        &staging,
        &install_dir,
    )?;
    let executable = choose_game_executable(&archive::files_recursively(&install_dir)?)
        .ok_or_else(|| FgextError::GameExecutableNotFound(install_dir.clone()))?;
    info!("selected game executable {}", executable.display());
    let wine_prefix = install_dir.join(".compatdata/pfx");

    let registration = if args.no_steam {
        None
    } else {
        match select_launcher(&args.launcher, &args.proton_tool)? {
            Some(backend) => match backend.register(&title, &executable, &wine_prefix) {
                Ok(registration) => {
                    info!(
                        "registered with {} (id {})",
                        registration.backend, registration.id
                    );
                    Some(registration)
                }
                Err(error) => {
                    if matches!(args.launcher, LauncherKind::Auto) {
                        warn!("launcher registration failed: {error:#}");
                        None
                    } else {
                        return Err(error);
                    }
                }
            },
            None => {
                info!("no launcher selected or detected");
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
        runner: format!("{:?}", args.runner).to_ascii_lowercase(),
        installed_at: now(),
        steam_appid: registration
            .as_ref()
            .and_then(|r| (r.backend == "steam").then(|| r.id.parse().ok()).flatten()),
        launcher: registration.as_ref().map(|r| r.backend.to_string()),
        launcher_id: registration.as_ref().map(|r| r.id.clone()),
    };
    let root = registry::data_dir(None);
    let mut games = registry::load(&root)?;
    games.retain(|old| old.name != title);
    games.push(game);
    registry::save(&root, &games)?;
    if cleanup_staging {
        let _ = fs::remove_dir_all(&staging);
    }
    println!(
        "Installed {title}\nExecutable: {}\nDirectory: {}",
        executable.display(),
        install_dir.display()
    );
    Ok(())
}

fn select_launcher(
    kind: &LauncherKind,
    proton_tool: &str,
) -> Result<Option<Box<dyn LauncherBackend>>> {
    match kind {
        LauncherKind::None => Ok(None),
        LauncherKind::Steam => Ok(Some(Box::new(crate::steam::SteamBackend::new(proton_tool)))),
        LauncherKind::Heroic => crate::heroic::HeroicBackend::detect()
            .map(|backend| Some(Box::new(backend) as Box<dyn LauncherBackend>))
            .ok_or_else(|| anyhow::anyhow!("Heroic Games Launcher was not detected; set FGEXT_HEROIC_CONFIG_DIR or use --launcher none")),
        LauncherKind::Faugus => crate::faugus::FaugusBackend::detect()
            .map(|backend| Some(Box::new(backend) as Box<dyn LauncherBackend>))
            .ok_or_else(|| anyhow::anyhow!("Faugus Launcher was not detected; set FGEXT_FAUGUS_CONFIG_DIR and FGEXT_FAUGUS_DATA_DIR or use --launcher none")),
        LauncherKind::Auto => {
            if crate::steam::is_available() {
                return Ok(Some(Box::new(crate::steam::SteamBackend::new(proton_tool))));
            }
            if let Some(backend) = crate::heroic::HeroicBackend::detect() {
                return Ok(Some(Box::new(backend)));
            }
            if let Some(backend) = crate::faugus::FaugusBackend::detect() {
                return Ok(Some(Box::new(backend)));
            }
            Ok(None)
        }
    }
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
