//! Shape keys of different surfaces with the same name. In a project they move together, so
//! those that do something else in a clip need another name.

use super::Reader;
use super::movements::{PERCENT, PERCENT_CURVE};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Layers with the curves that move a shape key there, as a number for each.
type Movement = Vec<(i64, u64)>;

impl Reader<'_> {
    /// Gives shape keys another name when one with the same name moves in another way.
    pub(super) fn part_twins(&mut self) {
        let scene = self.scene;
        let mut groups: HashMap<String, Vec<i64>> = HashMap::new();
        for id in scene.order.iter().filter(|id| self.channels.all.contains_key(id)) {
            groups.entry(self.channels.all[id].name.clone()).or_default().push(*id);
        }
        let mut taken: HashSet<String> = groups.keys().cloned().collect();
        let mut groups: Vec<(String, Vec<i64>)> = groups.into_iter().filter(|g| g.1.len() > 1).collect();
        groups.sort_unstable();
        for (name, ids) in groups {
            let mut known: HashMap<Movement, String> = HashMap::new();
            // Never tries a number twice.
            let mut others = (2..).map(|n| format!("{name}_{n}"));
            for id in ids {
                let movement = self.movement(id);
                let is_first = known.is_empty();
                let new = known.entry(movement).or_insert_with(|| {
                    let free = if is_first { None } else { others.find(|n| !taken.contains(n)) };
                    free.unwrap_or_else(|| name.clone())
                });
                taken.insert(new.clone());
                if let Some(channel) = self.channels.all.get_mut(&id) {
                    channel.name.clone_from(new);
                }
            }
        }
    }

    fn movement(&mut self, channel: i64) -> Movement {
        let scene = self.scene;
        let rest = self.channels.all[&channel].percent;
        let mut out = Movement::new();
        for link in scene.links_below(channel).iter().filter(|l| l.setting == PERCENT) {
            let Some(curve) = self.curve_of(link.id, PERCENT_CURVE) else { continue };
            let record = curve.record;
            let wholes = ["KeyTime", "KeyAttrFlags", "KeyAttrRefCount"].map(|name| record.wholes(name));
            let values = record.reals("KeyValueFloat");
            let reals = [values, record.reals("KeyAttrDataFloat")];
            let length = wholes.iter().map(|l| l.len()).chain(reals.iter().map(|l| l.len())).sum::<usize>();
            // Files with too much in them lose their clips anyway.
            if !self.has_time_for(20 + length + scene.links_above(link.id).len()) {
                return out;
            }
            // Many programs also write what stays as it is.
            if values.iter().all(|v| (v - rest).abs() < 1e-3) {
                continue;
            }
            let mut hasher = DefaultHasher::new();
            wholes.hash(&mut hasher);
            reals.iter().for_each(|list| list.iter().for_each(|v| v.to_bits().hash(&mut hasher)));
            let number = hasher.finish();
            let layers = scene.links_above(link.id).iter().filter(|l| l.setting.is_empty());
            out.extend(layers.map(|layer| (layer.id, number)));
        }
        out.sort_unstable();
        out
    }
}
