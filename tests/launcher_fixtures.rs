use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use zip::{ZipWriter, write::SimpleFileOptions};

fn fixture_root(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "fgext-integration-{label}-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn create_archive(root: &Path) -> PathBuf {
    let path = root.join("fixture.zip");
    let file = fs::File::create(&path).unwrap();
    let mut archive = ZipWriter::new(file);
    archive
        .start_file("setup.exe", SimpleFileOptions::default())
        .unwrap();
    archive.write_all(b"fake setup").unwrap();
    archive.finish().unwrap();
    path
}

fn create_fake_proton(root: &Path) -> PathBuf {
    let path = root.join("fake-proton");
    fs::write(&path, "#!/bin/sh\nmkdir -p \"$FGEXT_INSTALL_DIR/drive_c/game\"\nprintf game > \"$FGEXT_INSTALL_DIR/drive_c/game/Game.exe\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).unwrap();
    }
    path
}

fn run_install(root: &Path, launcher: &str) -> std::process::Output {
    let archive = create_archive(root);
    let proton = create_fake_proton(root);
    let install_dir = root.join("install");
    let mut command = Command::new(env!("CARGO_BIN_EXE_fgext"));
    command
        .args([
            "install",
            archive.to_str().unwrap(),
            "--directory",
            install_dir.to_str().unwrap(),
            "--proton",
            proton.to_str().unwrap(),
            "--launcher",
            launcher,
            "--name",
            "Fixture Game",
        ])
        .env("HOME", root.join("home"))
        .env("FGEXT_DATA_DIR", root.join("registry"))
        .env("FGEXT_GAMES_DIR", root.join("games"));
    if launcher == "heroic" {
        command.env("FGEXT_HEROIC_CONFIG_DIR", root.join("heroic"));
        fs::create_dir_all(root.join("heroic")).unwrap();
    } else {
        command
            .env("FGEXT_FAUGUS_CONFIG_DIR", root.join("faugus-config"))
            .env("FGEXT_FAUGUS_DATA_DIR", root.join("faugus-data"));
        fs::create_dir_all(root.join("faugus-config")).unwrap();
    }
    command.output().unwrap()
}

fn run_install_from_directory(root: &Path) -> std::process::Output {
    let extracted = root.join("extracted");
    fs::create_dir_all(&extracted).unwrap();
    fs::write(extracted.join("setup.exe"), b"fake setup").unwrap();
    let proton = create_fake_proton(root);
    let install_dir = root.join("install");
    let config_dir = root.join("heroic");
    fs::create_dir_all(&config_dir).unwrap();
    Command::new(env!("CARGO_BIN_EXE_fgext"))
        .args([
            "install",
            extracted.to_str().unwrap(),
            "--directory",
            install_dir.to_str().unwrap(),
            "--proton",
            proton.to_str().unwrap(),
            "--launcher",
            "heroic",
            "--name",
            "Extracted Fixture",
        ])
        .env("HOME", root.join("home"))
        .env("FGEXT_DATA_DIR", root.join("registry"))
        .env("FGEXT_GAMES_DIR", root.join("games"))
        .env("FGEXT_HEROIC_CONFIG_DIR", config_dir)
        .output()
        .unwrap()
}

#[test]
fn heroic_registration_works_through_cli_install() {
    let root = fixture_root("heroic");
    let output = run_install(&root, "heroic");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(root.join("heroic/sideload_apps/library.json").is_file());
    assert!(
        root.join("heroic/GamesConfig")
            .read_dir()
            .unwrap()
            .next()
            .is_some()
    );
    assert!(root.join("registry/games.json").is_file());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn faugus_registration_works_through_cli_install() {
    let root = fixture_root("faugus");
    let output = run_install(&root, "faugus");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(root.join("faugus-data/games.json").is_file());
    assert!(root.join("registry/games.json").is_file());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn already_extracted_directory_works_without_being_removed() {
    let root = fixture_root("extracted-directory");
    let extracted = root.join("extracted");
    let output = run_install_from_directory(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(extracted.is_dir());
    assert!(extracted.join("setup.exe").is_file());
    let _ = fs::remove_dir_all(root);
}
