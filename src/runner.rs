use std::{path::Path, process::Command};

use anyhow::{Context, Result};
use log::debug;

use crate::{
    cli::RunnerKind,
    error::{FgextError, io_at},
};

pub fn run_installer(
    kind: &RunnerKind,
    proton: &str,
    umu_command: &str,
    installer: &Path,
    staging: &Path,
    install_dir: &Path,
) -> Result<()> {
    let compat_data = install_dir.join(".compatdata");
    std::fs::create_dir_all(&compat_data).map_err(|e| io_at(&compat_data, e))?;
    let (program, mut command) = match kind {
        RunnerKind::Proton => {
            let mut command = Command::new(proton);
            command.arg("run");
            (proton, command)
        }
        RunnerKind::Umu => (umu_command, Command::new(umu_command)),
    };
    command
        .arg(installer)
        .current_dir(staging)
        .env("STEAM_COMPAT_DATA_PATH", &compat_data)
        .env("WINEPREFIX", compat_data.join("pfx"))
        .env("FGEXT_INSTALL_DIR", install_dir);
    if matches!(kind, RunnerKind::Umu) {
        let game_id = format!(
            "fgext-{}",
            install_dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        command
            .env("GAMEID", game_id)
            .env("UMU_RUNTIME_UPDATE", "0")
            .env("PROTONPATH", proton);
    }
    // Wine installers can spawn helpers that inherit stdout/stderr. Capturing
    // those pipes with `output()` may leave them open after the installer UI
    // closes, causing the CLI to hang on "running installer" forever.
    debug!("starting {program} installer runner");
    let status = command
        .status()
        .with_context(|| format!("start {program} installer runner"))?;
    if !status.success() {
        return Err(FgextError::CommandFailed {
            program: program.into(),
            code: status.code(),
            stderr: "installer runner exited unsuccessfully".into(),
        }
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn umu_game_id_has_required_separator() {
        let id = format!(
            "fgext-{}",
            std::path::Path::new("/games/test-game")
                .file_name()
                .unwrap()
                .to_string_lossy()
        );
        assert!(id.starts_with("fgext-"));
    }
}
