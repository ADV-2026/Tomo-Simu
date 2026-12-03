//! Simple Tomography Simulator - a Rust/egui take on the LabVIEW tomography example.
//!
//! Desktop:  cargo run --release
//! Web:      trunk serve --release      (needs `rustup target add wasm32-unknown-unknown` and `cargo install trunk`)

mod app;
mod sim;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([980.0, 760.0])
            .with_min_inner_size([520.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Simple Tomography Simulator",
        options,
        Box::new(|_cc| Ok(Box::new(app::TomoApp::default()))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document")
            .get_element_by_id("the_canvas_id")
            .expect("canvas `the_canvas_id` not found in index.html")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("`the_canvas_id` is not a canvas");

        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|_cc| Ok(Box::new(app::TomoApp::default()))),
            )
            .await
            .expect("failed to start eframe");
    });
}
