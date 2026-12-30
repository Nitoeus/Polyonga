//! Changes to the bones at rest.

use super::{Bone, BoneId, MAX_BONES, Result, Rig, SIDES, other_side};
use glam::{Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Head,
    Tail,
}

impl Rig {
    /// The same place on the other side, in the space of the object.
    pub fn mirrored(&self, point: Vec3) -> Vec3 {
        point.with_x(2.0 * self.middle - point.x)
    }

    fn end(&self, (i, end): (usize, End)) -> Vec3 {
        match end {
            End::Head => self.bones[i].head,
            End::Tail => self.bones[i].tail,
        }
    }

    fn set_end(&mut self, (i, end): (usize, End), to: Vec3) {
        match end {
            End::Head => self.bones[i].head = to,
            End::Tail => self.bones[i].tail = to,
        }
    }

    /// Size of the whole skeleton, to tell what is close together.
    fn reach(&self) -> f32 {
        let ends = self.bones.iter().flat_map(|b| [b.head, b.tail]);
        polyonga_geometry::Bounds::from_points(ends).size().max_element().max(1e-6)
    }

    /// Ends of bones that meet in one place and move together.
    fn joint(&self, id: BoneId, end: End) -> Result<Vec<(usize, End)>> {
        let i = self.require(id)?;
        let at = self.end((i, end));
        let near = self.reach() * 1e-3;
        let owner = match end {
            End::Tail => Some(i),
            End::Head => self.parent_index(i).filter(|&p| self.bones[p].tail.distance(at) < near),
        };
        let Some(owner) = owner else { return Ok(vec![(i, end)]) };
        let mut out = vec![(owner, End::Tail)];
        let is_here = |b: &Bone| b.parent == Some(self.bones[owner].id) && b.head.distance(at) < near;
        out.extend((0..self.bones.len()).filter(|&c| is_here(&self.bones[c])).map(|c| (c, End::Head)));
        Ok(out)
    }

    /// Moves a joint with everything that meets there. Hands and feet keep their shape.
    pub fn move_joint(&mut self, id: BoneId, end: End, to: Vec3, is_symmetric: bool) -> Result {
        if !to.is_finite() {
            return Err("a joint needs three finite numbers".into());
        }
        let ends = self.joint(id, end)?;
        let from = self.end(ends[0]);
        let has_sides = |i: usize| other_side(&self.bones[i].name).is_some();
        let keeps_middle = is_symmetric && ends.iter().any(|e| !has_sides(e.0)) && (0..self.bones.len()).any(has_sides);
        let to = if keeps_middle { to.with_x(self.middle) } else { to };
        let is_tip = |i: usize| {
            let parent = self.parent_index(i);
            self.children(self.bones[i].id).next().is_none() && parent.is_some_and(|p| self.bones[p].bend.is_some())
        };
        let tips = ends.iter().filter(|e| e.1 == End::Head && is_tip(e.0)).map(|e| (e.0, End::Tail));
        let mut moved: Vec<((usize, End), Vec3)> = tips.map(|e| (e, self.end(e) + to - from)).collect();
        moved.extend(ends.iter().map(|&e| (e, to)));
        if is_symmetric {
            let twin = |&((i, end), to): &((usize, End), Vec3)| {
                let twin = self.index(self.twin(self.bones[i].id)?.id)?;
                Some(((twin, end), self.mirrored(to)))
            };
            let others: Vec<_> = moved.iter().filter_map(twin).collect();
            moved.extend(others);
        }
        let before = self.bones.clone();
        moved.into_iter().for_each(|(end, to)| self.set_end(end, to));
        // A bone without a length has no direction any more.
        let shortest = self.reach() * 2e-3;
        if self.bones.iter().any(|b| b.head.distance(b.tail) < shortest) {
            self.bones = before;
        }
        Ok(())
    }

    pub(super) fn free_name(&self, wanted: &str) -> String {
        let numbered = (2..).map(|n| format!("{wanted}_{n}"));
        let mut names = std::iter::once(wanted.to_owned()).chain(numbered);
        names.find(|name| self.find(name).is_none()).unwrap_or_default()
    }

    fn insert(&mut self, name: String, parent: BoneId, head: Vec3, tail: Vec3) -> Result<BoneId> {
        if self.bones.len() >= MAX_BONES {
            return Err(format!("a skeleton needs 1 to {MAX_BONES} bones"));
        }
        let id = self.bones.iter().map(|b| b.id).max().map_or(0, |id| id + 1);
        let (turn, shift) = (Quat::IDENTITY, Vec3::ZERO);
        self.bones.push(Bone { id, name, parent: Some(parent), head, tail, bend: None, turn, shift });
        Ok(id)
    }

    /// Adds a bone to the end of another one, also on the other side.
    pub fn add_bone(&mut self, parent: BoneId, is_symmetric: bool) -> Result<BoneId> {
        let on = self.bones[self.require(parent)?].clone();
        let side = SIDES.into_iter().find(|s| on.name.starts_with(s));
        let twin = self.twin(parent).filter(|_| is_symmetric).map(|t| t.id);
        let name = self.free_name(&format!("{}bone", side.unwrap_or_default()));
        let tail = on.tail + (on.tail - on.head) * 0.6;
        if let Some(twin) = twin {
            let name = other_side(&name).map(|n| self.free_name(&n)).unwrap_or_default();
            self.insert(name, twin, self.mirrored(on.tail), self.mirrored(tail))?;
        }
        self.insert(name, parent, on.tail, tail)
    }

    /// Removes a bone. What hung on it hangs on its parent then.
    pub fn remove_bone(&mut self, id: BoneId, is_symmetric: bool) -> Result {
        self.require(id)?;
        let twin = self.twin(id).filter(|_| is_symmetric).map(|t| t.id);
        for id in std::iter::once(id).chain(twin) {
            let bone = self.bones.remove(self.require(id)?);
            self.bones.iter_mut().filter(|b| b.parent == Some(id)).for_each(|b| b.parent = bone.parent);
        }
        if self.bones.is_empty() { Err("a skeleton needs at least one bone".into()) } else { Ok(()) }
    }

    pub fn rename_bone(&mut self, id: BoneId, name: &str) -> Result {
        let (i, name) = (self.require(id)?, name.trim());
        if name.is_empty() {
            return Err("a bone needs a name".into());
        }
        if self.find(name).is_some_and(|b| b.id != id) {
            return Err("another bone already has this name".into());
        }
        name.clone_into(&mut self.bones[i].name);
        Ok(())
    }

    /// Repeats the side of a bone on the other one, with its pose.
    pub fn mirror_side(&mut self, id: BoneId) -> Result {
        let name = &self.bones[self.require(id)?].name;
        let side = SIDES.into_iter().find(|s| name.starts_with(s)).ok_or("choose a bone of the left or right side")?;
        for one in self.bones.clone().into_iter().filter(|b| b.name.starts_with(side)) {
            let (head, tail) = (self.mirrored(one.head), self.mirrored(one.tail));
            let parent = one.parent.map(|p| self.twin(p).map_or(p, |t| t.id));
            let twin = match self.twin(one.id) {
                Some(twin) => twin.id,
                None => {
                    let parent = parent.ok_or("this bone does not exist")?;
                    self.insert(other_side(&one.name).unwrap_or_default(), parent, head, tail)?
                }
            };
            let i = self.require(twin)?;
            let old = &mut self.bones[i];
            (old.head, old.tail) = (head, tail);
            old.bend = one.bend.map(|b| b * Vec3::new(-1.0, 1.0, 1.0));
            self.set_turn(one.id, one.turn, true)?;
        }
        Ok(())
    }
}
