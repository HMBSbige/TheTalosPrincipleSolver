use std::sync::Arc;

use eframe::egui;
use egui_system_font_provider::SystemFontProvider;

/// 固定简体中文 locale，否则英文、日文系统上汉字会取到日文字形
pub(crate) fn install(ctx: &egui::Context) {
    ctx.add_font_provider(Arc::new(
        SystemFontProvider::new().with_locale(Some("zh-Hans")),
    ));
}
