use std::path::Path;

use anyhow::Result;

/// A launcher integration owns registration in its own library/configuration.
/// Backends must be safe to call repeatedly for the same game.
pub trait LauncherBackend {
    fn name(&self) -> &'static str;
    fn register(
        &self,
        title: &str,
        executable: &Path,
        wine_prefix: &Path,
    ) -> Result<LauncherRegistration>;
}

#[derive(Debug, Clone)]
pub struct LauncherRegistration {
    pub backend: &'static str,
    pub id: String,
}
