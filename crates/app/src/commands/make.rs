//! Short ways to write the entries of the list of commands.

use super::Mcp::{Person, Tool as Does};
use super::{Command, Mcp, Needs};
use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use polyonga_core::Session;

pub const CTRL: Modifiers = Modifiers::COMMAND;
pub const SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
pub const NONE: Modifiers = Modifiers::NONE;

pub const SEARCH: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::K);

pub const VIEW: Mcp = Person("only changes what the person sees");
pub const CHOICE: Mcp = Person("tools name their objects instead of using the selection");
pub const CLIPBOARD: Mcp = Person("the clipboard belongs to the person; duplicate_objects copies");
pub const PROGRAM: Mcp = Person("belongs to the window and not to the project");

pub type Run = fn(&Editor, &Session) -> Action;

pub const fn new(id: &'static str, group: &'static str, icon: Icon, needs: Needs, mcp: Mcp, action: Run) -> Command {
    Command { id, group, icon, shortcut: None, needs, mcp, action }
}

pub const fn file(id: &'static str, icon: Icon, needs: Needs, mcp: Mcp, action: Run) -> Command {
    new(id, "menu.file", icon, needs, mcp, action)
}

pub const fn example(id: &'static str, icon: Icon, action: Run) -> Command {
    new(id, "menu.examples", icon, Needs::Nothing, Does("open_project"), action)
}

pub const fn edit(id: &'static str, icon: Icon, needs: Needs, mcp: Mcp, action: Run) -> Command {
    new(id, "menu.edit", icon, needs, mcp, action)
}

pub const fn view(id: &'static str, action: Run) -> Command {
    new(id, "menu.view", Icon::Eye, Needs::Nothing, VIEW, action)
}

pub const fn tool(id: &'static str, icon: Icon, key: Key, mcp: Mcp, action: Run) -> Command {
    new(id, "mesh.tools", icon, Needs::Nothing, mcp, action).key(NONE, key)
}

pub const fn mesh(id: &'static str, icon: Icon, needs: Needs, mcp: Mcp, action: Run) -> Command {
    new(id, "mesh.title", icon, needs, mcp, action)
}

/// Commands for linked copies.
pub const fn link(id: &'static str, needs: Needs, action: Run) -> Command {
    new(id, "menu.edit", Icon::Linked, needs, Does("duplicate_objects"), action)
}

/// Copies the look of shapes.
pub const fn look(id: &'static str, needs: Needs, action: Run) -> Command {
    new(id, "look.title", Icon::Palette, needs, Does("update_objects"), action)
}

/// Changes what is selected while editing a mesh.
pub const fn choose(id: &'static str, icon: Icon, needs: Needs, action: Run) -> Command {
    new(id, "mesh.choose", icon, needs, CHOICE, action)
}

pub const fn align(id: &'static str, action: Run) -> Command {
    new(id, "align.title", Icon::Align, Needs::Several, Does("arrange_objects"), action)
}

pub const fn spread(id: &'static str, action: Run) -> Command {
    new(id, "align.title", Icon::Align, Needs::Three, Does("arrange_objects"), action)
}

pub const fn brush(id: &'static str, icon: Icon, action: Run) -> Command {
    new(id, "sculpt.title", icon, Needs::OneShape, Does("sculpt"), action)
}

pub const fn painting(id: &'static str, icon: Icon, action: Run) -> Command {
    new(id, "painting.title", icon, Needs::OneShape, Does("paint"), action)
}

/// Changes the brush while painting.
pub const fn resizing(id: &'static str, icon: Icon, action: Run) -> Command {
    new(id, "painting.title", icon, Needs::Painting, Does("paint"), action)
}

pub const fn finish(id: &'static str, action: Run) -> Command {
    new(id, "palette.selected", Icon::Palette, Needs::Nothing, Does("set_palette"), action)
}

pub const fn rig(id: &'static str, needs: Needs, action: Run) -> Command {
    new(id, "rig.title", Icon::Bone, needs, Does("rig"), action)
}

pub const fn weights(id: &'static str, icon: Icon, needs: Needs, action: Run) -> Command {
    new(id, "weights.title", icon, needs, Does("paint_weights"), action)
}

pub const fn anim(id: &'static str, icon: Icon, needs: Needs, mcp: Mcp, action: Run) -> Command {
    new(id, "anim.title", icon, needs, mcp, action)
}

pub const fn starter(id: &'static str, action: Run) -> Command {
    new(id, "anim.starters", Icon::Clip, Needs::Person, Does("animate"), action)
}

pub const fn ease(id: &'static str, action: Run) -> Command {
    new(id, "anim.easing", Icon::Key, Needs::Keys, Does("animate"), action)
}

pub const fn paint(id: &'static str, icon: Icon, tool: &'static str, action: Run) -> Command {
    new(id, "uv.title", icon, Needs::Shape, Does(tool), action)
}

impl Command {
    pub const fn key(mut self, modifiers: Modifiers, key: Key) -> Self {
        self.shortcut = Some(KeyboardShortcut::new(modifiers, key));
        self
    }
}
