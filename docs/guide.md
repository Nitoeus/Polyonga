# Polyonga guide

**English** · [Türkçe](guide.tr.md) · [Back to the README](../README.md)

## First steps

At the first start, a **tour** of five steps shows how to look around, add a part, move it, color it and export it. Each step ends by itself once you did it. **Skip tour** closes it, and **Take the tour** in the View menu brings it back.

Three **examples** wait in an empty project and in the File menu. They open as new projects, so you can change everything in them.

| Example | Shows |
|---|---|
| Village | A scene of ready-made parts |
| Lantern | Shapes, modifiers, a cut-out, glass and light |
| Walking person | A skeleton with three movements, in the workspace **Animation** |

## The window

- **Left:** the tabs **Add**, **Scene** and **AI**. **Add** holds the shapes and all parts, sorted into groups, with one search for everything.
- **Middle:** the 3D view, with the tools above and the colors below.
- **Right:** the settings of what is selected. The panel keeps its place, so it never covers the model. Its groups fold; **Advanced** holds what only a few models need, such as the scale. The button next to the name hides the panel.
- **Top:** the **Menu** with File, Edit and View, undo and redo, and the switch between the workspaces **Model**, **Color**, **Skeleton** and **Animation**. It changes the panels and the tools; the model and the view stay as they are.
- **Above the selection:** duplicate, drop to ground, focus and delete. Duplicate and delete are next to the name in the panel as well.
- **Bottom line:** what the mouse does right now, and how many objects there are and are selected.

View, **Controls** lists the mouse and all keys.

| Key | |
|---|---|
| Q W E R B | Select, move, rotate, scale, paint |
| M | Measure |
| Ctrl + K | Search |
| F | Focus on the selection |
| 1, 3, 7 | Front, right and top view |
| 5 | Perspective on or off |
| Arrows, Page Up, Page Down | Move the selection by one grid step; with nothing selected, move the view |
| Right button + W A S D, Q E | Fly through the scene, down and up; Shift is faster |
| C | Measured cut |
| H | Cut a hole |
| G | Slide edges, while editing edges |
| S | Show only the selection, and everything again |
| Y | Scatter copies on a surface |
| P | Place copies along a line |
| . , U | Grow or shrink the selection, or take the whole piece, while editing |
| [ and ] | Smaller or larger paint brush |
| Tab | Edit points, edges and faces |
| Ctrl + C, X, V, D | Copy, cut, paste, duplicate |
| Ctrl + Shift + D | Linked copy |
| Ctrl + R | Repeat the last copy |
| Ctrl + Shift + C, V | Copy a look, paste it |
| Number while dragging | Exact amount |
| Ctrl + G, Ctrl + Shift + G | Group, ungroup |
| Delete | Delete |
| Esc | Leave the current mode, or select nothing |

A **right click** in the view opens a menu that fits to what is below the pointer: an object, a point, an edge, a face or empty space. Dragging with the right button still turns the view.

**Search** in the top bar finds shapes, modifiers, parts, palettes and commands by their English or Turkish names and by similar words. Arrows choose, Enter runs. What cannot run yet tells what is missing.

## Building

Click a part or a shape on the left, then click where it should go. It rests on whatever is below the pointer. R turns it, Shift + click places several, Esc cancels.

Drag an object to slide it over the ground, or drag the arrows, rings and handles of the tool. Moves snap to the grid; hold Ctrl to switch that off for a moment.

**Type a number while you drag** for an exact amount: 1.25 moves by 1.25 m, 45 turns by 45°, 2 makes it twice as large. It counts in the direction you are dragging, and a minus turns it around. Enter or letting go keeps it, Esc puts everything back. This also works for points and for the arrow after a tool.

The menu next to the **magnet button** sets the size of the steps and what else to snap to: **points**, **edges** and **surfaces**. While you drag, an orange ring marks the target below the pointer. An object held near a corner lands with that corner on the target, otherwise with the middle of its bottom; on a surface it stands on top.

A click selects the whole group, a double click reaches the object inside. Shift + click and dragging a box select several.

