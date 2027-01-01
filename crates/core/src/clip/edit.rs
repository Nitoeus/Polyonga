//! Changing the keys of a clip.

use super::{Clip, Easing, Key, KeyId, MAX_LENGTH, Track};
use crate::rig::BoneId;
use std::collections::HashSet;

impl Clip {
    /// Adds a key, instead of one that is there already.
    pub fn put(&mut self, bone: BoneId, key: Key) {
        match self.tracks.iter_mut().find(|t| t.bone == bone) {
            Some(track) => track.put(key),
            None => self.tracks.push(Track::new(bone, key)),
        }
    }

    /// Adds a key that goes on like the one before it. The end of a clip that repeats is its
    /// start, so keys go there unless there is one at the end.
    pub(crate) fn put_at(&mut self, bone: BoneId, key: Key) {
        let is_end = self.loops && key.frame == self.length;
        let has_key = self.track(bone).is_some_and(|t| t.key(key.frame).is_some());
        let frame = if is_end && !has_key { 0 } else { key.frame };
        self.put(bone, Key { frame, easing: self.easing_at(bone, frame), ..key });
    }

    /// The way that a new key goes on with.
    pub(super) fn easing_at(&self, bone: BoneId, frame: u32) -> Easing {
        self.track(bone).map_or(Easing::default(), |t| t.easing_at(frame))
    }

    pub fn delete_keys(&mut self, keys: &[KeyId]) {
        let keys: HashSet<KeyId> = keys.iter().copied().collect();
        for track in &mut self.tracks {
            let bone = track.bone;
            track.retain(|k| !keys.contains(&(bone, k.frame)));
        }
        self.tracks.retain(|t| !t.keys().is_empty());
    }

    /// Moves keys to other frames, as far as there is room. They replace what they land on.
    /// Returns how far they moved.
    pub fn move_keys(&mut self, keys: &[KeyId], by: i32) -> i32 {
        let frames = || keys.iter().map(|k| k.1);
        let (Some(first), Some(last)) = (frames().min(), frames().max()) else { return 0 };
        let end = self.length.max(last);
        let by = by.clamp(-(first as i32), (end - last) as i32);
        let copied = self.copy_keys(keys);
        self.delete_keys(keys);
        self.put_all(&copied, by);
        by
    }

    pub fn copy_keys(&self, keys: &[KeyId]) -> Vec<(BoneId, Key)> {
        keys.iter().filter_map(|&(bone, frame)| Some((bone, *self.track(bone)?.key(frame)?))).collect()
    }

    /// Puts copied keys in so that the first one lands on a frame. Returns the new keys.
    pub fn paste_keys(&mut self, copied: &[(BoneId, Key)], at: u32) -> Vec<KeyId> {
        let Some(first) = copied.iter().map(|(_, k)| k.frame).min() else { return Vec::new() };
        self.put_all(copied, at as i32 - first as i32)
    }

    fn put_all(&mut self, copied: &[(BoneId, Key)], by: i32) -> Vec<KeyId> {
        let place = |frame: u32| frame.saturating_add_signed(by).min(MAX_LENGTH);
        copied.iter().for_each(|&(bone, key)| self.put(bone, Key { frame: place(key.frame), ..key }));
        copied.iter().map(|&(bone, key)| (bone, place(key.frame))).collect()
    }

    pub fn ease(&mut self, keys: &[KeyId], easing: Easing) {
        for &(bone, frame) in keys {
            let track = self.tracks.iter_mut().find(|t| t.bone == bone);
            if let Some(key) = track.and_then(|t| t.key_mut(frame)) {
                key.easing = easing;
            }
        }
    }

    /// The closest frame with a key before or after another one. Clips that repeat go on at
    /// the other end.
    pub fn next_key(&self, frame: u32, is_forward: bool) -> Option<u32> {
        let frames = || self.keys().map(|k| k.1).filter(|&f| f <= self.length);
        if is_forward {
            let next = frames().filter(|&f| f > frame).min();
            next.or_else(|| frames().min().filter(|_| self.loops))
        } else {
            let last = frames().filter(|&f| f < frame).max();
            last.or_else(|| frames().max().filter(|_| self.loops))
        }
    }
}
