# Polyonga roadmap

Goal: a complete, easy tool for game assets: model, color, rig, animate, export.
Status: **approved on 2026-12-28**; Phases 1 and 2 are finished, except for the open points of Phase 2 below; Phases 3a, 3b, 3c, 4, 5, 6 and 7 are finished; Phase 8 is finished except for the test with new users. Written against version 1.2.0 on 2026-12-28.

Each phase starts with a short plan and mockups, and ends with build, clippy, tests, screenshots and a report. Work stops after each phase until it is approved.

## 1. What exists today

| Area | State |
|---|---|
| Shapes | 18 pickers, 17 parametric shapes and free meshes; all closed in tests |
| Modifiers | 9, non-destructive; booleans keep their operands editable |
| Mesh editing | Points, edges, faces; extrude, inset, bevel, bridge, fill, knife, loop cut, edge slide, connect, merge, subdivide, flip, delete, paint, soft selection, symmetry, align |
| Color | One palette per project, up to 256 swatches with color, metal, roughness and glow |
| Files | JSON project (format version 1), GLB, OBJ, STL, PNG and sprite strips; reads OBJ |
| Safety | Atomic writes, 200 undo steps, a recovery copy every 45 s, offered after a crash |
| Interface | Panels, chat, updater, English and Turkish; everything runs through `Action` |
| AI | 22 MCP tools that share `Session::edit` with the interface, live in the open window |
| Tests | Geometry, core, export, render, interface, updater and a real `polyonga mcp` process |

The base is good: crates only depend downwards, edits are atomic, and evaluated meshes are cached. No rewrite is needed.

### Baseline

Measured on 2026-12-28 with a Ryzen 5 5600 and an RTX 3060 Ti, debug build:

| Check | Result |
|---|---|
| Tests | 103 passed, 1 ignored because it changes the clipboard |
| Clippy, formatting | No warnings, no differences |
| `tools/list` answer | 12,947 characters |
| `get_catalog` answer | 4,968 characters, 30 numbers with float noise such as 0.4000000059604645, `cylinder` twice and no `cone` |

Speed with 1 million triangles was measured in Phase 8, see there. One object holds up to 200,000 faces.

## 2. Problems found

### Phase 1 bugs

| Bug | Cause | Evidence |
|---|---|---|
| Uneven bevel | `bevel()` chamfers the result again with 30 % of the width, instead of building one arc | Reproduced: strips across one edge are 0.060, 0.127, 0.060, 0.216, 0.060, 0.127, 0.060 wide; they should be equal. 96 of 764 triangles are degenerate and 8 are flipped |
| `rounds: 5` equals 3 | `Modifier::apply` clamps to 3 without a message; the interface only offers 1 to 3 | Reproduced: identical meshes for 3 and 5 |
| Broken corners on curved extrudes | Each round chamfers the slivers of the last one; one short edge limits the width of the whole mesh; concave corners fold over | Reproduced with 40-point outlines (own test outlines, not the original file). Wavy outline: 109 degenerate and 55 flipped triangles, 150 folded edges. Rounded rectangle: 41 degenerate triangles. A plain ellipse is fine |
| `old update: ... (os error 32)` | The installer starts the new version while it still runs from `%TEMP%\polyonga-update`, and `clean_up` deletes that folder at once | Found by reading `installer.iss` and `updater/mod.rs`; not reproduced yet |

### Other weak spots

- **Recovery:** a failed copy is marked as saved, so it is not tried again until the next edit. A restored project forgets its file path. There is only one copy.
- **Mesh checks:** `validate` only checks indices. `open_edge_count` can miss edges shared by four faces, because opposite directions cancel out.
- **Editing was destructive (solved in 2b):** Tab baked the shape and its modifiers. Modifiers added to a mesh were baked again at the next edit.
- **Undo:** limited to 200 steps, and each mesh edit keeps a full copy of that mesh. Every edit also compares the whole project.
- **Speed:** picking tests every triangle, and point picking repeats that for each candidate. An object stops at 200,000 faces.
- **Shading:** flat only, in the shader and in GLB.
- **Interface and MCP differ (solved in Phase 7):** redo, drop to ground, flip, saving parts and importing kits have no MCP tool.
- **Style:** panels and cards have 1 px edge lines, which the project rules exclude.

