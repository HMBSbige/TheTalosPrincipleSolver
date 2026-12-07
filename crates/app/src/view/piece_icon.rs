use eframe::egui::{self, Rect, Response, Sense, Vec2, vec2};
use talos_solver::Piece;

use super::palette;

pub(crate) fn piece_icon(ui: &mut egui::Ui, piece: Piece) -> Response {
    let cell = (ui.spacing().interact_size.y / 2.0).floor();
    let (rect, response) = ui.allocate_exact_size(vec2(4.0, 2.0) * cell, Sense::hover());
    let cells = piece.cells();
    let extent = cells.iter().fold(Vec2::ZERO, |size, &(r, c)| {
        size.max(vec2(f32::from(c) + 1.0, f32::from(r) + 1.0))
    });
    let origin = rect.center() - extent * cell / 2.0;
    let painter = ui.painter();
    for (r, c) in cells {
        let min = origin + vec2(f32::from(c), f32::from(r)) * cell;
        let square = Rect::from_min_size(min, Vec2::splat(cell)).shrink(0.75);
        painter.rect_filled(square, 2.0, palette::color(piece));
    }
    response
}
