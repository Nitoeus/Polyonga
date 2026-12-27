//! Tells about new versions. An installed copy downloads the new installer and runs it; a
//! portable copy opens the download page.

mod release;

pub use release::{Release, download, find_release, setup_name};

use crate::dialogs::Next;
use crate::editor::Editor;
use crate::system::open_url;
use crate::widgets::primary_button;
use eframe::egui::{self, ProgressBar, RichText, Ui};
use polyonga_core::{Session, log};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

const API: &str = "https://api.github.com";
/// GitHub repository with the releases. Forks can set their own when building.
pub const REPO: &str = match option_env!("POLYONGA_REPO") {
    Some(repo) => repo,
    None => "Nitoeus/Polyonga",
};

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release, f32),
    /// The installer is ready to run.
    Ready(String, PathBuf),
    Failed(String),
}

enum Event {
    Checked(Result<Option<Release>, String>),
    Progress(f32),
    Downloaded(Result<PathBuf, String>),
}

#[derive(Default)]
pub struct Updater {
    state: State,
    events: Option<Receiver<Event>>,
}

/// Address of a page of the project.
pub fn page(path: &str) -> String {
    format!("https://github.com/{REPO}{path}")
}

/// True when the installer put the program here, which leaves an uninstaller next to it.
fn is_installed() -> bool {
    cfg!(windows) && std::env::current_exe().is_ok_and(|exe| exe.with_file_name("unins000.exe").exists())
}

fn folder() -> PathBuf {
    std::env::temp_dir().join("polyonga-update")
}

/// Removes what the last update left behind.
pub fn clean_up() {
    // The installer renames a running program to `polyonga.1.old`.
    let folder_of_program = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned()));
    let files = folder_of_program.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten();
    for file in files {
        let name = file.file_name().to_string_lossy().into_owned();
        if name.starts_with("polyonga.") && name.ends_with(".old") {
            // Fails while the old version still runs; a later start tries again.
            let _ = std::fs::remove_file(file.path());
        }
    }
    match std::fs::remove_dir_all(folder()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => log::write(format!("old update: {e}")),
        _ => {}
    }
}
impl Updater {
    fn spawn(&mut self, ctx: &egui::Context, work: impl FnOnce(&dyn Fn(Event)) + Send + 'static) {
        let (sender, events): (Sender<Event>, _) = channel();
        let ctx = ctx.clone();
        self.events = Some(events);
        std::thread::spawn(move || {
            work(&|event| {
                // Nobody listens any more once the window is closed.
                let _ = sender.send(event);
                ctx.request_repaint();
            });
        });
    }

    pub fn check(&mut self, ctx: &egui::Context) {
        if matches!(self.state, State::Checking | State::Downloading(..) | State::Ready(..)) {
            return;
        }
        self.state = State::Checking;
        self.spawn(ctx, |send| send(Event::Checked(find_release(API, REPO, env!("CARGO_PKG_VERSION")))));
    }

    fn start_download(&mut self, ctx: &egui::Context, release: Release) {
        self.state = State::Downloading(release.clone(), 0.0);
        self.spawn(ctx, move |send| {
            send(Event::Downloaded(download(&release, &folder(), |v| send(Event::Progress(v)))));
        });
    }

    fn receive(&mut self) {
        let events: Vec<Event> = self.events.iter().flat_map(Receiver::try_iter).collect();
        for event in events {
            match (event, &mut self.state) {
                (Event::Checked(Ok(Some(release))), state) => *state = State::Available(release),
                (Event::Checked(Ok(None)), state) => *state = State::UpToDate,
                (Event::Progress(value), State::Downloading(_, progress)) => *progress = value,
                (Event::Downloaded(Ok(setup)), State::Downloading(release, _)) => {
                    self.state = State::Ready(release.version.clone(), setup);
                }
                (Event::Checked(Err(e)) | Event::Downloaded(Err(e)), state) => {
                    log::write(format!("update: {e}"));
                    *state = State::Failed(e);
                }
                _ => {}
            }
        }
    }

    /// Starts the installer, which waits for this program to close and opens it again.
    pub fn install(&self) -> Result<(), String> {
        let State::Ready(_, setup) = &self.state else { return Err("no update was downloaded".into()) };
        std::process::Command::new(setup)
            .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not start the installer: {e}"))
    }

    /// Notice in the top bar while an update is waiting.
    pub fn badge(&mut self, ui: &mut Ui, ed: &mut Editor, _session: &Session) {
        self.receive();
        let text = match &self.state {
            State::Available(r) if r.version != ed.settings.skipped_version => {
                format!("{} {}", ed.i18n().t("update.available"), r.version)
            }
            State::Downloading(_, progress) => {
                format!("{} {:.0}%", ed.i18n().t("update.downloading"), progress * 100.0)
            }
            State::Ready(..) => ed.i18n().t("update.restart").to_owned(),
            _ => return,
        };
        let theme = ed.theme();
        ui.scope(|ui| {
            ui.visuals_mut().widgets.inactive.weak_bg_fill = theme.accent.gamma_multiply(0.3);
            ui.menu_button(text, |ui| {
                ui.set_width(280.0);
                self.settings_row(ui, ed);
            });
        });
    }

    /// Current state with the next possible step.
    pub fn settings_row(&mut self, ui: &mut Ui, ed: &mut Editor) {
        self.receive();
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let ctx = ui.ctx().clone();
        let mut download = None;
        match &self.state {
            State::Idle | State::UpToDate | State::Failed(_) => {
                match &self.state {
                    State::UpToDate => {
                        ui.colored_label(theme.good, i18n.t("update.current"));
                    }
                    State::Failed(e) => {
                        ui.colored_label(theme.danger, i18n.error(e));
                    }
                    _ => {}
                }
                if ui.button(i18n.t("update.check")).clicked() {
                    self.check(&ctx);
                }
            }
            State::Checking => {
                ui.spinner();
            }
            State::Available(release) => {
                ui.label(RichText::new(format!("Polyonga {}", release.version)).strong());
                egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| ui.weak(&release.notes));
                ui.horizontal(|ui| {
                    if is_installed() {
                        if primary_button(ui, &theme, i18n.t("update.install")).clicked() {
                            download = Some(release.clone());
                        }
                    } else if primary_button(ui, &theme, i18n.t("update.page")).clicked() {
                        ed.report(open_url(&page("/releases/latest")));
                        ui.close();
                    }
                    if ui.button(i18n.t("update.skip")).clicked() {
                        ed.settings.skipped_version.clone_from(&release.version);
                        ui.close();
                    }
                });
            }
            State::Downloading(_, progress) => {
                ui.add(ProgressBar::new(*progress).show_percentage());
            }
            State::Ready(version, _) => {
                ui.label(format!("Polyonga {version}: {}", i18n.t("update.ready")));
                if primary_button(ui, &theme, i18n.t("update.restart")).clicked() {
                    ed.restart_requested = true;
                    ui.close();
                }
            }
        }
        if let Some(release) = download {
            self.start_download(&ctx, release);
        }
    }

    pub fn take_restart(ed: &mut Editor, session: &mut Session) {
        if std::mem::take(&mut ed.restart_requested) {
            ed.leave(session, Next::Restart);
        }
    }
}