## 3. Gaps to the goal

| Need | Missing |
|---|---|
| Model | Edge and vertex tools, bridge, fill, knife, soft selection, smooth subdivision, blend, decimate, sculpt, align, measure |
| Color | Opacity, UVs, textures, painting, baking, lighting presets, turntable |
| Rig | Everything: skeleton, weights, IK, poses |
| Animate | Everything: timeline, clips, easing, onion skin |
| Export | Skins, clips, textures, LODs, collision meshes, engine presets, GLB import |
| Ease | Workspaces, command search, tour, example projects |

## 4. Architecture

### Mesh pipeline

```
shape -> modifiers -> edit layer -> shading -> UV -> skin -> pose -> view / export
```

Each stage is optional and cached by its input. Shapes and modifiers stay editable until the user edits single points; then the source shape is kept so that **Back to shape** works.

UVs, painted weights and painted textures belong to a certain topology. When an earlier stage changes it, they are carried over from the nearest surface, with a notice. This is the hardest part of the plan, see Risks.

### Crates

| Crate | Additions |
|---|---|
| `geometry` | `bevel/`, `check`, `subdivision`, `edit/` (one file per tool), `blend`, `decimate`, `sculpt`, `bvh`, `uv`, `normals` |
| `core` | `migrate`, `history`, `commands`, `material`, `texture`, `rig`, `pose`, `clip` |
| `render` | Smooth normals, textures, transparency, skinning, lighting presets |
| `export` | `glb/` split into mesh, material, skin and animation; `glb_import`, `lod`, `collision` |
| `ai` | Tools grouped by workspace |
| `app` | `workspaces/`, `command_search`, `timeline/`, `tour` |

No new crate until one is needed. Files that are at the limit (`renderer.rs`, `edit.rs`, `document.rs`, `widgets.rs`, `actions.rs`) are split when their phase touches them.

### One command list

A table in `app::commands` gives every command an id, texts and search words in both languages, when it applies, its shortcut and its MCP tool. Menus, shortcuts, tool buttons and the search box read it. A test fails when a command has neither an MCP tool nor a written reason for the exception.

### File format

- Version 2 comes with Phase 1. `migrate` upgrades old JSON step by step; new fields always have defaults.
- **Same look:** all bevels of version 1 are marked `classic` and keep the old algorithm, also those with one round, because the new width limits can differ there too. The inspector offers **Use the new method**. New bevels use the new one.
- Part kits have no version yet. They get one, and kits without it count as version 1. One built-in kit file (furniture) uses rounded bevels.
- A set of 1.x projects is stored as test files; their meshes must stay identical.
- Textures would make JSON large. Phase 3 adds a binary container (JSON plus data blocks, like GLB); JSON projects still open.
- Older versions of Polyonga already refuse newer files with a clear message.

### Undo

No step limit. Snapshots share unchanged data; strokes store only what changed. Above a memory budget, old steps move to a temporary file.

## 5. Phases

Sizes compare phases with each other: S, M, L, XL.

### Phase 1: Solid base (M)

- New bevel: one pass, equal arc strips, clean corner patches, width limited per edge instead of per mesh, up to 8 rounds.
- `check_mesh`: holes, flipped faces, degenerate triangles and edges with more than two faces; in the inspector and as an MCP tool, with a repair for simple cases.
- Updater: delete on a background thread with retries; log only when it finally fails.
- Recovery: retry after errors, remember the path, keep several timed copies, write in the background.
- File format 2 with migration, and undo without a step limit.
- MCP: rounded numbers and a cone label in `get_catalog`; triangle counts from `add_objects` and `export_model`.

