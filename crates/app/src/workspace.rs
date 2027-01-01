//! Parts of the window that belong to one kind of work.

use crate::editor::{Editor, LeftTab, Tool};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Workspace {
    #[default]
    Model,
    Color,
    Rig,
    Animate,
}

impl Workspace {
    pub const ALL: [Self; 4] = [Self::Model, Self::Color, Self::Rig, Self::Animate];

    /// Key of the name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Model => "workspace.model",
            Self::Color => "workspace.color",
            Self::Rig => "workspace.rig",
            Self::Animate => "workspace.animate",
        }
    }

    /// Whether the mouse works on bones instead of objects.
    pub fn has_bones(self) -> bool {
        matches!(self, Self::Rig | Self::Animate)
    }

    /// What the left panel can show.
    pub fn tabs(self) -> &'static [LeftTab] {
        match self {
            Self::Model => &[LeftTab::Add, LeftTab::Scene, LeftTab::Chat],
            Self::Color => &[LeftTab::Colors, LeftTab::Scene, LeftTab::Chat],
            Self::Rig => &[LeftTab::Bones, LeftTab::Scene, LeftTab::Chat],
            Self::Animate => &[LeftTab::Clips, LeftTab::Bones, LeftTab::Scene, LeftTab::Chat],
        }
    }

    /// Commands of the tools above the 3D view.
    pub fn tools(self) -> &'static [(Tool, &'static str)] {
        match self {
            Self::Model => &[
                (Tool::Select, "tool.select"),
                (Tool::Move, "tool.move"),
                (Tool::Rotate, "tool.rotate"),
                (Tool::Scale, "tool.scale"),
                (Tool::Paint, "tool.paint"),
                (Tool::Measure, "tool.measure"),
            ],
            Self::Color => &[(Tool::Select, "tool.select"), (Tool::Paint, "tool.paint"), (Tool::Pick, "tool.pick")],
            Self::Rig | Self::Animate => &[],
        }
    }
}

/// What a workspace shows when it is opened again.
#[derive(Clone, Copy)]
pub struct Resting {
    tab: LeftTab,
    tool: Tool,
}

impl Resting {
    /// In the order of the workspaces.
    pub const ALL: [Self; 4] = [
        Self { tab: LeftTab::Add, tool: Tool::Move },
        Self { tab: LeftTab::Colors, tool: Tool::Paint },
        Self { tab: LeftTab::Bones, tool: Tool::Select },
        Self { tab: LeftTab::Clips, tool: Tool::Select },
    ];
}

impl Editor {
    pub fn enter(&mut self, workspace: Workspace) {
        if self.workspace == workspace {
            return;
        }
        self.resting[self.workspace as usize] = Resting { tab: self.left_tab, tool: self.tool };
        self.workspace = workspace;
        self.mesh_edit = None;
        self.sculpt = None;
        self.painting = None;
        self.placing = None;
        self.hole = None;
        self.scatter = None;
        self.along = None;
        let Resting { tab, tool } = self.resting[workspace as usize];
        (self.left_tab, self.tool) = (tab, tool);
    }

    /// Takes a tool, in another workspace when this one does not have it.
    pub fn set_tool(&mut self, tool: Tool) {
        let has = |w: Workspace| w.tools().iter().any(|(t, _)| *t == tool);
        if !has(self.workspace)
            && let Some(other) = Workspace::ALL.into_iter().find(|w| has(*w))
        {
            self.enter(other);
        }
        self.tool = tool;
        if matches!(tool, Tool::Paint | Tool::Pick) {
            self.open_uv(false);
        }
        self.sculpt = None;
        self.painting = None;
        self.hole = None;
        self.scatter = None;
        self.along = None;
        if let Some(edit) = &mut self.mesh_edit {
            // The arrow of the last operation makes room for the handles of the tool.
            edit.adjust = None;
            if tool == Tool::Measure {
                (edit.knife, edit.cut) = (None, None);
            }
        }
    }

    /// New objects are moved next, unless another tool is in use.
    pub fn prepare_to_move(&mut self) {
        if self.workspace == Workspace::Model && self.tool == Tool::Select {
            self.tool = Tool::Move;
        }
    }
}
