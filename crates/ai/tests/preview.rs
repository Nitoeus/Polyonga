//! Pictures that show the AI what it built.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::image::Image;
use polyonga_render::headless;
use serde_json::{Value, json};

fn toolbox() -> Toolbox {
    Toolbox::new(SharedSession::default(), || {
        let runtime = tokio::runtime::Builder::new_current_thread().build().map_err(|e| e.to_string())?;
        runtime.block_on(headless::renderer())
    })
}

/// Also writes the pictures when `POLYONGA_SHEET` names a folder.
fn look(tools: &mut Toolbox, name: &str, args: Value) -> (String, Image) {
    let out = tools.call("render_preview", args).unwrap();
    let png = out.png.unwrap();
    if let Ok(folder) = std::env::var("POLYONGA_SHEET") {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(format!("{folder}/{name}.png"), &png).unwrap();
    }
    (out.text, Image::from_png(&png).unwrap())
}

#[test]
fn shows_several_sides_on_one_sheet() {
    let mut tools = toolbox();
    tools.call("add_part", json!({ "part": "characters/robot" })).unwrap();
    let (text, sheet) = look(&mut tools, "preview_sheet", json!({}));
    assert_eq!(sheet.size(), [2 * 512 + 4, 2 * 384 + 4]);
    let places: Vec<_> =
        ["corner (", "front (", "right (", "back_corner ("].iter().map(|v| text.find(v).unwrap()).collect();
    assert!(places.is_sorted(), "{text}");
    let cell = |column: usize, row: usize| {
        let at = |x: usize, y: usize| sheet.pixels()[(row * 388 + y) * sheet.size()[0] + column * 516 + x];
        (0..384).flat_map(|y| (0..512).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect::<Vec<_>>()
    };
    let cells = [cell(0, 0), cell(1, 0), cell(0, 1), cell(1, 1)];
    assert!((0..4).all(|a| (0..a).all(|b| cells[a] != cells[b])), "every picture shows another side");

    let (_, one) = look(&mut tools, "preview_top", json!({ "views": ["top"] }));
    assert_eq!(one.size(), [768, 576]);
    let every = json!(["corner", "back_corner", "front", "back", "right", "left", "top", "bottom"]);
    let (_, all) = look(&mut tools, "preview_all", json!({ "views": every }));
    assert_eq!(all.size(), [3 * 512 + 2 * 4, 3 * 384 + 2 * 4]);
    let (text, _) = look(&mut tools, "preview_turned", json!({ "yaw": 200, "pitch": 20 }));
    assert!(!text.contains("Left to right"), "{text}");
    for wrong in [json!({ "views": ["front"], "yaw": 3 }), json!({ "views": ["inside"] }), json!({ "ids": [99] })] {
        assert!(tools.call("render_preview", wrong.clone()).is_err(), "{wrong}");
    }
}