Done when:

- [x] Strips across a box edge differ by less than 1 %, for 1 to 8 rounds
- [x] Both reported cases and all test outlines: closed, no degenerate, flipped or folded triangles
- [x] Every 1.x test project gives the same mesh as before
- [x] A locked update file is removed later and leaves no error in the log
- [x] A killed process loses at most 45 s of work and comes back with its path
- [x] The mesh check finds each kind of planted defect and accepts every shape
- [x] A real MCP session returns clean numbers, a cone and triangle counts

### Phase 2: Modeling (XL)

Four parts, each with its own approval:

- **2a Look and workspaces (done):** workspace bar, command search, flat or smooth per object, sharp edges by angle in view and export, `rounded_box`.
- **2b Editing (done):** extrude and bevel for edges and faces, inset for faces, corner cut for points; loop cut, bridge, fill, merge, knife, soft selection; modifiers stay live above an edited mesh; BVH for picking.
- **2c Precision (done):** snapping to points, edges and faces; symmetry, align, distribute, measurements.
- **2d Organic (done):** smooth subdivision, soft seams, simplify, sculpt brushes with symmetry, even surfaces; `sculpt` as the 24th MCP tool.

Done when:

- [x] Each tool keeps a closed mesh closed, in tests over every shape
- [x] Decimate reaches the target within 2 % where the shape allows it
- [ ] Smooth normals look the same in Polyonga and in a second program
- [ ] Picking and brushes stay below 16 ms on 200,000 triangles (brushes: 4 to 7 ms, longest 9.5; picking points: 15.5, but single frames take longer)
- [x] Every tool works by mouse alone, in search in both languages, and through MCP

### Phase 3: Color and look (L)

- **3a Materials and light (done):** opacity as a new swatch value, ready-made surfaces, lighting presets, turntable as animated PNG; `save_picture` as the 25th MCP tool.
- **3b UVs and textures (done):** automatic UVs for every shape, computed again when it changes; a view of the flat surface that shows stretching; checker and PNG textures in the view, in projects (binary container) and in GLB; `unwrap` and `set_texture` as MCP tools 26 and 27. Not possible yet: moving pieces by hand, textures in OBJ files and in parts.
- **3c Painting (done):** brush, fill, smooth and erase directly on the model with symmetry; paint keeps its place while points move and is carried over when faces change; undo keeps only changed parts of the picture; file format 3 for painted projects; `paint` as the 28th MCP tool. Not possible yet: painting in the flat view, layers.
- **3c Baking (done):** colors, textures and paint of several objects in one picture, with ray-traced corner shadows; runs in the background with progress and cancel; `bake` as the 29th MCP tool. 60 shapes take 1.5 s at 1024 and 5.8 s at 2048 pixels in a release build. Not possible yet: normal maps, metal and roughness in the picture.
- Textures as an option of a material.
- Automatic UVs: cut by angle, flatten, pack; a simple view that shows stretching.
- Painting on the model; baking colors and ambient occlusion into one texture.

Done when:

- [x] No overlapping UV islands on any shape
- [x] A baked model with one texture looks like the original in a comparison picture
- [x] Projects without textures are saved and drawn as before

### Phase 4: Rig (L)

