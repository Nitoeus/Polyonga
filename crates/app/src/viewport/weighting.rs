//! Shows the weights of a bone as colors on the model.

use super::Viewport;
use crate::weighting::{Body, WeightView, Weighting};
use polyonga_core::{Instance, Palette};
use polyonga_render::weights;
use std::sync::Arc;

impl Viewport {
    /// Colors all parts that can be painted, and sends what a stroke changed to the graphics
    /// card. Returns the palette for them.
    pub(super) fn show_weights(
        &mut self,
        weighting: &mut Weighting,
        bone: Option<u16>,
        instances: &mut [Instance],
        palette: &Palette,
    ) -> Option<Palette> {
        let is_painting = weighting.stroke.is_some();
        let Body { painter, views, .. } = weighting.body.as_mut()?;
        let (palette, swatch) = weights::palette(palette);
        let ids: Vec<_> = painter.parts().collect();
        for instance in instances.iter_mut().filter(|i| ids.contains(&i.id)) {
            let known = views.iter().position(|v| v.id == instance.id);
            let is_fresh =
                |v: &WeightView| Arc::ptr_eq(&v.source, &instance.mesh) && (v.bone, v.swatch) == (bone, swatch);
            let view = match known {
                Some(i) if is_fresh(&views[i]) => &mut views[i],
                _ => {
                    views.retain(|v| v.id != instance.id);
                    views.push(WeightView::new(instance.id, &instance.mesh, painter, bone, swatch));
                    let last = views.len() - 1;
                    &mut views[last]
                }
            };
            if !view.changes.is_empty() {
                let faces = view.update(painter);
                self.renderer.patch_uvs(&view.shown, &view.uvs, &faces);
                self.patches += 1;
            }
            if view.is_ahead && !is_painting {
                let before = view.catch_up();
                self.renderer.hand_over(&before, &view.shown);
            }
            (instance.mesh, instance.cover) = (view.shown.clone(), Some(weights::cover()));
        }
        Some(palette)
    }
}
