//! The projects under "Examples".

use polyonga_core::geometry::Bounds;
use polyonga_core::geometry::check::check;
use polyonga_core::library::Library;
use polyonga_core::{Evaluator, Example, Lang, project};

fn library() -> Library {
    Library::load_from(std::env::temp_dir().join("polyonga-no-kits"))
}

#[test]
fn examples_are_sound_models() {
    assert_eq!(Example::all().iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["village", "lantern", "walker"]);
    for example in Example::all() {
        assert!(!example.name.tr.is_empty(), "{}", example.id);
        let doc = example.build(&library(), Lang::En).unwrap();
        let scene = Evaluator::default().scene(&doc);
        assert!(scene.len() > 5, "{}", example.id);
        for part in &scene {
            let name = &doc.get(part.id).unwrap().name;
            assert_eq!(part.mesh.error, None, "{name} in {}", example.id);
            assert!(check(&part.mesh.mesh).is_clean(), "{name} in {}", example.id);
        }
        // Everything stands on the ground.
        let all = scene.iter().filter(|i| !i.is_operand).fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
        assert!(all.min.y.abs() < 0.02, "{} starts at {}", example.id, all.min.y);
        // It can be saved and opened like any other project.
        let file = std::env::temp_dir().join(format!("polyonga-{}-{}.polyonga", example.id, std::process::id()));
        project::save(&doc, &file).unwrap();
        let again = project::load(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(again.objects().len(), doc.objects().len());
        assert_eq!(again.palette, doc.palette);
    }
}

#[test]
fn examples_speak_both_languages() {
    let walker = Example::find("walker").unwrap();
    for (lang, name, clips) in [
        (Lang::En, "Walking person", ["Walk", "Idle", "Jump"]),
        (Lang::Tr, "Yürüyen kişi", ["Yürüme", "Bekleme", "Zıplama"]),
    ] {
        let doc = walker.build(&library(), lang).unwrap();
        assert_eq!(doc.name, name);
        let rig = doc.objects().iter().find_map(|o| o.rig.as_ref()).unwrap();
        assert!(rig.is_person());
        assert_eq!(rig.clips().iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), clips);
        assert!(rig.clips().iter().all(|c| c.keys().count() > 4));
    }
    assert!(Example::find("castle").unwrap_err().contains("village, lantern, walker"));
}