- **4a Skeleton and poses (done):** a third workspace; templates fitted to the outline of the model; bones can be moved, added, deleted, renamed and mirrored; automatic weights measured through the inside of the shape; parts that follow one bone; rings and two-bone IK; exports and pictures use the pose; file format 4 for projects with a skeleton; `rig` as the 30th MCP tool. With 26,000 points, weights take 66 ms and one step of a pose 8 ms in a development build. Not possible yet: bones in GLB files (Phase 6), skeletons in parts of your own.
- **4b Weights and pose library (done):** a brush that adds, removes and smooths weights over all parts of a model, also in a pose and on both sides at once; the weights of a bone as colors; weights that are carried over when faces change; poses that are saved, mirrored, renamed and taken again; file format 5 for projects that use them; poses in `rig` and `paint_weights` as the 31st MCP tool. With 31,000 points, one step of a stroke takes 1.5 ms, with 97,000 points 3 to 4 ms (release build). Not possible yet: poses for another model, weights of a single point as a number.
- Templates (humanoid, four legs, simple), placed by dragging markers.
- Bone editing, automatic weights, weight painting, mirroring, two-bone IK, pose library.
- Separate parts, such as a robot arm, can follow one bone without weights.

Done when:

- [x] Weights sum to 1 with at most 4 bones per point, also after painting and mirroring
- [x] The built-in character is rigged with one click and marker corrections
- [x] IK reaches its target or stretches straight towards it, without flipping

### Phase 5: Animation (L)

- **5a Clips and timeline (done):** a fourth workspace; named clips with length, frame rate and repeat; keys per bone that are added, moved, copied and deleted; poses that become keys at once; five easings; saved poses as keys; playback that leaves the project and undo alone; file format 6 for projects with clips; `animate` as the 32nd MCP tool, which can return a picture of a frame. With 50,000 triangles, one frame takes 3.3 ms on the processor (release build), so bending stays there. Not possible yet: clips in GLB files and pictures (Phase 6), feet that stay on the ground.
- **5b Starters and checks (done):** idle, walk, run and jump as normal clips that are computed for the size of a person and keep the lower foot on the ground at their keys; the poses of the keys before and after the current frame as faint copies; a check that names the bone that jumps where a clip repeats, and a command that joins the end to the start; clips in a mirror; all of it in `animate`, except for the faint copies. Not possible yet: ready movements for animals.

Done when:

- [x] Starters loop without a visible jump; the loop check measures it
- [x] Clips survive saving, undo and export
- [x] Playback stays at 60 fps with a rigged model of 50,000 triangles

### Phase 6: Game export (L)

- **6a Skeletons and clips in GLB (done):** bones as nodes in meters, up to four weights per point, every clip as an animation; curves are measured at every frame and reduced to the keys they need, with less than 0.05 degrees and 0.1 mm of error per bone; every clip sets the same bones, so nothing stays behind from the one before; a choice in the menu and in `export_model` that writes the current pose instead. The Khronos validator finds no errors, and Blender 5.2 shows the same poses within 0.8 mm. Parts of a model keep their names, but not their groups. Not possible yet: telling games which clips repeat.
- **6b Game engines (done):** a window for GLB files with a preview of everything in them; one merged mesh with colors as materials (one per model with a skeleton); up to three further files with half of the triangles each, because no format for several versions in one file works in all engines; box and convex collision shapes with at most 64 corners, for the whole model or for each part, invisible in programs that do not know them; origin, scale and names for Unity, Unreal and Godot, where Godot also learns which clips repeat; the same choices in `export_model`. The Khronos validator finds no errors, and Blender 5.2 shows the right sizes. Unity 6000.7 with glTFast 6.22 shows the same sizes and colors, plays the clips within 0.6 mm, and accepts all hulls as convex colliders; it repeats every clip. Not tried in Unreal and Godot yet. Versions for far away lose small boxes when there are few triangles to begin with.
- **6c Import (done):** GLB files with shapes, groups, colors, PNG textures on their own layout, skeletons, weights and clips, through the menu, by dropping them on the window and in `import_model`; flat pairs of triangles become faces with four corners again; a message and `notes` in the answer name what was left out. No new packages. Our own files come back with the same shapes, colors, layouts, bones and clips, with movements within 2 mm. Files from Blender 5.2 with turned and scaled skeletons match within 0.8 mm at whole frames and 2.7 mm between them. Thousands of damaged files end in a model or an error, never in a crash. Not possible yet: normal and metal maps, vertex colors, shape keys, movements without a skeleton, compressed files, sparse numbers and `.gltf` with separate files. Normals are approximated on objects that are smooth around sharp corners, clips get many keys, and textures always repeat.
- **6d FBX export (done):** binary files of version 7.4 with everything that GLB files hold, from a writer of our own without new packages; the same window, engine settings and choices in `export_model`. Both readers of Blender 5.2 show the right sizes and the clips within 0.8 mm; the newer one ignores opacity and metal in files that Blender did not write itself. Unity 6000.7 with URP shows the same sizes, sides, colors, weights and shape keys, and plays the clips within 0.1 % of the size without its own compression; it drops metal, and shows only pictures next to the file, which is why they are saved there, too. Not tried in Unreal and Godot yet. 
- **6e FBX import (done):** binary files from version 7.0 on, with shapes, colors, PNG and JPEG textures, skeletons, weights and clips. Our own files come back the same, with movements within 3 mm. One scene, saved by Blender 5.2 as GLB and as FBX in five ways (units, axes, triangles), matches within 0.1 mm at rest and in its clips; `foreign_fbx.py` makes these files. Files of Maya, 3ds Max and Mixamo were not tried yet. See section 7 for what is left out.