**Align** in the panel on the right appears when several things are selected. It lines them up at one side or the middle, and **Spread** makes the gaps between them equal. It works on objects and on points.

**Size** in the panel shows the real size in meters; type another one to change it. The **measure tool (M)** shows the distance between two clicked places, and the angle after a third click. Esc clears it. Measurements are not saved.

**Show only this (S)** hides everything except the selection, so that you can work without other things in the way. S again, or the bar above the view, brings the rest back. The project stays as it is.

### Reference pictures

**Reference picture** in the View menu shows a drawing or a photo behind the model, one each from the front, the side and the top. Dropping a picture on the window while nothing is selected does the same.

- Type its height in meters, drag it to its place in the view and lock it. **See-through** and **In front of the model** help while tracing.
- PNG and JPEG files work. The pictures are saved in the project, but are never exported.

### Linked copies

**Linked copy (Ctrl + Shift + D)** makes a copy that changes together with the original: edit one window of a house, and all windows change.

- Place, turn, size and colors stay their own. When the faces change, new faces take the colors of the one you edited.
- **Select all** in the panel finds all copies, **Break the link** lets one go its own way.
- Models with a skeleton cannot have linked copies.

### Rows and stairs

**Repeat copy (Ctrl + R)** makes one more copy with the same step as the last one: duplicate a stair with Ctrl + D, move the copy to its place, then press Ctrl + R for each further one. Turns and sizes are repeated too, so a turned copy leads around a circle.

### Along a line

**Place along a line (P)** puts copies of the selection along a line, such as a fence, a road, rails or lamps. Click each place that the line goes through; the first copies appear with the second click.

- **Distance** starts so that the pieces touch. Larger ones leave gaps.
- **Turn with the line** and **Curves instead of corners** set how the pieces follow. R turns each of them by 90°.
- Backspace takes the last click back, and Ctrl + Z the last change of the line or its settings; Ctrl + Y brings it back. **Apply**, Enter or Esc keeps the copies, **Cancel** takes them away.
- The copies are linked and stand in one group. **Edit line** in the panel (or P with the row selected) changes the line at any time: drag a point, drag a small point in between to add one, or press Delete on a point to remove it. Copies that you moved one by one go back to the line then.

### Scattering

**Scatter on a surface (Y)** spreads copies of the selection, such as trees or stones, over a side that you click. The panel sets their number, how much their size differs, and whether they turn or lean with the slope; **Spread again** mixes them anew. **Apply** or Esc keeps them, **Cancel** takes them away. The copies are linked, stand in one group and cover one side at a time.

## Shapes

**3D text** writes words with real depth. Text, font, height and depth can be changed at any time, also after coloring and with modifiers. The list has strong fonts of Windows; **From a file…** opens any `.ttf` or `.otf`. Up to 200 letters and several lines fit. Projects keep the letters, so they look the same without the font. Pairs of letters are not moved closer together.

Every shape keeps its settings, such as the number of sides of a cylinder. **Draw a shape** opens a drawing area: click to add points, drag to move them, right-click to remove them. The outline is then pulled out or turned around an axis.

**Look** makes a shape flat or smooth. Smooth shapes look round without more triangles; edges that bend more than the angle below stay sharp. Pictures, GLB and OBJ keep the look; STL has none. The rounded box starts smooth, everything else flat.

**Copy look (Ctrl + Shift + C)** remembers the colors and edges of a shape, and **Paste look (Ctrl + Shift + V)** gives them to all selected shapes. The right-click menu can also paste the modifiers, which then replace those of the shape. Pictures and painting are not copied.

**Modifiers** change a shape without losing its settings and work from top to bottom:

| Modifier | |
|---|---|
| Bevel | Cuts sharp edges or rounds them, in up to 8 steps |
| Mirror | Adds a mirrored copy |
| Repeat, Repeat in a circle | Adds copies in a row or around an axis |
| Taper, Twist, Bend | Deform from bottom to top |
| Irregular | Moves points a little for a hand-made look |
| Subdivide | Splits every face. **Smooth** also rounds the shape; edges above the angle stay sharp |
| Simplify | Keeps only a part of the triangles and tells how many are left. Color borders can stay where they are |

