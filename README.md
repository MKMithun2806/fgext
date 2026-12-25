# fgext

`fgext` is a small Linux CLI for installing Windows game repacks with Proton.
It follows the practical part of FitGirl-style workflows: extract an archive,
find the setup executable, run it with Proton, find the installed game, and
optionally add a Steam non-Steam shortcut.

## Usage

```text
fgext install ./Game.zip --directory ~/Games/fgext/game --proton proton
fgext install ./Game.zip --runner umu --launcher heroic
fgext inspect ./Game.7z
fgext list
fgext remove "Game"
```

ZIP files are extracted in-process. Other archive formats supported by the
installed `7z` command (including `.7z`, `.rar`, and tar variants) use that
command as a backend. An already-extracted installer directory can also be
passed directly to `install`; it is used in place and is never deleted.
The installer is intentionally interactive.

The default game directory is `$FGEXT_GAMES_DIR/<slug>` or `~/Games/fgext/<slug>`.
The registry is stored at `$FGEXT_DATA_DIR/games.json` or
`$XDG_DATA_HOME/fgext/games.json`.

Each install gets an isolated `.compatdata` directory beneath its chosen game
directory. `fgext` records the selected executable and auto-selects an available
launcher. Use `--launcher steam|heroic|faugus|none` to choose explicitly. Set
`STEAM_ROOT` or `STEAM_USER_ID` when Steam auto-detection is not suitable; pass
`--no-steam` to skip launcher registration for compatibility with older usage.

## Architecture

- `archive`: safe ZIP extraction and external archive backend.
- `install`: installer/executable selection and Proton process lifecycle.
- `steam`: minimal binary `shortcuts.vdf` integration.
- `launcher`: backend trait and registration result shared by launcher integrations.
- `registry`: atomic JSON tracking of installed games.
- `cli`: `clap` command definitions.

The install flow keeps launcher integration separate from archive discovery and
runner execution, so additional launchers can be added without changing the
core install flow.

## Roadmap

- [x] Add an explicit launcher backend abstraction alongside the current Steam backend.
- [x] Add Heroic Games Launcher registration, including per-game prefix metadata
      and library entries for native and Flatpak installations.
- [x] Add Faugus Launcher registration with its `games.json` format and prefix
      configuration.
- [x] Add UMU-specific execution support, including `umu-run`, `GAMEID`, and
      runtime environment configuration.
- [x] Detect available launchers and let `install` select one explicitly.
- [x] Add integration tests using isolated fixture configuration directories.

## Arch Linux / AUR

The repository includes a `PKGBUILD` and `.SRCINFO` for the `fgext` AUR
package. The `PKGBUILD` expects a GitHub release tag named `v<version>`; after
creating the tag, run `updpkgsums` before submitting the package.

Once published to the AUR, users can install it with:

```bash
yay -S fgext
# or
paru -S fgext
```