Done when:

- [x] The Khronos glTF validator reports no errors
- [x] Files open correctly in a second program, with skins and clips
- [x] GLB export, import and export again keeps meshes, skins and clips

### Phase 7: AI and MCP (M)

- **Pictures (done):** `render_preview` shows four sides on one sheet, or up to nine that the AI names. Each picture is as close as the model allows, and a soft light from the camera shows the sides away from the sun. `yaw` and `pitch` still give one picture.
- **Short definitions (done):** the list of tools has 12,888 characters with 33 tools, instead of 31,900 characters without the names and hints of 32 tools before this phase. Steps and strokes are shown as an example, and rare fields only by their name; `get_catalog` with the name of a tool as `topic` returns the full schema and the explanation. The catalog has 3,887 characters.
- **Limits (done):** settings of shapes and modifiers, mesh operations and all other numbers of the tools are compared with their range first. The answer names the place, the range and the value, and nothing changes. The program itself still opens files with such values and cuts them off. Widths of bevels that leave no room still get smaller without a word.
- **Missing tools (done):** `undo` can redo, `arrange_objects` can flip and drop to the ground, `import_model` takes kits of parts, and `save_part` is the 33rd MCP tool. An open window shows new parts at once.

Done when:

- [x] The parity test has no open exceptions
- [x] `tools/list` and `get_catalog` are smaller than the baseline above
- [x] A real `polyonga mcp` session builds, checks and exports a model

### Phase 8: Finish (M)

- **Tour (done):** five steps at the first start, from looking around to exporting. A step ends when the user did it. The View menu starts it again.
- **Examples (done):** a village of parts, a lantern of shapes and a walking person, in the empty project, the File menu, the search and `open_project`. They are described in `assets/examples.json` and built when they are opened.
- **Guides (done):** first steps and large projects, in both languages; the README names colors, skeletons and movement.
- **Speed (done):** states of a project share their meshes instead of copying them, objects are found without going through the whole list, boxes around objects are kept, the pointer only searches meshes whose box it hits, and the list of objects only makes the lines in sight. Large meshes are prepared on several threads. The graphics card draws shadows only again when they change and leaves out objects that are out of sight. Selections with more than 100,000 edges show boxes.
- **Test sheet (done):** `docs/testing.md` for the test with new users.

Time that the processor needs for one picture in milliseconds, before and after, with 1 million triangles at 1920 x 1080. Middle of 10 to 30 pictures, or a single one for what happens once. 60 pictures per second leave 16.7 ms:

