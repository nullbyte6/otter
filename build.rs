//! Compiles the Slint interface and embeds the application icon.

use std::path::PathBuf;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

/// Sides of the images stored in the icon, in pixels.
const ICON_SIDES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// Generates the Rust bindings for the main window and the icon of the executable.
fn main() {
    slint_build::compile("ui/app.slint").expect("the Slint interface must compile");
    embed_icon();
}

/// Renders the drawing of the icon into an ICO file and embeds it in the executable.
fn embed_icon() {
    println!("cargo:rerun-if-changed=assets/icon.svg");
    let drawing: String =
        std::fs::read_to_string("assets/icon.svg").expect("the icon drawing must exist");
    let tree: Tree =
        Tree::from_str(&drawing, &Options::default()).expect("the icon must be valid SVG");
    let icon: PathBuf = std::env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .expect("Cargo sets the output folder")
        .join("icon.ico");
    std::fs::write(&icon, icon_file(&tree)).expect("the output folder must be writable");
    winresource::WindowsResource::new()
        .set_icon(
            icon.to_str()
                .expect("the output folder must be valid UTF-8"),
        )
        .compile()
        .expect("the application icon must be embedded");
}

/// Content of an ICO file holding the drawing at every size.
fn icon_file(tree: &Tree) -> Vec<u8> {
    let images: Vec<Vec<u8>> = ICON_SIDES
        .iter()
        .map(|side: &u32| png(tree, *side))
        .collect();
    let mut file: Vec<u8> = [0_u16, 1, ICON_SIDES.len() as u16]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut offset: usize = 6 + 16 * ICON_SIDES.len();
    for (side, image) in ICON_SIDES.iter().zip(&images) {
        let side: u8 = u8::try_from(*side).unwrap_or(0);
        file.extend([side, side, 0, 0, 1, 0, 32, 0]);
        file.extend((image.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    file.extend(images.into_iter().flatten());
    file
}

/// The drawing as a square PNG image.
fn png(tree: &Tree, side: u32) -> Vec<u8> {
    let mut pixmap: Pixmap = Pixmap::new(side, side).expect("the icon sides are not zero");
    let scale: f32 = side as f32 / tree.size().width();
    resvg::render(
        tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().expect("the icon must encode as PNG")
}
