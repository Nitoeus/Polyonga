//! Result of the mesh check for the selected object.

use crate::editor::Editor;
use polyonga_core::geometry::check::{Report, check};
use polyonga_core::{Evaluated, Session};
use std::sync::Arc;

#[derive(Default)]
pub struct MeshCheck {
    checked: Option<(Arc<Evaluated>, Arc<Report>)>,
    /// Marks the problems in the 3D view.
    pub is_shown: bool,
}

impl MeshCheck {
    /// Checks a mesh once. While something is dragged, the last result is good enough.
    pub fn of(&mut self, mesh: &Arc<Evaluated>, is_dragging: bool) -> Arc<Report> {
        match &self.checked {
            Some((known, report)) if is_dragging || Arc::ptr_eq(known, mesh) => report.clone(),
            _ => {
                let report = Arc::new(check(&mesh.mesh));
                self.checked = Some((mesh.clone(), report.clone()));
                report
            }
        }
    }

    /// Report to mark in the view, if it belongs to this mesh.
    pub fn marked(&self, mesh: &Arc<Evaluated>) -> Option<Arc<Report>> {
        let (known, report) = self.checked.as_ref()?;
        (self.is_shown && Arc::ptr_eq(known, mesh)).then(|| report.clone())
    }
}

pub fn repair(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    let evaluated = ed.evaluator.finished(session.doc(), id);
    if session.edit(|doc| doc.repair(id, &evaluated))? {
        let text = ed.i18n().t("mesh.converted");
        ed.toasts.info(text);
    }
    Ok(())
}
