//! Uses the font of Windows, so that the program looks at home and needs no font files.

use crate::theme::BOLD;
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::path::PathBuf;
use std::sync::Arc;

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let bold = FontFamily::Name(BOLD.into());
    // The built-in fonts stay behind the system fonts for signs that those do not have.
    let built_in = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.insert(bold.clone(), built_in);
    if cfg!(windows) {
        let folder =
            std::env::var_os("WINDIR").map_or_else(|| PathBuf::from("C:/Windows"), PathBuf::from).join("Fonts");
        for (file, family) in [("segoeui.ttf", FontFamily::Proportional), ("seguisb.ttf", bold)] {
            match std::fs::read(folder.join(file)) {
                Ok(bytes) => {
                    fonts.font_data.insert(file.into(), Arc::new(FontData::from_owned(bytes)));
                    fonts.families.entry(family).or_default().insert(0, file.into());
                }
                Err(e) => polyonga_core::log::write(format!("using the built-in font instead of {file}: {e}")),
            }
        }
    }
    ctx.set_fonts(fonts);
}
