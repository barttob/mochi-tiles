//! Embeds the icon and the Windows application manifest into mochi-tiles.exe, as Mochi Shell's app/build.rs does.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const ICON: &str = "../assets/icon.ico";
const MANIFEST: &str = "app.manifest";

fn main() {
    println!("cargo:rerun-if-changed={MANIFEST}");
    println!("cargo:rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let resources = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by cargo")).join("icon.res");
    fs::write(&resources, icon_resources(&fs::read(ICON).expect("reading the icon"))).expect("writing icon.res");
    println!("cargo:rustc-link-arg-bins={}", resources.display());
    let folder = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", Path::new(&folder).join(MANIFEST).display());
    // The manifest carries its own trustInfo; stop the linker from adding a second one.
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
}

/// A compiled resource file (.res) with the pictures of the .ico file `ico`, and the icon that lists them as number 1.
/// Written here because the resource compiler, unlike the linker, is not always installed with Rust's needs.
fn icon_resources(ico: &[u8]) -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    const ENTRY: usize = 16;
    let long = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().expect("four bytes")) as usize;
    let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
    // Every .res file opens with an empty resource.
    let mut out = resource(0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let entry = 6 + i * ENTRY;
        let (size, start) = (long(entry + 8), long(entry + 12));
        let id = i as u16 + 1;
        out.extend(resource(RT_ICON, id, &ico[start..start + size]));
        // The list names each picture by its id where the file has its place.
        group.extend(&ico[entry..entry + 12]);
        group.extend(id.to_le_bytes());
    }
    out.extend(resource(RT_GROUP_ICON, 1, &group));
    out
}

/// One resource with its header, padded to a multiple of four bytes.
fn resource(kind: u16, id: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + data.len().next_multiple_of(4));
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    // 0xFFFF: a number follows, not a name.
    for part in [0xFFFF, kind, 0xFFFF, id] {
        out.extend(part.to_le_bytes());
    }
    // Data version, memory flags, language, version and characteristics: none matter to Windows today.
    out.extend([0; 16]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
    out
}
