# Developing Polyonga

**English** · [Türkçe](development.tr.md) · [Back to the README](../README.md)

## Build and test

Needs [Rust](https://rustup.rs) 1.95 or later, with the C++ build tools of Visual Studio.

```powershell
cargo run --release
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

The tests of the interface run the real program without a window, but they need a graphics driver. With `POLYONGA_SHOTS`, they save what they see to an existing folder; the pictures of the README come from the test `pictures`:

```powershell
$env:POLYONGA_SHOTS = "$PWD\docs\images"
cargo test -p polyonga --test pictures
```

Scenes with a million triangles are measured on the graphics card, alone and in a release build:

```powershell
cargo test --release -p polyonga --test large -- --ignored --nocapture
```

`POLYONGA_DATA_DIR` gives a test copy a folder of its own, so that your settings stay as they are. [Test with new users](testing.md) uses that to watch a first start.

This writes the installer, the portable version and their checksums to `releases/`. It needs [Inno Setup 6](https://jrsoftware.org/isinfo.php); with `-NoInstaller` it only makes the portable version:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

## Structure

| Folder | Content |
|---|---|
| `crates/` | The program, split by responsibility |
| `assets/i18n/` | All texts, in English and Turkish; every key is in both files |
| `assets/kits/` | The built-in part kits |
| `assets/palettes.json` | The standard colors and palettes |
| `assets/examples.json` | The example projects |
| `assets/logo/` | The logo |
| `scripts/` | Packaging and collecting licenses |
| `docs/` | Guide and pictures |

Dependencies between the crates only point downwards:

| Crate | Responsibility |
|---|---|
| `app` | The window: view, panels, dialogs, settings and updates |
| `ai` | Tools for the AI, the MCP server, the connection to an open window, connecting other AI programs, and the chat |
| `render` | Draws the scene and finds what is below the pointer |
| `export` | Writes GLB, FBX, OBJ, STL and PNG, reads GLB and OBJ |
| `core` | Projects, undo, palettes, part kits and files |
| `geometry` | Shapes, modifiers, booleans and mesh editing |

Buttons, menus and shortcuts all create an `Action`, which runs at the end of the frame. `app/src/commands/table.rs` lists every command with its shortcut, what it needs and its MCP tool; menus, shortcuts and the search read it, and a test asks for a tool or a reason. Every change to a project goes through `Session::edit`: when it fails, nothing changes, and when it succeeds, it is one undo step. The AI uses the same functions, so what it does can be undone too.

`Evaluator` turns objects into meshes and only repeats that for what changed.

## Adding things

- **Part:** describe it in a file of `assets/kits`. Saving a part in the program writes the same format.
- **Example project:** describe it in `assets/examples.json` with parts, or with objects as `add_objects` takes them. Its name appears in the File menu and in the tour by itself; the command for the search goes into `commands/table.rs`.
- **Shape or modifier:** add it to `Shape` or `Modifier` in `geometry`, its settings to `panels/shape_params.rs` or `panels/modifiers.rs`, and its texts to both languages. The tests check that every one builds a closed mesh and has its texts.
- **AI service or program:** add the service to `ai/src/chat/providers.rs`, or the program with its settings file to `ai/src/connect/mod.rs`.
- **AI tool:** describe it next to its code in `ai/src/tools`, list it in `schema.rs` and run it in `mod.rs`. Every conversation starts with the whole list, so a test limits its length: name rare fields with `more`, and put long explanations into `topics.rs`. Ranges in the schema are checked for you.

## Releasing

Set the version in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, add a section at the top of `CHANGELOG.md`, and push a tag such as `v1.0.0`. GitHub Actions tests, builds and publishes the packages with that section as the release notes. The program finds updates by the name of the repository and of these files, so neither may change. A fork sets its own with `POLYONGA_REPO=owner/name` when building.