Projects from version 1.2 and older keep their bevels as they were. **Use the new method** below such a bevel gives it even strips.

To **combine shapes**, select the one that should change first, then the others, and choose join, cut out or overlap only on the right. The others move below the first one in the scene and can still be changed. With a **blend** above 0 the shapes flow into each other over that length; sharp edges become a little rounder then, and the shapes have to be closed.

### Doors and windows

**Cut a hole (H)** opens a door, a window, or a round or arched hole in a side that you click. Before the click, the view shows its size and the distances to the edges of the wall; red means that it does not fit. Shift cuts several, Ctrl places without snapping, Esc cancels.

- **Fixed height above the ground** keeps holes at one height; otherwise they follow the mouse.
- **Not through** makes a niche with the depth you type.
- The hole is an object below the wall in the scene: move it, change its size, or delete it to close the wall.
- Shapes with open edges can get a faulty hole; the panel warns about it.
- Only the hole is made. Ready-made doors and windows are among the parts.

## Free editing

Tab makes the points, edges and faces of a shape editable. Its modifiers and cut-out shapes keep working on top of what you change. **Back to shape** brings the settings of the shape back and drops the edits; **Apply all** makes the result of the modifiers part of the mesh.

Choose points, edges or faces with 1, 2 and 3. The panel on the right then shows the tools for them, each with a picture, a sentence and its key; **More tools** holds the rest. After a tool, drag the arrow in the view to change the amount, or type it above the tools; for a bevel, the mouse wheel over the arrow changes the rounds. W brings back the arrows that move the selection.

| Tool | |
|---|---|
| Extrude (X), inset (I) | Pull faces out or shrink them, each alone or together. Open edges can be extruded too |
| Bevel (V) | Rounds edges or the border of faces; on points it cuts the corner |
| Loop cut | Cuts all around, starting at one edge |
| Slide edges (G) | Moves the selected edges over the faces beside them, with one arrow or in percent. Works where the faces on both sides have four corners |
| Measured cut (C) | Straight cuts at a distance in meters: choose the direction, the side to measure from and the number of cuts. A click on the model places the cut as well, and **Divide evenly** makes equal pieces. Enter cuts, Esc cancels |
| Knife (K) | Click from one side of a face to another, across as many faces as you like. Enter cuts, Delete takes the last point back, Esc cancels. Only the faces you see are cut |
| Connect (J) | Splits a face between two of its points |
| Bridge | Joins two rows of open edges, or makes a tunnel between two faces |
| Fill hole | Closes the holes at the selected edges, or all of them |
| Keep sharp | Marked edges stay sharp on smooth objects, also in GLB. A second click takes the mark away |
| Select loop (L) | Adds the edges that continue the selected one |
| Grow (.), shrink (,), whole piece (U) | Change the selection step by step, or take everything that hangs together. **Same color, direction** and **size** find similar faces |
| Soft selection (O) | Nearby points move along, less the farther away they are |
| Symmetry X, Y, Z | Repeats every change on the other side of the dashed line, except the knife. Red points have no counterpart and stay as they are |
| Copy one half to the other | Makes both sides equal again. The half with the selection stays |

The white dot in the middle of the arrows moves points freely, for example onto another point.

## Sculpting

**Sculpt** at the bottom of the panel shapes an object with brushes. The settings of the shape and its modifiers become part of the mesh; undo brings them back. Every stroke is one undo step.

| Brush | |
|---|---|
| Inflate | Pushes the surface out, or in with Ctrl |
| Flatten | Levels bumps |
| Smooth out | Relaxes the surface. Shift does this with every brush |
| Pinch | Pulls the surface together for creases, or apart with Ctrl |
| Grab | Pulls a part of the surface along with the mouse |

The ring shows the size of the brush, and symmetry repeats it on the other side. Brushes only move points and never add any, so a shape with few faces first needs **Make the surface even**. It covers a closed shape with faces of the chosen size; sharp edges become a little rounder.

