# Polyonga guide

**English** · [Türkçe](guide.tr.md) · [Back to the README](../README.md)

## The window

- **Left:** parts, shapes, the objects of the scene, and the AI assistant. The buttons at the edge switch between them.
- **Middle:** the 3D view, with the tools above and the colors below.
- **Right:** the settings of what is selected. The panel appears with a selection; its groups fold, and the button next to the name hides it.
- **Above the selection:** duplicate, drop to ground, focus and delete.

View, **Controls** lists the mouse and all keys.

| Key | |
|---|---|
| Q W E R B | Select, move, rotate, scale, paint |
| F | Focus on the selection |
| 1, 3, 7 | Front, right and top view |
| 5 | Perspective on or off |
| Arrows, Page Up, Page Down | Move by one grid step |
| Tab | Edit points, edges and faces |
| Ctrl + C, X, V, D | Copy, cut, paste, duplicate |
| Ctrl + G, Ctrl + Shift + G | Group, ungroup |
| Delete | Delete |
| Esc | Leave the current mode, or select nothing |

## Building

Click a part or a shape on the left, then click where it should go. It rests on whatever is below the pointer. R turns it, Shift + click places several, Esc cancels.

Drag an object to slide it over the ground, or drag the arrows, rings and handles of the tool. Moves snap to the grid; hold Ctrl to switch that off for a moment. The size of the steps is next to the magnet button and in the settings.

A click selects the whole group, a double click reaches the object inside. Shift + click and dragging a box select several.

## Shapes

Every shape keeps its settings, such as the number of sides of a cylinder. **Draw a shape** opens a drawing area: click to add points, drag to move them, right-click to remove them. The outline is then pulled out or turned around an axis.

**Modifiers** change a shape without losing its settings and work from top to bottom:

| Modifier | |
|---|---|
| Bevel | Cuts sharp edges or rounds them |
| Mirror | Adds a mirrored copy |
| Repeat, Repeat in a circle | Adds copies in a row or around an axis |
| Taper, Twist, Bend | Deform from bottom to top |
| Irregular | Moves points a little for a hand-made look |
| Subdivide | Splits every face |

To **combine shapes**, select the one that should change first, then the others, and choose join, cut out or overlap only on the right. The others move below the first one in the scene and can still be changed.

## Free editing

Tab turns a shape into a free mesh. Its settings and modifiers become fixed then; Undo brings them back. Choose points, edges or faces with 1, 2 and 3, and use the tools on the right. X extrudes faces, I insets them. The amount of the last step can still be changed below the tools. A loop cut needs one selected edge.

## Colors

The colors below the view belong to the project. A click colors the selection. With the paint tool, a click or a drag colors what is below the pointer, and Alt + click picks a color up. The pen changes a color everywhere it is used; metal, roughness and glow are part of it. The palette button replaces all standard colors at once.

## Parts of your own

Select something and choose Edit, **Save as part**. A part belongs to a kit with the name you give. Kits are single JSON files in `%APPDATA%\polyonga\kits`, so they can be shared; File, **Import part kit** adds one.

## Files

- **Projects** end in `.polyonga`. They are JSON text and contain everything except your own kits.
- **Add a model** puts the objects of an `.obj` file or of another project into the open one. Colors come from the `.mtl` file next to it; textures are ignored. The limit is 200,000 faces.
- **Drag files into the window** to open projects, add models or import kits.
- **Copy and paste** also works between two windows.

| Export | |
|---|---|
| GLB | Best for Unity, Unreal Engine, Godot and Blender; with colors, metal and glow |
| OBJ | For older programs; the colors are in an `.mtl` file next to it |
| STL | For 3D printing, without colors. One meter in Polyonga is 1000 mm, so scale it in the slicer |
| Picture or sprites | PNG with a transparent background, from 1, 4, 8 or 16 directions side by side |

Every 45 seconds, unsaved work is copied to a recovery file. After a crash, Polyonga offers it at the next start.

## Modeling with AI

Everything is in the settings under **AI settings**, or behind the settings button in the chat. When the chat has changed the project, **Undo answer** takes back everything it did, and **Show** selects it.

### Other programs, through MCP

This needs no API key; the program uses the account you already have there. Press **Connect a program** at the top of the window, then **Connect** next to Claude Code, Claude Desktop, ChatGPT and Codex, Google Antigravity, Gemini CLI, Cursor or VS Code. Then restart that program. Polyonga adds one entry to its settings and first copies the old file to `*.polyonga-backup`.

For any other program that supports local MCP servers, press **Copy MCP entry** and paste it into its settings. Websites such as chatgpt.com cannot reach a local server.

Then ask for a model, for example "build a low poly wooden house in Polyonga". Changes appear in the open window and can be undone like your own. Without an open window, the AI works on a project in memory and saves it to a file.

These programs can also open, save and export files. The AI has to ask before it replaces a file or gives up unsaved changes, but this is a rule for the AI and not a lock. The setting **Let AI programs edit the open project** turns the connection to the window off.

### The assistant in the window

Choose the AI above the chat. Changing it starts a new conversation about the same project.

| AI | Key |
|---|---|
| Claude | `ANTHROPIC_API_KEY`, or a sign-in with `ant auth login` |
| Gemini | `GEMINI_API_KEY` |
| ChatGPT | `OPENAI_API_KEY` |
| OpenRouter | `OPENROUTER_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Mistral | `MISTRAL_API_KEY` |
| Ollama | None, runs on your computer |

**Open key file** opens `%APPDATA%\polyonga\.env`, where the key belongs; environment variables work too. API keys are billed separately from subscriptions. **Show available models** lists what your key can use, so a newer model needs no update of Polyonga.

**Add another AI** accepts every service with an OpenAI-compatible address, such as LM Studio at `http://localhost:1234/v1`. The model has to support tools. If it cannot see pictures, it works without previews.

Small local models are often too weak for modeling. For Ollama, also raise the context length, for example with `OLLAMA_CONTEXT_LENGTH=32768`, because the tools do not fit into a short one.

Claude uses Claude Opus 5.6, for which Anthropic keeps the data for 30 days. If a safety filter stops a request by mistake, another Claude model answers.

## Settings and folders

| Place | |
|---|---|
| `%APPDATA%\polyonga\settings.json` | Settings and recent projects |
| `%APPDATA%\polyonga\kits` | Your own part kits |
| `%APPDATA%\polyonga\recovery*.polyonga` | Copies of unsaved work |
| `%APPDATA%\polyonga\polyonga.log` | Technical details of errors, useful for a bug report |

Uninstalling leaves this folder in place. `POLYONGA_DATA_DIR` sets another one.

## Problems

- **The window does not open:** update the graphics driver. Polyonga needs DirectX 12 or Vulkan.
- **"makes more than 200000 faces":** a modifier would create too much. Lower its count, levels or roundness.
- **Something else:** open an [issue](https://github.com/Nitoeus/Polyonga/issues) with the last lines of the log. Look through them first, because they can contain folder names.
