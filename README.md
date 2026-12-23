# fgext

`fgext` is a small Linux CLI for installing Windows game repacks with Proton.
It follows the practical part of FitGirl-style workflows: extract an archive,
find the setup executable, run it with Proton, find the installed game, and
optionally add a Steam non-Steam shortcut.

## Usage

```text
fgext install ./Game.zip --directory ~/Games/fgext/game --proton proton
fgext inspect ./Game.7z
fgext list
fgext remove "Game"
```

ZIP files are extracted in-process. Other archive formats supported by the
installed `7z` command (including `.7z`, `.rar`, and tar variants) use that
command as a backend. The installer is intentionally interactive.

The default game directory is `$FGEXT_GAMES_DIR/<slug>` or `~/Games/fgext/<slug>`.
The registry is stored at `$FGEXT_DATA_DIR/games.json` or
`$XDG_DATA_HOME/fgext/games.json`.

Each install gets an isolated `.compatdata` directory beneath its chosen game
directory. `fgext` records the selected executable and writes a Steam shortcut
when Steam is detected. Set `STEAM_ROOT` or `STEAM_USER_ID` when auto-detection
is not suitable; pass `--no-steam` to skip shortcut creation.

## Architecture

- `archive`: safe ZIP extraction and external archive backend.
- `install`: installer/executable selection and Proton process lifecycle.
- `steam`: minimal binary `shortcuts.vdf` integration.
- `launcher`: backend trait and registration result shared by launcher integrations.
- `registry`: atomic JSON tracking of installed games.
- `cli`: `clap` command definitions.

The install flow keeps launcher integration separate so Heroic and UMU can be
added as backends later without changing archive discovery or registry logic.

## Roadmap

- [ ] Add an explicit launcher backend abstraction alongside the current Steam backend.
- [x] Add Heroic Games Launcher registration, including per-game prefix metadata
      and library entries for native and Flatpak installations.
- [x] Add Faugus Launcher registration with its `games.json` format and prefix
      configuration.
- [ ] Add UMU-specific execution support, including `umu-run`, `GAMEID`, and
      runtime environment configuration.
- [ ] Detect available launchers and let `install` select one explicitly.
- [ ] Add integration tests using isolated fixture configuration directories.
