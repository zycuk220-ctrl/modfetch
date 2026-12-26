#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use eframe::egui::{IconData, ViewportBuilder};
use modfetch::app::App;

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn load_icon() -> Option<Arc<IconData>> {
    let decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => bytes
            .chunks_exact(3)
            .flat_map(|px| [px[0], px[1], px[2], 255])
            .collect(),
        _ => return None,
    };
    Some(Arc::new(IconData {
        rgba,
        width: info.width,
        height: info.height,
    }))
}

fn main() -> eframe::Result<()> {
    let mut viewport = ViewportBuilder::default()
        .with_title("Modfetch")
        .with_app_id("modfetch")
        .with_inner_size([980.0, 720.0])
        .with_min_inner_size([800.0, 600.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Modfetch",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
