mod archive;
mod cli;
mod error;
#[allow(dead_code)]
mod faugus;
#[allow(dead_code)]
mod heroic;
mod install;
mod launcher;
mod registry;
mod runner;
mod steam;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Command};

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_logging(cli.verbose);

    match cli.command {
        Command::Install(args) => install::run(args),
        Command::List { data_dir } => registry::list(data_dir),
        Command::Remove { name, data_dir } => registry::remove(&name, data_dir),
        Command::Inspect { archive } => archive::inspect(&archive),
    }
}

fn init_logging(verbosity: u8) {
    let default = match verbosity {
        0 => "info",
        1 => "debug",
        _ => "trace",
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(default))
        .format_timestamp_secs()
        .init();
}
