//! Lienzo: editor de diagramas y pizarra en Rust.
//!
//! Corre como app de escritorio (`cargo run`) o en el navegador (`trunk serve`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod export;
mod history;
mod model;
mod platform;
mod view;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lienzo")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Lienzo",
        options,
        Box::new(|cc| Ok(Box::new(app::DiagramApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    eframe::WebLogger::init(log::LevelFilter::Debug).ok();
    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("sin window")
            .document()
            .expect("sin document");
        let canvas = document
            .get_element_by_id("lienzo_canvas")
            .expect("no se encontró #lienzo_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("#lienzo_canvas no es un canvas");

        let result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(app::DiagramApp::new(cc)))),
            )
            .await;

        if let Some(loading) = document.get_element_by_id("loading") {
            match result {
                Ok(_) => loading.remove(),
                Err(e) => {
                    loading.set_inner_html("No se pudo iniciar Lienzo. Revisá la consola.");
                    panic!("Error al iniciar eframe: {e:?}");
                }
            }
        }
    });
}
