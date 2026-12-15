//! Compiles the Slint UI and turns Pip's head (ui/mascot/tray-*.svg) into
//! multi-size .ico files, embedded as Windows resources: 1 = active (also the
//! exe's icon), 2 = paused.

use std::path::{Path, PathBuf};

const ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

fn main() {
    slint_build::compile_with_config(
        "ui/app.slint",
        slint_build::CompilerConfiguration::new()
            .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles),
    )
    .expect("Slint build failed");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let active = out.join("tray-active.ico");
    let paused = out.join("tray-paused.ico");
    write_ico(Path::new("ui/mascot/tray-active.svg"), &active);
    write_ico(Path::new("ui/mascot/tray-paused.svg"), &paused);
    println!("cargo:rerun-if-changed=ui/mascot/tray-active.svg");
    println!("cargo:rerun-if-changed=ui/mascot/tray-paused.svg");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let rc = out.join("icons.rc");
        let esc = |p: &Path| p.display().to_string().replace('\\', "\\\\");
        std::fs::write(&rc, format!("1 ICON \"{}\"\n2 ICON \"{}\"\n", esc(&active), esc(&paused))).unwrap();
        embed_resource::compile(&rc, embed_resource::NONE).manifest_required().unwrap();
    }
}

/// Render an SVG at each icon size and pack the PNGs into one .ico file.
fn write_ico(svg: &Path, ico: &Path) {
    let data = std::fs::read(svg).unwrap();
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).unwrap();
    let pngs: Vec<Vec<u8>> = ICON_SIZES
        .iter()
        .map(|&s| {
            let mut pix = resvg::tiny_skia::Pixmap::new(s, s).unwrap();
            let size = tree.size();
            let k = s as f32 / size.width().max(size.height());
            resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
            pix.encode_png().unwrap()
        })
        .collect();

    let mut f = Vec::new();
    f.extend_from_slice(&[0, 0, 1, 0]);
    f.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (png, &s) in pngs.iter().zip(&ICON_SIZES) {
        let b = if s >= 256 { 0 } else { s as u8 };
        f.extend_from_slice(&[b, b, 0, 0, 1, 0, 32, 0]);
        f.extend_from_slice(&(png.len() as u32).to_le_bytes());
        f.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        f.extend_from_slice(png);
    }
    std::fs::write(ico, f).unwrap();
}
