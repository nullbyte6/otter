//! Compiles the Slint interface.

/// Generates the Rust bindings for the main window.
fn main() {
    slint_build::compile("ui/app.slint").expect("the Slint interface must compile");
}
