//! Longer explanations, which the AI reads with `get_catalog` when it needs them.

use super::schema::definitions;

/// Everything about a tool: how to use it, and the schema with all fields.
pub(super) fn find(name: &str) -> Result<String, String> {
    let tools = definitions();
    let tool = tools.iter().find(|t| t.name == name).ok_or_else(|| {
        let names: Vec<_> = tools.iter().map(|t| t.name).collect();
        format!("unknown topic '{name}', only {}", names.join(", "))
    })?;
    let text = match name {
        "add_objects" | "update_objects" => OBJECTS,
        "edit_mesh" => EDIT_MESH,
        "unwrap" | "set_texture" | "paint" | "sculpt" | "paint_weights" | "bake" => SURFACES,
        "scatter" => SCATTER,
        "rig" => RIG,
        "animate" => ANIMATE,
        "export_model" => EXPORT,
        _ => tool.description,
    };
    Ok(format!("{text}\nAll fields: {}", tool.input))
}

const OBJECTS: &str = r#"Places are in meters with y up; rotation is in degrees. Shapes stand on their origin, so y is the height of the bottom; centered puts the origin in the middle, which suits wheels and what rotates. Everything stays editable for the user.
smooth: faces that meet at up to this many degrees look like one round surface, sharper edges stay sharp. 0 is flat, the low poly look and the default; 50 suits round shapes.
modifiers are done in order: [{"type":"bevel","width":0.03},{"type":"mirror","axis":"x","offset":0.5}]. A new list replaces the old one; booleans stay.
cut, join and intersect hold objects placed relative to this one, such as window openings. Cut surfaces get the color of the cut object, by default that of this shape. blend on one of them, in meters, gives a soft seam. An object without a shape is a group.
shape_values in update_objects mixes the shape keys of a mesh, such as {"id":4,"shape_values":{"smile":0.5,"blink":1}}: 0 is the rest and 1 the whole form. get_object lists the keys; edit_mesh and sculpt make them with shape_key."#;

const SCATTER: &str = r#"scatter puts linked copies on a surface, with on and count, or along a line, with along and spacing.
{"ids":[3],"along":[[0,0,0],[6,0,0]],"spacing":2} makes a group with a row of copies. Without spacing they touch each other, as the pieces of a fence do.
The row remembers its line. With the id of one row, or of a copy in it, along moves the line of this row instead: {"ids":[8],"along":[[0,0,0],[6,0,0],[6,0,4]],"round":true}. Copies that are there already stay the same objects and keep their colors. spacing, turns, round and quarters stay as they are when they are left out. get_object of the row tells all of them, with places in the world. To make another row, use the original object."#;

const EXPORT: &str = r#"The options other than path, ids and overwrite are for .glb and .fbx, which hold the same. engine sets names and good defaults for that engine: one merged mesh that stands on the origin, with convex collision shapes.
skeleton: by default the file gets the skeleton and all clips, with the model at rest; false exports the current pose. merge: one mesh of everything, with its colors as materials; models with a skeleton become one mesh each. pivot: the origin of the project, or the middle of the bottom or of the whole model. scale is rarely needed, because programs read the unit from the file. levels: additional files name_LOD1.glb and so on, each with half of the triangles. Pictures are inside of the file; for unity, .fbx files also get them as name_picture.png next to them, and they belong together. collision_parts: by default each part of a merged model gets its own collision shape; false makes one around everything."#;

