use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Clone, Debug, ValueEnum)]
pub enum RunnerKind {
    Proton,
    Umu,
}

#[derive(Clone, Debug, ValueEnum)]
pub enum LauncherKind {
    Auto,
    Steam,
    Heroic,
    Faugus,
    None,
}

#[derive(Debug, Parser)]
#[command(
    name = "fgext",
    version,
    about = "Install Windows game repacks on Linux with Proton"
)]
pub struct Cli {
    /// Increase logging detail (-v, -vv).
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Extract an archive, run its Windows installer through Proton, and register the game.
    Install(InstallArgs),
    /// Show games recorded by fgext.
    List {
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Remove a game from the fgext registry (files are left untouched).
    Remove {
        name: String,
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// List archive entries and detected installers without changing anything.
    Inspect { archive: PathBuf },
}

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// FitGirl-style archive (.zip, .7z, .rar, .tar.*) or an already-extracted directory.
    pub archive: PathBuf,
    /// Game/prefix directory. Defaults to $FGEXT_GAMES_DIR/<game-name>.
    #[arg(short, long)]
    pub directory: Option<PathBuf>,
    /// Proton executable, e.g. /path/to/Proton or proton.
    #[arg(long, default_value = "proton")]
    pub proton: String,
    /// Installer runner. Proton is the default; UMU uses umu-run.
    #[arg(long, value_enum, default_value_t = RunnerKind::Proton)]
    pub runner: RunnerKind,
    /// UMU executable when `--runner umu` is selected.
    #[arg(long, default_value = "umu-run")]
    pub umu_command: String,
    /// Override the inferred game title.
    #[arg(long)]
    pub name: Option<String>,
    /// Do not create a Steam non-Steam shortcut.
    #[arg(long)]
    pub no_steam: bool,
    /// Launcher integration to use after installation.
    #[arg(long, value_enum, default_value_t = LauncherKind::Auto)]
    pub launcher: LauncherKind,
    /// Proton compatibility tool name written to the Steam shortcut.
    #[arg(long, default_value = "proton_experimental")]
    pub proton_tool: String,
    /// Reserved for future non-interactive installer flags.
    #[arg(long, hide = true)]
    pub yes: bool,
}