| Action | 5 objects | 1000 objects | 4000 objects |
|---|---|---|---|
| Turning the view | 1.8 → 0.6 | 3.3 → 2.1 | 7.4 → 4.1 |
| Moving the pointer | 0.6 → 0.6 | 4.1 → 1.5 | 20 → 4.5 |
| Moving one object | 20 → 1.4 | 8.6 → 2.6 | 81 → 7.4 |
| Turning with everything selected | 4.7 → 1.1 | 64 → 3.7 | 361 → 9.2 |
| Moving everything | 183 → 2.2 | 117 → 6.3 | 373 → 15 |
| Object list, everything selected | 3.0 → 0.8 | 51 → 2.7 | 328 → 9.7 |
| Once: first picture | 225 → 47 | 255 → 62 | 272 → 98 |
| Once: first look under the pointer | 421 → 95 | 346 → 1.6 | 391 → 5.4 |
| Once: selecting everything | 159 → 51 | 238 → 37 | 513 → 42 |

Measured on 2026-12-30 with a Ryzen 5 5600 and an RTX 3060 Ti, which is the upper middle class. The graphics card works beside the processor and needs 1.2 to 2.4 ms for the scene, about half as long as before while only the view turns. With only two cores of the same processor, everything that goes on takes up to 18 ms (moving 4000 objects at once) and the first moments up to 135 ms. A slower graphics card was not at hand. Repeated runs differ by up to about a third.
Done when:

- [x] 1 million triangles are measured on a mid-range PC, and the result is reported even if it is below 60 fps
- [ ] People who never used it export a model within 10 minutes; this needs real testers, see `docs/testing.md`

### After Phase 8: Tidy window

- The settings on the right have a fixed place and no longer cover the model; what the mouse does stands in a line at the bottom.
- Tools have names, mesh tools have icons and are grouped, and only **Export** is a solid green button.
- Parts and shapes share the tab **Add** with one search. Values between two limits have sliders, and rarely used settings are in **Advanced**.
- One **Menu** button holds File, Edit and View. **Duplicate** and **Delete** are also next to the name of the selection.
- All standard colors are in sight, and small windows keep the names of the tools and the sliders.
- Nothing was removed; shortcuts, files and MCP tools are the same.

## 6. Risks

| Risk | Answer |
|---|---|
| Topology changes break UVs, weights and painting | Carry over from the nearest surface, warn, keep the old state in undo; prototype it early in Phase 3 |
| New bevel changes old models | `classic` marking, stored test projects |
| Bevel on concave or very thin shapes | Limit per edge, mesh check as a test, fall back to fewer rounds with a notice |
| Phase 2 is too large | Four parts with their own approval |
| 1 million triangles at 60 fps | BVH and partial uploads; measured in Phase 8. Indexed GPU meshes were not needed |
| Automatic weights are poor for unusual shapes | Rigid parts and weight painting as a way out |
| MCP grows and costs more tokens | Tools grouped by task, measured size in a test |
| FBX is closed and complex | GLB stays the main format; files that cannot be read go through Blender |

## 7. Dependencies

Phases 1 and 2 needed no new packages, and neither did the GLB reader of Phase 6. Three small ones in pure Rust came later, each approved on its own:

| Package | License | For |
|---|---|---|
| `zune-jpeg` | MIT, Apache-2.0 or Zlib | Opening JPEG pictures |
| `skrifa` | MIT or Apache-2.0 | Outlines of letters for 3D text |
| `flate2` | MIT or Apache-2.0 | Packed lists in FBX files; pictures already used it |

FBX files are read by our own code, which turns them into the form of a GLB file and leaves the rest to that reader. This needs no C compiler and no closed SDK. Not read: files written as text and changes of the form (shape keys).

## 8. Decisions

1. **Old bevels** keep their exact look; the inspector offers an upgrade button.
2. **Small MCP fixes** (number rounding, cone label, triangle counts) move from Phase 7 to Phase 1.
3. **Phase 2** is delivered in four parts, each with its own approval.
