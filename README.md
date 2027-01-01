<div align="center">
  <img src="assets/logo/polyonga.png" alt="" width="96" height="96" />
  <h1>Polyonga</h1>
  <p><strong>Low poly 3D modeling from simple, modular parts, for Windows.</strong></p>
  <p>Put a model together from ready parts and shapes by hand,<br />or describe it to an AI that builds with the same editable parts.</p>
  <p>
    <a href="https://github.com/Nitoeus/Polyonga/releases/latest"><strong>Download</strong></a> ·
    <a href="docs/guide.md">Guide</a> ·
    <a href="CHANGELOG.md">Changelog</a> ·
    <a href="LICENSE">GPL-3.0</a>
  </p>
  <p><strong>English</strong> · <a href="README.tr.md">Türkçe</a></p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-en-dark.png" />
    <img src="docs/images/hero-en-light.png" alt="Polyonga with a small garden built from its parts" width="1000" />
  </picture>
</p>

## What it does

### Parts and shapes

Pick a part, click where it should go, done. Seven kits bring houses, nature, furniture, vehicles, characters, dungeons and tools, and what you build can become a part of your own kit. Scatter copies over a surface, or link them so that all change together.

19 shapes, 3D text among them, stay adjustable at any time and look flat or smooth. Draw an outline to pull it out or turn it, cut shapes out of each other, and stack modifiers such as bevel, repeat, twist and bend.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/shapes-en-dark.png" />
    <img src="docs/images/shapes-en-light.png" alt="One cylinder turned into a ring of crystals by modifiers" width="900" />
  </picture>
</p>

### Free editing

Move the points, edges and faces of any shape while its modifiers keep working. Extrude, inset, bevel, bridge, cut with the knife, work on both sides at once, sculpt with brushes, and paint single faces. One click brings the original shape back.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/mesh-en-dark.png" />
    <img src="docs/images/mesh-en-light.png" alt="Editing the faces of a tower" width="900" />
  </picture>
</p>

### Color, skeletons and movement

Palettes recolor a whole model at once, with metal, glass and light. Paint directly on the surface, or put pictures on it; the flat layout is made for you. A skeleton fits itself to a person or an animal, and ready movements such as walking and jumping turn into clips that you can change key by key. Shape keys mix other forms of a shape into it, such as a smile.

### Ready for games, printing and pictures

Export GLB or FBX for game engines, OBJ, STL for 3D printing, or pictures and sprite strips from up to 16 directions. GLB and FBX models with their textures, skeletons, shape keys and clips, and OBJ models can be added to a project.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/sprites-en-dark.png" />
    <img src="docs/images/sprites-en-light.png" alt="Saving a car as sprites from eight directions" width="900" />
  </picture>
</p>

### Modeling with AI

Use the AI you like. Claude Code, ChatGPT, Antigravity, Cursor and any other program with MCP can build in the open window while you watch, and every step can be undone. A chat inside the program does the same with Claude, Gemini, ChatGPT, local models through Ollama, or any OpenAI-compatible service. Both are optional.

Everything is described in the **[guide](docs/guide.md)**.

## Download

Needs Windows 10 or 11 (64-bit) and a graphics driver with DirectX 12 or Vulkan. Get one of these from the [latest release](https://github.com/Nitoeus/Polyonga/releases/latest):

| File | |
| --- | --- |
| `Polyonga-*-Setup.exe` | Installer, no administrator rights |
| `Polyonga-*-Portable.zip` | Portable, nothing to install |

The files are not signed, so Windows SmartScreen may warn you. To check a download, compare it with `SHA256SUMS.txt` from the same release:

```powershell
Get-FileHash .\Polyonga-*-Setup.exe
```

## Getting started

A short tour shows the first steps, and three example projects wait in the File menu. Choose a part on the left and click in the view to place it. Then:

| Input | |
| --- | --- |
| Right button, middle button, wheel | Orbit, pan, zoom |
| <kbd>Q</kbd> <kbd>W</kbd> <kbd>E</kbd> <kbd>R</kbd> <kbd>B</kbd> | Select, move, rotate, scale, paint |
| <kbd>Ctrl</kbd> + <kbd>K</kbd> | Search shapes, tools and commands |
| <kbd>F</kbd> | Focus on the selection |
| <kbd>Tab</kbd> | Edit points, edges and faces |
| <kbd>Ctrl</kbd> + <kbd>Z</kbd> | Undo |

View, **Controls** shows all of them. The interface is in English and Turkish, with a dark and a light theme.

## Updates

Polyonga looks for a newer version on GitHub when it starts and only tells you about it. Nothing is downloaded until you press **Download**; the installer is then checked against its SHA-256 sum before it runs. The portable version opens the download page instead. The check can be turned off in the settings.

## Security and privacy

- No account, no tracking. Your models stay on your computer.
- Polyonga goes online for two things: to look for updates on GitHub, and for the chat if you use it. The chat sends your messages, the content of the project and preview pictures to the AI service you chose; with a local model they stay on your computer.
- AI programs connect through this computer only, with a secret that changes at every start. The settings can turn it off. Connecting one adds an entry to its settings after making a backup.
- API keys are optional and only read from the environment or from a `.env` file, which you fill in yourself. They are only sent to their own service.
- Settings, own kits and a copy of unsaved work are in `%APPDATA%\polyonga`. They are **not encrypted**.

## Building

Needs [Rust](https://rustup.rs) with the MSVC build tools:

```powershell
cargo run --release
```

Tests, packages and the structure of the code are described in [Developing Polyonga](docs/development.md).

## License

[GNU GPL v3.0](LICENSE) — © 2026 Nitoeus.

The licenses of all parts are in the `licenses` folder of each download. What you make with Polyonga, including its built-in parts, is yours.
