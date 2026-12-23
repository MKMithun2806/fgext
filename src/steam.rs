use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

use crate::launcher::{LauncherBackend, LauncherRegistration};

pub fn add_shortcut(name: &str, executable: &Path, proton_tool: &str) -> Result<u32> {
    let root = steam_root().ok_or_else(|| {
        anyhow::anyhow!("Steam installation was not found; use --no-steam or set STEAM_ROOT")
    })?;
    let user = env::var("STEAM_USER_ID")
        .ok()
        .or_else(|| {
            root.join("userdata")
                .read_dir()
                .ok()?
                .flatten()
                .find_map(|entry| {
                    entry
                        .file_type()
                        .ok()
                        .filter(|kind| kind.is_dir())
                        .map(|_| entry.file_name().to_string_lossy().into_owned())
                })
        })
        .ok_or_else(|| anyhow::anyhow!("Steam user id was not found; set STEAM_USER_ID"))?;
    let config = root.join("userdata").join(user).join("config");
    fs::create_dir_all(&config).with_context(|| format!("create {}", config.display()))?;
    let path = config.join("shortcuts.vdf");
    let mut shortcuts = if path.exists() {
        decode(&fs::read(&path)?)?
    } else {
        Vec::new()
    };
    shortcuts.retain(|s| s.name != name);
    let appid = shortcut_appid(name, executable);
    shortcuts.push(Shortcut {
        appid,
        name: name.into(),
        exe: executable.to_string_lossy().into(),
        start_dir: executable
            .parent()
            .unwrap_or(Path::new("."))
            .to_string_lossy()
            .into(),
        launch_options: String::new(),
        compat_tool: proton_tool.into(),
    });
    fs::write(&path, encode(&shortcuts)).with_context(|| format!("write {}", path.display()))?;
    Ok(appid)
}

pub struct SteamBackend {
    proton_tool: String,
}

pub fn is_available() -> bool {
    steam_root().is_some_and(|root| root.join("userdata").is_dir())
}

impl SteamBackend {
    pub fn new(proton_tool: impl Into<String>) -> Self {
        Self {
            proton_tool: proton_tool.into(),
        }
    }
}

impl LauncherBackend for SteamBackend {
    fn name(&self) -> &'static str {
        "steam"
    }

    fn register(
        &self,
        title: &str,
        executable: &Path,
        _wine_prefix: &Path,
    ) -> Result<LauncherRegistration> {
        let appid = add_shortcut(title, executable, &self.proton_tool)?;
        Ok(LauncherRegistration {
            backend: self.name(),
            id: appid.to_string(),
        })
    }
}

fn steam_root() -> Option<PathBuf> {
    env::var_os("STEAM_ROOT")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| {
            let home = env::var_os("HOME")?;
            [
                ".steam/steam",
                ".local/share/Steam",
                ".var/app/com.valvesoftware.Steam/data/.steam/steam",
            ]
            .into_iter()
            .map(|p| PathBuf::from(&home).join(p))
            .find(|p| p.is_dir())
        })
}

#[derive(Clone)]
struct Shortcut {
    appid: u32,
    name: String,
    exe: String,
    start_dir: String,
    launch_options: String,
    compat_tool: String,
}