const EDIT_MESH: &str = r#"edit_mesh changes shapes that parameters cannot describe.
Read the indices with get_object and include_mesh. They belong to the mesh below the modifiers, which stay on top of it. apply_modifiers first makes what the modifiers do part of the mesh; read the indices again after it. back_to_shape brings back the parametric shape and drops all edits. With symmetry, every operation but cut also happens on the mirrored side. Operations run in order; later ones see the changed mesh. After extrude_faces and inset_faces the same face indices are the moved faces.
Points:
{"op":"move_verts","verts":[0,1],"offset":[0,0.1,0],"radius":0.5} radius, which transform_verts has too, takes nearby points along, less with distance
{"op":"transform_verts","verts":[0,1],"scale":[0.5,1,0.5],"rotation":[0,0,0]}
{"op":"merge_verts","verts":[0,1]}
{"op":"connect_verts","verts":[0,2]} splits a face
{"op":"bevel_verts","verts":[0],"width":0.1}
{"op":"align_verts","verts":[0,1],"axis":"y","place":"start"} start, middle or end; all get the same coordinate
{"op":"spread_verts","verts":[0,1,2],"axis":"x"} equal steps
Edges:
{"op":"bevel_edges","edges":[[0,1]],"width":0.1,"rounds":3}
{"op":"extrude_edges","edges":[[0,1]],"distance":0.2} open edges only
{"op":"bridge_edges","edges":[[0,1],[4,5]]} joins two rows of open edges
{"op":"fill_holes","edges":[]} all holes, or those at the edges
{"op":"mark_edges","edges":[[0,1]],"sharp":true} stays sharp on a smooth object
{"op":"loop_cut","edge":[0,4],"position":0.5}
{"op":"slide_edges","edges":[[0,1]],"position":0.3} moves rows of edges along the four-sided faces beside them: 1 is the next row toward higher coordinates, -1 the other one
{"op":"cut","points":[{"edge":[0,1],"at":0.5},{"face":2,"position":[0,1,0]},{"vert":3}]} knife path; neighbors in the list touch a common face
{"op":"plane_cut","axis":"y","at":[0.3,0.6],"faces":[]} straight cuts at these coordinates, through all or the given faces; the shape stays the same
Faces:
{"op":"extrude_faces","faces":[1],"distance":0.3}
{"op":"inset_faces","faces":[1],"amount":0.2} part of the way to the middle of each face; with "together":true the faces stay joined and amount is in meters
{"op":"bridge_faces","faces":[0,5]} tunnel between two separate faces
{"op":"subdivide_faces","faces":[0]}, {"op":"delete_faces","faces":[0]}, {"op":"flip_faces","faces":[0]}
{"op":"paint_faces","faces":[0],"swatch":3}
Whole mesh:
{"op":"mirror_half","axis":"x","positive":true} replaces one half by the mirrored other one
Shape keys are other forms of the same mesh, such as a smile, which values mix (update_objects, animate):
{"id":4,"shape_key":"smile_left","ops":[{"op":"move_verts","verts":[12,13],"offset":[0.02,0.03,0]}],"mirror_key":"smile_right"}
With shape_key the operations begin with the whole form of this key and change only the key; the rest stays. A key that does not exist is made. Exact moves are move_verts without a radius; calls add up. Operations that add or remove faces do so in the rest and in all keys, so do them first and without shape_key. mirror_key copies the key to the other side, across symmetry or x; rename_key and delete_key do the same with the key in clips. Without shape_key, changes go to the rest and all keys follow, unless get_object says edited_by_user: then the mesh is the form of that key, and changes go into it."#;

const SURFACES: &str = r#"Surfaces: unwrap, set_texture, paint, sculpt, paint_weights and bake.
Points of strokes are places in the world and move to the closest place of the surface. One point makes a dot; points far apart cut corners on round shapes. A stroke that crosses itself does not get stronger. Look at the result with render_preview.
unwrap: returns the pieces and the strongest stretch, where 1 is exact. Pieces never overlap and walls stand upright. The checker texture shows the result in render_preview. It is done again whenever the shape changes.
paint: the shape gets a picture of its own; one that it already shows is copied and painted over. The paint stays in place when the shape is moved, scaled or sculpted, and is carried to the closest surface when its faces change. fill colors the piece of the surface at each point, or the whole shape with everything; do that first for a background. erase brings back the color of the shape. Defaults: strength 1, softness 0.4.
sculpt: the object becomes a plain mesh with its settings and modifiers baked in. inflate pushes out, flatten levels, smooth relaxes, pinch pulls together, grab moves what is around its first point by offset. Default strength 0.5. With shape_key the strokes change only this shape key, such as {"id":4,"shape_key":"smile","strokes":[..]}; points are on its whole form. detail still makes new faces for the rest and all keys. The topic edit_mesh tells more about shape keys.
paint_weights: weights are stored per point, so subdivide large faces first. Painted objects ignore moved joints and new bones until they are reset. show returns the weights of a bone as colors, from dark blue for none over red to yellow for all. Points are on the model at rest, without its pose. All parts of the model are painted together; hidden and locked ones are left out. A point follows at most 4 bones, whose shares sum to 1. smooth needs a bone too, but evens out all of them, which helps where a joint folds sharply. both_sides repeats a stroke on the other side with the bone there; true by default. Defaults: strength 0.5, softness 0.6. The answer has the average share of every bone.
bake: below about 100 pixels_per_meter use a larger size or fewer objects at once. Metal, roughness, glow and glass stay properties of the faces. Shadows with a distance of a quarter of the size of the model look natural."#;

