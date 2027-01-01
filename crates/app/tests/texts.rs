//! Every text exists in both languages.

use polyonga::i18n::I18n;
use polyonga_core::geometry::{BooleanOp, Modifier, Shape};
use std::path::Path;

fn sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else {
            out.push_str(&std::fs::read_to_string(&path).unwrap());
        }
    }
}

/// Quoted texts that look like a key, such as `"action.save"`.
fn keys(source: &str) -> Vec<&str> {
    let groups = [
        "menu",
        "anim",
        "easing",
        "weights",
        "need",
        "action",
        "export",
        "axis",
        "view",
        "tool",
        "tab",
        "parts",
        "scene",
        "hint",
        "object",
        "prop",
        "slot",
        "shape",
        "param",
        "modifier",
        "boolean",
        "palette",
        "draw",
        "mesh",
        "cut",
        "sculpt",
        "painting",
        "color",
        "bake",
        "rig",
        "reference",
        "link",
        "scatter",
        "along",
        "morph",
        "bone",
        "picture",
        "part",
        "file",
        "unsaved",
        "recover",
        "check",
        "workspace",
        "look",
        "light",
        "finish",
        "uv",
        "texture",
        "need",
        "search",
        "settings",
        "update",
        "help",
        "about",
        "chat",
        "ai",
    ];
    let is_key = |text: &&str| {
        let Some((group, name)) = text.split_once('.') else { return false };
        groups.contains(&group) && !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    source.split('"').filter(is_key).filter(|k| *k != "settings.json").collect()
}

#[test]
fn both_languages_are_complete() {
    assert_eq!(I18n::untranslated(), Vec::<&str>::new());
}

#[test]
fn every_step_of_the_ai_has_two_texts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("assets/i18n/en.json")).unwrap();
    let texts: std::collections::HashMap<String, String> = serde_json::from_str(&text).unwrap();
    let tools: Vec<_> = texts.keys().filter_map(|k| k.strip_prefix("ai.")).collect();
    assert!(!tools.is_empty());
    for tool in tools {
        assert!(I18n::has(&format!("ai_done.{tool}")), "{tool}");
    }
}

#[test]
fn every_used_text_exists() {
    let mut source = String::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut source);
    let used = keys(&source);
    assert!(used.len() > 100, "found only {} keys", used.len());
    let mut wanted: Vec<String> = used.into_iter().map(str::to_owned).collect();
    for shape in Shape::all() {
        wanted.push(format!("shape.{}", shape.kind()));
        wanted.extend(shape.slots().iter().map(|s| format!("slot.{s}")));
    }
    wanted.extend(
        [
            "shape.mesh",
            "shape.cone",
            "check.triangle",
            "check.triangles",
            "check.problems",
            "check.holes",
            "check.flippeds",
            "check.flats",
            "check.crowdeds",
        ]
        .map(str::to_owned),
    );
    wanted.extend(Modifier::all().iter().map(|m| format!("modifier.{}", m.kind())));
    wanted.extend(polyonga_export::Format::ALL.map(|f| format!("export.{}", f.extension())));
    let operations = [BooleanOp::Union, BooleanOp::Subtract, BooleanOp::Intersect];
    wanted.extend(operations.map(|o| format!("boolean.{}", o.kind())));
    // Names that shape_params.rs passes without their group.
    let params =
        ["radius", "top_radius", "end_radius", "height", "sides", "thickness", "segments", "rings", "detail", "tube"];
    let more = [
        "ridge",
        "steps",
        "roughness",
        "seed",
        "teeth",
        "depth",
        "hole",
        "taper",
        "width",
        "rounds",
        "offset",
        "count",
    ];
    let last = ["amount", "angle", "levels", "crease", "left", "keep_colors"];
    wanted.extend(params.iter().chain(&more).chain(&last).map(|p| format!("param.{p}")));
    let missing: Vec<_> = wanted.iter().filter(|k| !I18n::has(k)).collect();
    assert!(missing.is_empty(), "missing texts: {missing:?}");
}

#[test]
fn translated_errors_still_exist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut source = String::new();
    for name in ["geometry", "core", "export", "render", "ai", "app"] {
        sources(&root.join("crates").join(name).join("src"), &mut source);
    }
    let text = std::fs::read_to_string(root.join("assets/i18n/tr_errors.json")).unwrap();
    let errors: std::collections::HashMap<String, String> = serde_json::from_str(&text).unwrap();
    let unused: Vec<_> = errors.keys().filter(|e| !source.contains(e.as_str())).collect();
    assert!(unused.is_empty(), "never reported: {unused:?}");

    let error = |text: &str| I18n(polyonga_core::Lang::Tr).error(text);
    assert!(error("could not reach GitHub: timeout").ends_with("lamad\u{131}: timeout"));
    assert_eq!(error("something: new"), "Something: new");
}
