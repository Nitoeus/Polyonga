//! Puts the logo and the version into the Windows program file, without a resource compiler.

use std::path::Path;

const ICON: u16 = 3;
const ICON_GROUP: u16 = 14;
const VERSION: u16 = 16;

fn main() {
    let icon = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/logo/polyonga.ico");
    println!("cargo::rerun-if-changed={icon}");
    println!("cargo::rerun-if-changed=build.rs");
    let target = |key: &str| std::env::var(key).unwrap_or_default();
    // Only the Microsoft linker reads resource files directly.
    if target("CARGO_CFG_TARGET_OS") != "windows" || target("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let ico = std::fs::read(icon).expect("the logo is part of the repository");
    let mut resources = resources(&ico);
    add(&mut resources, VERSION, 1, &version_info());
    let out = Path::new(&target("OUT_DIR")).join("polyonga.res");
    std::fs::write(&out, resources).expect("the build folder is writable");
    println!("cargo::rustc-link-arg-bins={}", out.display());
}

/// Converts an .ico file: one resource for each picture and a group that lists them.
fn resources(ico: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    // An empty entry marks the 32-bit format.
    add(&mut out, 0, 0, &[]);
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = ico[..6].to_vec();
    for id in 1..=count {
        let entry = &ico[6 + 16 * (usize::from(id) - 1)..][..16];
        let number = |at: usize| u32::from_le_bytes([entry[at], entry[at + 1], entry[at + 2], entry[at + 3]]) as usize;
        add(&mut out, ICON, id, &ico[number(12)..][..number(8)]);
        // The group names the picture by its number instead of its place in the file.
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    add(&mut out, ICON_GROUP, 1, &group);
    out
}

/// The version that Windows shows in the properties of the file.
fn version_info() -> Vec<u8> {
    let version = env!("CARGO_PKG_VERSION");
    let numbers: Vec<u32> = version.split('.').map(|n| n.parse().expect("the version has three numbers")).collect();
    let (high, low) = (numbers[0] << 16 | numbers[1], numbers[2] << 16);
    // Signature, structure version, file and product version, flags, Windows, program.
    let fixed = [0xfeef_04bd, 0x1_0000, high, low, high, low, 0x3f, 0, 0x4_0004, 1, 0, 0, 0];
    let fixed: Vec<u8> = fixed.iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let texts = [
        ("CompanyName", "Nitoeus"),
        ("FileDescription", "Polyonga"),
        ("FileVersion", version),
        ("InternalName", "polyonga"),
        ("LegalCopyright", "\u{a9} 2026 Nitoeus, GPL-3.0"),
        ("OriginalFilename", "polyonga.exe"),
        ("ProductName", "Polyonga"),
        ("ProductVersion", version),
    ];
    let texts: Vec<_> = texts.iter().map(|(key, text)| node(key, &wide(text), true, &[])).collect();
    // English (United States) as Unicode.
    let table = node("040904B0", &[], true, &texts);
    let translation = node("Translation", &[0x09, 0x04, 0xb0, 0x04], false, &[]);
    let children = [node("StringFileInfo", &[], true, &[table]), node("VarFileInfo", &[], true, &[translation])];
    node("VS_VERSION_INFO", &fixed, false, &children)
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// One entry of the version tree. Everything in it starts at a multiple of four bytes.
fn node(key: &str, value: &[u8], is_text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let count = if is_text { value.len() / 2 } else { value.len() };
    let mut out = vec![0, 0];
    out.extend((count as u16).to_le_bytes());
    out.extend(u16::from(is_text).to_le_bytes());
    out.extend(wide(key));
    for part in std::iter::once(value).chain(children.iter().map(Vec::as_slice)) {
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend(part);
    }
    let length = out.len() as u16;
    out[..2].copy_from_slice(&length.to_le_bytes());
    out
}

fn add(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    const MOVEABLE_PURE: u16 = 0x1030;
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for number in [kind, id] {
        out.extend(0xffffu16.to_le_bytes());
        out.extend(number.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    out.extend(if kind == 0 { 0 } else { MOVEABLE_PURE }.to_le_bytes());
    out.extend([0; 10]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}