const RIG: &str = r#"rig puts a skeleton into a model and poses it.
Fit person, animal (four legs) or chain (a row of bones along the longest side, count of them) to a model that faces +z; its left side is at +x. Several ids become one group. Look at the returned joints, correct them, then pose. Points find their bones on their own; use follow for stiff parts such as armor or the pieces of a robot, and paint_weights where a joint bends badly. Places are [x, y, z] in meters of the world. both_sides repeats a change for left_ and right_ bones: true by default for joint, add and delete, false for turn and reach.
At rest:
{"type":"joint","bone":"left_upper_arm","end":"tail","to":[..]} moves the end, or the "head", of a bone with everything that meets there
{"type":"add","parent":"left_hand","name":"left_thumb","to":[..]}
{"type":"delete","bone":".."}, {"type":"rename","bone":"..","name":".."}
{"type":"mirror_side","bone":".."} repeats the side of a bone on the other one
{"type":"follow","ids":[..],"bone":"head"} ties whole objects to a bone; without a bone it frees them
{"type":"remove"} takes the skeleton away
Pose:
{"type":"turn","bone":"..","angles":[x, y, z]} degrees around the axes of the model, on top of what the parent does
{"type":"reach","bone":"left_lower_arm","to":[..]} brings the end of a bone to a place; lower arms and legs take the upper ones along
{"type":"shift","by":[..]} moves the whole pose away from its rest
{"type":"reset","bone":".."} or without a bone for all
{"type":"mirror_pose"} swaps left and right
{"type":"save_pose","name":"wave"}, {"type":"apply_pose","name":"wave","mirrored":false}, {"type":"rename_pose","pose":"wave","name":"hello"}, {"type":"delete_pose","name":".."}"#;

const ANIMATE: &str = r#"animate makes clips: keys are poses of single bones at frames, with a smooth way between them.
Bones without keys are at rest. Before its first and after its last key a bone keeps still, unless the clip loops. In a clip that loops, the last frame is the first one again: a key there goes to frame 0 and the movement runs on over the end. create makes a clip of 30 frames that loops and starts with the current pose; copy_of copies one; ready makes idle, walk, run or jump, which needs the person skeleton. seam tells whether a loop jumps: smooth, or the worst bone with its degrees, meters or sudden change of speed, or the worst shape key; join removes keys at the last frame that differ from the first ones. mirror swaps left and right after the changes. Clips do not change the pose that previews and exports use.
{"type":"key","frame":10,"pose":"wave","mirrored":false,"turns":{"chest":[x, y, z]},"shift":[x, y, z],"reach":{"left_lower_arm":[x, y, z]},"both_sides":false,"easing":"smooth"} starts from what the clip shows at this frame, then takes a saved pose, turns in degrees, the shift of the whole model and places in the world that ends of bones reach. All but frame can be left out.
{"type":"key","frame":5,"shapes":{"blink":1}} gives shape keys values, for all parts of the model that have a key with this name. With both_sides, blink_left takes blink_right along. Without a key in the clip they keep their value of the project. Models without bones need a skeleton for this, too: fit chain with count 1 in the rig tool.
The others work on existing keys: all, or those of some "bones" or "shapes" and the frames "from" to "until" (only from: this one frame):
{"type":"move","from":10,"by":5}
{"type":"copy","from":0,"until":10,"to":20}
{"type":"ease","easing":"linear"}
{"type":"delete","bones":["head"]}, {"type":"delete","shapes":["blink"],"from":5}
easing is the way to the next key: smooth flows through the keys, linear, speed_up starts slowly, slow_down ends slowly, hold stays until the next key."#;
