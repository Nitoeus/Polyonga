//! The objects of a file with their settings, and what belongs to what.

use super::record::Record;
use super::{Result, damaged};
use glam::DVec3;
use std::collections::{HashMap, HashSet};

/// Number of what everything stands in.
pub const ROOT: i64 = 0;

/// Parts of a second that files count in, and those of files that say that they use new ones.
const SECOND: f64 = 46_186_158_000.0;
const NEW_SECOND: f64 = 141_120_000.0;

/// Settings of one object.
const MOST_ENTRIES: usize = 1000;
/// Connections between the same two objects.
const MOST_SETTINGS: usize = 32;

#[derive(Clone, Copy)]
pub struct Object<'a> {
    pub id: i64,
    /// Such as `Model` or `Geometry`.
    pub kind: &'a str,
    /// Such as `Mesh` or `LimbNode`.
    pub detail: &'a str,
    pub record: &'a Record,
    own: &'a [Record],
    usual: &'a [Record],
}

/// One end of a connection, with the setting that it is tied to.
#[derive(Clone, Copy)]
pub struct Link<'a> {
    pub id: i64,
    pub setting: &'a str,
}

pub struct Scene<'a> {
    pub objects: HashMap<i64, Object<'a>>,
    /// Numbers of all objects as they are listed.
    pub order: Vec<i64>,
    below: HashMap<i64, Vec<Link<'a>>>,
    above: HashMap<i64, Vec<Link<'a>>>,
    pub settings: Object<'a>,
    /// The program that wrote the file.
    pub is_blender: bool,
    pub is_polyonga: bool,
    /// Length of a second in the times of the file.
    pub second: f64,
}

/// Settings of an object. They are looked through many times, so there is an end to them.
fn settings_of(record: &Record) -> &[Record] {
    let all = record.child("Properties70").map_or(&[][..], |p| &p.children);
    &all[..all.len().min(MOST_ENTRIES)]
}

/// Values of a setting in a list.
fn find<'a>(list: &'a [Record], name: &str) -> Option<&'a Record> {
    list.iter().find(|p| p.text(0) == Some(name) && p.values.len() > 4)
}

impl<'a> Object<'a> {
    pub fn name(&self) -> &'a str {
        let name = self.record.text(1).unwrap_or_default();
        // The kind stands behind the name, or in front of it when the file was text before.
        let plain = || name.split_once("::").map_or(name, |(_, name)| name);
        name.split_once("\0\x01").map_or_else(plain, |(name, _)| name).trim()
    }

    /// Whether a setting is written at the object itself.
    pub fn has(&self, setting: &str) -> bool {
        find(self.own, setting).is_some()
    }

    fn setting(&self, name: &str) -> Option<&'a Record> {
        find(self.own, name).or_else(|| find(self.usual, name))
    }

    pub fn number(&self, setting: &str) -> Option<f64> {
        self.setting(setting)?.real(4)
    }

    pub fn whole(&self, setting: &str) -> Option<i64> {
        self.setting(setting)?.whole(4)
    }

    pub fn text(&self, setting: &str) -> Option<&'a str> {
        self.setting(setting)?.text(4)
    }

    pub fn vector(&self, setting: &str) -> Option<DVec3> {
        let found = self.setting(setting)?;
        Some(DVec3::new(found.real(4)?, found.real(5)?, found.real(6)?))
    }
}

impl<'a> Scene<'a> {
    pub fn new(root: &'a Record) -> Result<Self> {
        let list = |name: &str| root.child(name).map_or(&[][..], |r| &r.children);
        let template = |t: &'a Record| Some((t.text(0)?, settings_of(t.child("PropertyTemplate")?)));
        let templates: HashMap<&str, &[Record]> = list("Definitions").iter().filter_map(template).collect();
        let (mut objects, mut order) = (HashMap::new(), Vec::new());
        for record in list("Objects") {
            let Some(id) = record.whole(0) else { continue };
            let kind = record.name.as_str();
            let detail = record.text(2).unwrap_or_default();
            let usual = templates.get(kind).copied().unwrap_or_default();
            let object = Object { id, kind, detail, record, own: settings_of(record), usual };
            if id == ROOT || objects.insert(id, object).is_some() {
                return Err(damaged("two objects have the same number"));
            }
            order.push(id);
        }
        let (mut below, mut above) = (HashMap::<_, Vec<_>>::new(), HashMap::<_, Vec<_>>::new());
        let mut known: HashMap<_, HashSet<&str>> = HashMap::new();
        for link in list("Connections") {
            let Some((child, parent)) = link.whole(1).zip(link.whole(2)) else { continue };
            let setting = link.text(3).unwrap_or_default();
            // One thing can be tied to a few settings of another, but not again and again.
            let settings = known.entry((child, parent)).or_default();
            let is_there = objects.contains_key(&child) && (parent == ROOT || objects.contains_key(&parent));
            if !is_there || settings.len() >= MOST_SETTINGS || !settings.insert(setting) {
                continue;
            }
            below.entry(parent).or_default().push(Link { id: child, setting });
            above.entry(child).or_default().push(Link { id: parent, setting });
        }
        let record = root.child("GlobalSettings").unwrap_or(root);
        let settings =
            Object { id: ROOT, kind: "GlobalSettings", detail: "", record, own: settings_of(record), usual: &[] };
        let header = root.child("FBXHeaderExtension").map_or("", |h| h.text_of("Creator"));
        let creator = if header.is_empty() { root.text_of("Creator") } else { header };
        let creator = creator.to_lowercase();
        let (is_blender, is_polyonga) = (creator.contains("blender"), creator.contains("polyonga"));
        let flags = root.child("FBXHeaderExtension").and_then(|h| h.child("OtherFlags"));
        let clock = flags.and_then(|f| f.child("TCDefinition")).and_then(|c| c.whole(0));
        let version = root.child("FBXHeaderExtension").and_then(|h| h.child("FBXVersion")).and_then(|v| v.whole(0));
        let is_new = clock.map_or(version.is_some_and(|v| v >= 8000), |clock| clock == 0);
        let second = if is_new { NEW_SECOND } else { SECOND };
        Ok(Self { objects, order, below, above, settings, is_blender, is_polyonga, second })
    }

    pub fn links_below(&self, id: i64) -> &[Link<'a>] {
        self.below.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn links_above(&self, id: i64) -> &[Link<'a>] {
        self.above.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Objects of one kind that belong to another one.
    pub fn below<'s>(&'s self, id: i64, kind: &'s str) -> impl Iterator<Item = Object<'a>> + 's {
        self.links_below(id).iter().filter_map(|l| self.objects.get(&l.id)).filter(move |o| o.kind == kind).copied()
    }
}