## Shape keys

Shape keys, also called blend shapes, are other forms of one shape: a smile, closed eyes, or a dented can. They are in the last but one section on the right.

1. Press **Add a shape key**. The points can be edited at once, and a bar at the top shows which form you are changing.
2. Move points, or use the brushes. Only this form changes; the normal shape stays as it was.
3. Press **Form is done**. The slider of the form now mixes it in, and several forms add up.

- The pencil edits a form again, and the symmetry button makes the same form for the other side when its name has a side, such as `smileLeft`.
- Cuts and other changes of the faces are kept in all forms.
- In the **Animation** workspace, each form has a slider that sets its value in the current frame. Without a skeleton, **Animate the shape keys** starts a clip.
- Parts of one model whose forms have the same name move together.
- GLB and FBX files contain them; game engines show them as blend shapes or morph targets.

## Model check

The panel on the right tells whether the selected model has holes, flipped faces, faces without area or edges with more than two faces. Game engines and 3D printers have trouble with those. **Show** marks them in the view, and **Repair** fixes everything except edges with too many faces. A shape whose problem comes from its settings or modifiers becomes a free model then.

## Colors

The Color workspace shows all colors and the ready-made palettes on the left, and three ways to color a model on the right:

- **Color a part**: the part you click gets one color. The settings of the selected color are below.
- **Paint with a brush**: you draw on the model by hand, see [Painting](#painting).
- **Cover with a picture**: you put a PNG or JPEG file on the surface, see [UVs and textures](#uvs-and-textures).

Colors can also be used while modeling:

The colors below the view belong to the project. When there are more than fit, an arrow shows the rest. A click colors the selection; in a group, double-click the piece to color first. With the paint tool, a click or a drag colors what is below the pointer, and Alt + click picks a color up. The pen changes a color everywhere it is used; metal, roughness and glow are part of it. The palette button replaces all standard colors at once.

**Matte, Metal, Glass** and **Glowing** are ready-made surfaces for the selected color; **Opacity** and the sliders below change them further. A surface belongs to its color, so every object with that color changes too. Where several see-through surfaces of one object lie behind each other, only the nearest outer and inner ones are sure to look right.

**Daylight, Studio, Sunset** and **Night** above the view, or in the menu View, change the lighting of the view and of pictures. Exported models do not contain it.

### UVs and textures

A picture needs to know which place of the surface gets which place of the picture. Polyonga works this out by itself: select one or more shapes, click **Cover with a picture** on the right and choose a PNG or JPEG file. **Unwrap automatically** shows the surface laid flat next to the model; **Model** and **Model + UV** above the view hide and show it.

- Green pieces keep their form, red ones are stretched. A smaller **Cut above °** makes more pieces with less stretching. Pieces never overlap, except where a single face crosses itself.
- **Checker** shows how even the surface is. **Choose a picture…** puts a picture on it; dropping the file on the window does the same. Pictures can have up to 4096 pixels on each side.
- **Repeat** tiles the picture. Where it is see-through, the color of the shape shows.
- The UVs follow the shape and its modifiers. A picture that was painted for one layout moves when the shape changes a lot.
- Pieces cannot be moved by hand yet.

### Painting

Click **Paint with a brush** in the Color workspace, and then the part you want to paint if several could be meant. The shape is unwrapped if needed and gets a picture of 1024 × 1024 pixels. Every stroke is one undo step.

| Tool | |
|---|---|
| Brush | Paints with the chosen color |
| Fill | Colors the clicked piece of the surface; Shift colors the whole shape |
| Smooth | Blurs the paint |
| Erase | Brings the color of the shape back |

- The panel shows what a stroke looks like. The keys `[` and `]` change the size; on a keyboard without them, the two keys to the right of P do it.
- The colors you used last are offered again. Alt picks up the color below the pointer, a click in the palette takes that one. The right mouse button turns the view, and symmetry repeats strokes on the other side.
- A picture you chose yourself is copied first, so the original stays as it was.
- Paint stays in its place when points move, for example while sculpting. When the shape gets other faces, the paint moves to the closest places and Polyonga says so. Undoing that change brings the exact paint back. Large changes can smear it.
- Projects with paint do not open in older versions.

### Baking

**Bake into one picture…** under **Cover with a picture** makes one new object out of the selection, with all colors, textures and paint in a single picture. This suits game engines. The originals are only hidden, and one undo brings everything back.

- **Size of the picture**: 512, 1024 or 2048 pixels. The panel estimates how many pixels a meter gets; bake fewer objects at once for finer pictures.
- **Shadows in corners** darken places where surfaces are close to each other. *Strength* sets how dark they are, *Distance* how far they reach.
- It works in the background. **Cancel** or Esc stops it; if the project changes meanwhile, it has to start again.
- Metal, roughness, glow and glass stay properties of the faces, so a GLB file can still have several materials.
- The new object does not follow later changes to the originals. Lines between two colors can look slightly softer.
- Projects with a baked object do not open in older versions.

## Skeleton and poses

In the **Skeleton** workspace a model gets bones, so that it can be posed. The model should look toward the front view (1).

1. Select the model, choose **Person**, **Four legs** or **Chain**, and press **Fit skeleton**. Several selected objects become one group.
2. Under **Joints**, drag the dots to where the joints are. *Symmetry* moves the other side along. A dot goes to the middle of the shape below it; with Ctrl it keeps its depth.
3. Under **Pose**, drag a dot or turn the rings of a bone. A hand or a foot takes the whole arm or leg along. *Mirror the pose* repeats it on the other side.
4. Under **Weights**, paint how much each bone moves the surface, where a joint bends badly.

- **Add bone** continues the selected bone, for example for a tail or an ear. **Copy to the other side** repeats one side on the other.
- The points of the model find their bones on their own, at most four each. For stiff things such as armor or the parts of a robot, click the part and choose **One bone** under **Binding**.
- A part needs points where it should bend. When an elbow or a knee gets flat, add a loop cut there.
- Templates are made for common bodies. Correct the dots of unusual ones by hand, or start with a chain.
- Pictures, OBJ and STL show the pose. GLB files contain the bones and the model at rest; see **Export** for the choice.
- While you edit, sculpt or paint a part, the model stands without its pose. **Reset pose** takes it back for good.
- Projects with a skeleton do not open in older versions.

### Painting weights

Click a bone in the list or on the model. The brighter a place, the more this bone moves it.

- **Add** gives the bone more, **Remove** gives it less, and **Smooth** evens out all bones, which helps at sharp folds. While you drag, Ctrl does the opposite and Shift smooths. Alt and a click pick the bone below the pointer.
- *Symmetry* paints the other side with the bone there.
- You can paint in a pose. The model bends again when you release the button.
- Weights belong to the points of a part. Large faces give coarse results; subdivide them first.
- A painted part no longer follows moved joints or new bones until you paint them in. **Automatic weights** starts over for the whole model, **Automatic** under **Binding** for one part.

### Saved poses

Under **Pose**, type a name and press **Save pose**. Without a name the pose gets a number, and a known name replaces the pose.

- Click a pose to take it again. The small buttons take it mirrored or delete it. To rename a pose, take it, type another name and press **Rename**.
- **Swap left and right** mirrors the current pose.
- Poses belong to one skeleton in one project. They cannot be moved to another model yet.

## Animation

In the **Animation** workspace the bones of a model move. It needs a skeleton first.

1. Press **New clip** on the left. It is one second long, and its first frame holds the current pose.
2. Click a later frame on the timeline below the view, and pose the model there. The pose becomes a key.
3. Press Space to play.

For a person there are **Ready movements**: **Idle**, **Walk**, **Run** and **Jump**. They fit the size of the model and become normal clips, so every key can be changed.

| Key | |
|---|---|
| Space | Play or stop |
| Left, Right | One frame back or forward |
| Down, Up | Last or next key |
| Home, End | First or last frame |
| K | Add a key |
| Ctrl + C, V | Copy the selected keys, paste them at the current frame |
| Delete | Delete the selected keys |

- **Timeline:** every bone with keys has a line, and **All** stands for all of them. Drag keys to move them, drag a box to select several, and hold Ctrl or Shift to add more. Ctrl and the wheel zoom.
- **Way to the next key** on the right sets how the selected keys go on: smooth, even, speeding up, slowing down, or holding still.
- **Repeats** joins the end to the start: the last frame is the first one again. The line below tells whether the clip jumps there and which bone does. **Join the end to the start** removes the keys at the end that cause it.
- **Mirror the clip** swaps left and right in all keys.
- The button with two squares above the timeline shows the poses before and after the current frame, the earlier one in orange and the later one in blue. They hide while the clip plays.
- **Saved poses** below the clips become keys when you click them.
- The round button above the timeline decides whether poses become keys at once. Without it, press K to keep a pose; it is lost when the frame changes.
- Keys fit other models whose bones have the same names.
- Playing does not change the project and adds nothing to undo.
- GLB files contain all clips. Pictures show the pose of the **Skeleton** workspace.
- Feet are not held to the ground. Pose them again where they slide. Ready movements stay in place, so the game has to move the model forward.
- Projects with clips do not open in older versions.

## Parts of your own

Select something and choose Edit, **Save as part**. A part belongs to a kit with the name you give. Kits are single JSON files in `%APPDATA%\polyonga\kits`, so they can be shared; File, **Import part kit** adds one. Parts keep their colors, but not metal, glass, textures or skeletons.

## Files

- **Projects** end in `.polyonga`. They contain everything except your own kits. Projects are JSON text; those with pictures are binary files with the same text inside.
- **Add a model** puts the objects of a `.glb`, `.fbx` or `.obj` file or of another project into the open one. The limit is 200,000 faces. For OBJ, colors come from the `.mtl` file next to it; textures are ignored.
- **Drag files into the window** to open projects, add models, import kits or put a `.png` or `.jpg` picture on the selection.
- Projects with reference pictures, linked copies, 3D text, copies along a line or shape keys do not open in older versions.
- **Copy and paste** also works between two windows.

| Export | |
|---|---|
| GLB | Best for Unity, Unreal Engine, Godot and Blender; with colors, metal, glow, opacity, UVs, textures, skeletons and clips |
| FBX | For Unity, Unreal Engine, Maya, 3ds Max and Blender; holds the same as GLB, with the pictures inside the file, and for Unity also next to it. Roughness and metal are only close |
| OBJ | For older programs; the colors are in an `.mtl` file next to it, without textures |
| STL | For 3D printing, without colors. One meter in Polyonga is 1000 mm, so scale it in the slicer |
| Picture or sprites | PNG with a transparent background, from 1, 4, 8 or 16 directions side by side |
| Turntable | Animated PNG of the turning model with 24 pictures per second. Browsers play it; some programs only show the first picture |

### Adding GLB and FBX files

Shapes, groups, colors, PNG and JPEG textures with their places, skeletons, weights and clips come along. A message names what was left out.

- Shape keys come along, also their movements in clips.
- Pictures for bumps, metal and glow, colors of single points and movements without a skeleton are left out.
- An object with several pictures becomes several objects, one for each picture.
- Faces of GLB files with four corners come back when they are flat; everything else stays in triangles. FBX files keep all faces as they were.
- Objects that are smooth everywhere, also around sharp corners, can look slightly different.
- Clips have many keys, because bones of other programs are measured at every frame.
- Compressed files (Draco, meshopt) and `.gltf` files with separate parts cannot be read. Save them as one plain `.glb`.
- **FBX** files have to be binary, from version 2013 on. Those written as text cannot be read; save them again as binary. Pictures may be in the file or next to it. Roughness and metal are only close, because FBX has no fixed place for them.
- Clip layers are put together to one movement.

### The GLB and FBX window

Choose the program at the top. Unity, Unreal and Godot come with settings of their own, and you can change everything below. The preview shows all that ends up in the files.

| Setting | |
|---|---|
| Merge into one mesh | Everything becomes one mesh, and the colors stay as its materials. Each model with a skeleton becomes a mesh of its own |
| Skeleton and clips | Shown for models with a skeleton. On: bones, weights and all clips, with the model at rest. Off: only the model, in its current pose |
| Only the selection | Shown when something is selected |
| Origin | Zero point of the file: that of the project, the middle of the bottom, or the center of the model |
| Scale | Files are in meters, and engines know that, so it usually stays at 1 |
| Far away | Additional files for a look from far away: `name_LOD1.glb`, `name_LOD2.glb`… Each has half of the triangles of the one before. Models with few triangles visibly lose their shape, so look at the preview |
| Collision | Simple invisible shapes: a box, or a hull around the model. A hull closes dents and doorways, so one shape per part is better for a merged model. Models with a skeleton get none, because games move those with a capsule |

- **Unity** needs the glTFast package for GLB. It does not know collision shapes: give the objects with `collision` in their name a **Mesh Collider**. Put the files for far away into a **LOD Group**. glTFast repeats every clip; for one that plays once, such as a jump, duplicate the clip and switch off **Loop Time** in the copy.
- **Unity with FBX** needs no package. The pictures are saved next to the file as `name_picture.png`, where Unity finds them; put all files into your project together. Exporting again replaces them, but not one that was changed by hand; those that the model no longer uses stay until you delete them. **Loop Time** in the import settings repeats a clip. Metal looks matte until you use **Extract Materials** and raise **Metallic**. The objects with `collision` in their name are hidden and only need a **Mesh Collider**. A model with clips first stands as its first clip begins.
- **Unreal** knows collision shapes by the names `UCX_` and `UBX_` (GLB from version 5.4 on).
- **Godot** knows collision shapes by the name `-convcolonly`, repeats clips that end in `-loop`, and makes its own versions for far away. It opens FBX from version 4.3 on.
- **Blender** shows see-through colors of FBX files as solid with its newer reader; GLB keeps them.

Every 45 seconds, unsaved work is copied to a recovery file; your own file is never touched. After a crash, Polyonga offers the newest copy and older ones, from about 5 and 15 minutes before. A recovered project still knows its file.

Projects saved with this version do not open in version 1.2 or older.

## Modeling with AI

Everything is in the settings under **AI settings**, or behind the settings button in the chat. When the chat has changed the project, **Undo answer** takes back everything it did, and **Show** selects it.

### Other programs, through MCP

This needs no API key; the program uses the account you already have there. Press **Connect a program** at the top of the window, then **Connect** next to Claude Code, Claude Desktop, ChatGPT and Codex, Google Antigravity, Gemini CLI, Cursor or VS Code. Then restart that program. Polyonga adds one entry to its settings and first copies the old file to `*.polyonga-backup`.

For any other program that supports local MCP servers, press **Copy MCP entry** and paste it into its settings. Websites such as chatgpt.com cannot reach a local server.

Then ask for a model, for example "build a low poly wooden house in Polyonga". Changes appear in the open window and can be undone like your own. Without an open window, the AI works on a project in memory and saves it to a file.

The AI looks at its work in a picture that shows the model from four sides. When it uses a number that cannot work, such as a cylinder with 500 sides, it is told the range and nothing changes.

These programs can also open, save and export files, save parts to your own kits and add part kits. The AI has to ask before it replaces a file or gives up unsaved changes, but this is a rule for the AI and not a lock. The setting **Let AI programs edit the open project** turns the connection to the window off.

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

## Large projects

A project can have a million triangles and more; one object can have up to 200,000 faces. Many small objects are as quick as a few big ones. When very many edges are selected together, the objects show a box instead of their edges.

For games, fewer triangles are usually better anyway: the modifier **Simplify** and **Far away** in the GLB window reduce them.

## Problems

- **The window does not open:** update the graphics driver. Polyonga needs DirectX 12 or Vulkan.
- **"makes more than 200000 faces":** a modifier would create too much. Lower its count, levels or roundness.
- **Something else:** open an [issue](https://github.com/Nitoeus/Polyonga/issues) with the last lines of the log. Look through them first, because they can contain folder names.
