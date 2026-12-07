// debug 构建保留控制台，便于看 panic 信息
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;
mod model;
mod session;
mod solve_task;
mod view;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("塔罗斯的法则 解谜器")
            .with_inner_size([960.0, 640.0])
            // 左侧面板要整个放得下，否则求解结论落在滚动区外，而滚动条不悬停时是隐藏的
            .with_min_inner_size([640.0, 600.0])
            .with_icon(window_icon()),
        // 由 fonts::install 代替，它固定了简体中文 locale
        system_font_fallback: false,
        ..Default::default()
    };
    // 应用名同时决定持久化目录，所以用稳定的 ASCII 名称；中文标题由 with_title 设置
    eframe::run_native(
        "TheTalosPrincipleSolver",
        options,
        Box::new(|cc| Ok(Box::new(app::SolverApp::new(cc)))),
    )
}

fn window_icon() -> egui::IconData {
    let image = image::load_from_memory_with_format(
        include_bytes!("../assets/icon.ico"),
        image::ImageFormat::Ico,
    )
    .expect("embedded icon is a valid ICO")
    .into_rgba8();
    egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}