fn shortcut_appid(name: &str, exe: &Path) -> u32 {
    0x8000_0000 | crc32(format!("{}{}", name, exe.display()).as_bytes())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn text_field(key: &str, value: &str) -> Vec<u8> {
    let mut out = vec![0];
    out.extend_from_slice(key.as_bytes());
    out.push(0);
    out.extend_from_slice(value.as_bytes());
    out.push(0);
    out
}
fn int_field(key: &str, value: u32) -> Vec<u8> {
    let mut out = vec![2];
    out.extend_from_slice(key.as_bytes());
    out.push(0);
    out.extend_from_slice(&value.to_le_bytes());
    out
}

fn encode(shortcuts: &[Shortcut]) -> Vec<u8> {
    let mut out = vec![0];
    out.extend_from_slice(b"shortcuts\0");
    out.push(0x08);
    for (i, s) in shortcuts.iter().enumerate() {
        out.push(0);
        out.extend_from_slice(&(i as u8).to_string().into_bytes());
        out.push(0);
        out.push(0x08);
        out.extend(int_field("appid", s.appid));
        out.extend(text_field("AppName", &s.name));
        out.extend(text_field("Exe", &s.exe));
        out.extend(text_field("StartDir", &s.start_dir));
        out.extend(text_field("LaunchOptions", &s.launch_options));
        out.extend(text_field("icon", ""));
        out.extend(text_field("ShortcutPath", ""));
        out.extend(text_field("CompatTool", &s.compat_tool));
        out.extend(text_field("IsHidden", "0"));
        out.extend(text_field("AllowDesktopConfig", "1"));
        out.extend(text_field("AllowOverlay", "1"));
        out.extend(text_field("OpenVR", "0"));
        out.push(0x08);
    }
    out.push(0x08);
    out
}

// Steam's file is a binary VDF. This deliberately reads only fields fgext writes and
// preserves no unrelated entries; users can remove/recreate the shortcut safely.
fn decode(bytes: &[u8]) -> Result<Vec<Shortcut>> {
    if bytes.len() < 3 || bytes[0] != 0 || !bytes[1..].starts_with(b"shortcuts\0") {
        anyhow::bail!("unsupported shortcuts.vdf format")
    }
    // Skip the root object type and its opening marker.
    let mut i = 12;
    let mut result = Vec::new();
    while i < bytes.len() {
        if bytes[i] == 8 {
            break;
        }
        if bytes[i] != 0 {
            anyhow::bail!("unsupported shortcuts.vdf key type")
        }
        let (_key, next) = read_string(bytes, i + 1)?;
        i = next;
        if i >= bytes.len() || bytes[i] != 8 {
            break;
        }
        i += 1;
        let mut fields = std::collections::HashMap::new();
        while i < bytes.len() && bytes[i] != 8 {
            let kind = bytes[i];
            i += 1;
            let (k, n) = read_string(bytes, i)?;
            i = n;
            if kind == 2 {
                if i + 4 > bytes.len() {
                    anyhow::bail!("truncated shortcuts.vdf")
                }
                fields.insert(
                    k,
                    u32::from_le_bytes(bytes[i..i + 4].try_into()?).to_string(),
                );
                i += 4;
            } else if kind == 0 {
                let (v, n) = read_string(bytes, i)?;
                i = n;
                fields.insert(k, v);
            } else {
                anyhow::bail!("unsupported shortcuts.vdf field type {kind}")
            }
        }
        if i < bytes.len() && bytes[i] == 8 {
            i += 1;
        }
        if let (Some(name), Some(exe)) = (fields.remove("AppName"), fields.remove("Exe")) {
            result.push(Shortcut {
                appid: fields
                    .remove("appid")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
                name,
                exe,
                start_dir: fields.remove("StartDir").unwrap_or_default(),
                launch_options: fields.remove("LaunchOptions").unwrap_or_default(),
                compat_tool: fields
                    .remove("CompatTool")
                    .unwrap_or_else(|| "proton_experimental".into()),
            });
        }
    }
    Ok(result)
}

fn read_string(bytes: &[u8], start: usize) -> Result<(String, usize)> {
    let end = bytes[start..]
        .iter()
        .position(|b| *b == 0)
        .map(|n| start + n)
        .ok_or_else(|| anyhow::anyhow!("truncated shortcuts.vdf"))?;
    Ok((String::from_utf8_lossy(&bytes[start..end]).into(), end + 1))
}

#[cfg(test)]
mod tests {
    use super::{Shortcut, decode, encode};

    #[test]
    fn shortcut_vdf_round_trips() {
        let source = vec![Shortcut {
            appid: 0x8000_0001,
            name: "Test Game".into(),
            exe: "/tmp/Test Game.exe".into(),
            start_dir: "/tmp".into(),
            launch_options: String::new(),
            compat_tool: "proton_experimental".into(),
        }];
        let decoded = decode(&encode(&source)).expect("valid shortcut VDF");
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].name, source[0].name);
        assert_eq!(decoded[0].exe, source[0].exe);
        assert_eq!(decoded[0].appid, source[0].appid);
    }
}
