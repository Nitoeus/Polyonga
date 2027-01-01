//! What stands around the objects of a file.

use super::Scene;
use super::node::{FILE_ID, Node, TIME, VERSION, file as binary};
use super::setting;
use std::collections::BTreeMap;

/// Numbers of the frame rates that files know, and the one for all others.
const RATES: [(u32, i32); 8] = [(120, 1), (100, 2), (60, 3), (50, 4), (48, 5), (30, 6), (25, 10), (24, 11)];
const OTHER_RATE: i32 = 14;
const CREATOR: &str = concat!("Polyonga ", env!("CARGO_PKG_VERSION"));

pub(super) fn file(scene: Scene) -> Result<Vec<u8>, String> {
    let rate = if scene.rate == 0 { 30 } else { scene.rate };
    let end = scene.clips.iter().map(|c| c.1).max().unwrap_or_default();
    let mut counts: BTreeMap<&str, i32> = BTreeMap::from([("GlobalSettings", 1)]);
    for object in &scene.objects {
        *counts.entry(object.name).or_default() += 1;
    }
    let total: i32 = counts.values().sum();
    let kinds = counts.into_iter().map(|(kind, n)| Node::of("ObjectType", kind).with([Node::of("Count", n)]));
    let current = scene.clips.first().map_or("", |c| c.0.as_str());
    let document = Node::of("Document", 1_000_000_i64)
        .value("")
        .value("Scene")
        .settings([setting::text("ActiveAnimStackName", current)])
        .with([Node::of("RootNode", 0_i64)]);
    let takes = scene.clips.iter().map(|(name, end)| {
        let time = |kind| Node::of(kind, 0_i64).value(*end);
        Node::of("Take", name.as_str()).with([
            Node::of("FileName", format!("{name}.tak")),
            time("LocalTime"),
            time("ReferenceTime"),
        ])
    });
    binary(&[
        header(),
        Node::of("FileId", FILE_ID.to_vec()),
        Node::of("CreationTime", TIME),
        Node::of("Creator", CREATOR),
        settings(rate, end),
        Node::new("Documents").with([Node::of("Count", 1), document]),
        Node::new("References"),
        Node::new("Definitions").with([Node::of("Version", 100), Node::of("Count", total)]).with(kinds),
        Node::new("Objects").with(scene.objects),
        Node::new("Connections").with(scene.links),
        Node::new("Takes").with([Node::of("Current", current)]).with(takes),
    ])
}

fn header() -> Node {
    let time = ["Year", "Month", "Day", "Hour", "Minute", "Second", "Millisecond"];
    let time = time.into_iter().zip([1970, 1, 1, 10, 0, 0, 0]).map(|(name, value)| Node::of(name, value));
    let texts = ["Title", "Subject", "Author", "Keywords", "Revision", "Comment"].map(|name| Node::of(name, ""));
    let about = Node::of("SceneInfo", "GlobalInfo\0\x01SceneInfo").value("UserData").with([
        Node::of("Type", "UserData"),
        Node::of("Version", 100),
        Node::new("MetaData").with([Node::of("Version", 100)]).with(texts),
    ]);
    Node::new("FBXHeaderExtension").with([
        Node::of("FBXHeaderVersion", 1003),
        Node::of("FBXVersion", VERSION as i32),
        Node::of("EncryptionType", 0),
        Node::new("CreationTimeStamp").with([Node::of("Version", 1000)]).with(time),
        Node::of("Creator", CREATOR),
        about,
    ])
}

/// Y is up, and one unit is a centimeter.
fn settings(rate: u32, end: i64) -> Node {
    let mode = RATES.iter().find(|r| r.0 == rate).map_or(OTHER_RATE, |r| r.1);
    Node::new("GlobalSettings").with([Node::of("Version", 1000)]).settings([
        setting::whole("UpAxis", 1),
        setting::whole("UpAxisSign", 1),
        setting::whole("FrontAxis", 2),
        setting::whole("FrontAxisSign", 1),
        setting::whole("CoordAxis", 0),
        setting::whole("CoordAxisSign", 1),
        setting::whole("OriginalUpAxis", 1),
        setting::whole("OriginalUpAxisSign", 1),
        setting::double("UnitScaleFactor", 1.0),
        setting::double("OriginalUnitScaleFactor", 1.0),
        setting::choice("TimeMode", mode),
        setting::time("TimeSpanStart", 0),
        setting::time("TimeSpanStop", end),
        setting::double("CustomFrameRate", f64::from(rate)),
    ])
}
