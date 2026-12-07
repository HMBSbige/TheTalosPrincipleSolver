use eframe::egui::{
    self, Color32, Mesh, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, emath::GuiRounding, pos2,
    vec2,
};
use talos_solver::Tiling;

use super::palette;

pub(crate) fn show(ui: &mut egui::Ui, rows: u8, cols: u8, tiling: Option<&Tiling>) {
    let available = ui.available_size();
    let (response, painter) = ui.allocate_painter(available, Sense::hover());
    // 格子边长和缝宽都取整到物理像素，任何缩放比例下格线与缝都落在像素边界上
    let ppp = painter.pixels_per_point();
    let (rows_f, cols_f) = (f32::from(rows), f32::from(cols));
    let cell = (available.x * ppp / cols_f)
        .min(available.y * ppp / rows_f)
        .floor()
        .max(4.0)
        / ppp;
    let size = vec2(cols_f, rows_f) * cell;
    let board = Rect::from_min_size(
        (response.rect.center() - size / 2.0).round_to_pixels(ppp),
        size,
    );
    let x = |col: u8| board.left() + f32::from(col) * cell;
    let y = |row: u8| board.top() + f32::from(row) * cell;

    let visuals = ui.visuals();
    let grid = Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color);
    painter.rect_filled(board, 0.0, visuals.extreme_bg_color);
    let grid_lines = |stroke: Stroke| {
        for row in 1..rows {
            painter.hline(
                board.x_range(),
                painter.round_to_pixel_center(y(row)),
                stroke,
            );
        }
        for col in 1..cols {
            painter.vline(
                painter.round_to_pixel_center(x(col)),
                board.y_range(),
                stroke,
            );
        }
    };
    grid_lines(grid);

    if let Some(tiling) = tiling {
        let owner = |row: u8, col: u8| tiling.placement_at(row, col);
        for row in 0..rows {
            for col in 0..cols {
                if let Some(i) = owner(row, col) {
                    let rect = Rect::from_min_size(pos2(x(col), y(row)), Vec2::splat(cell));
                    painter.rect_filled(rect, 0.0, palette::color(tiling.placements()[i].piece));
                }
            }
        }
        // 块内的格线：在块的颜色上压暗一点，空格上几乎看不出
        grid_lines(Stroke::new(1.0, Color32::from_black_alpha(40)));

        // 缝两端各延长半个缝宽，横竖缝在拐角处才连成一片；缝宽取偶数个物理像素，外沿在拐角处重合
        // 用网格而不是 rect_filled / line_segment：细分器会把细矩形当成线段，端点按像素中心取整后横竖对不齐
        let half = ((cell / 20.0).clamp(1.0, 3.0) * ppp).round().max(1.0) / ppp;
        let mut gaps = Mesh::default();
        let mut gap = |from: Pos2, to: Pos2| {
            let rect = Rect::from_two_pos(from, to).expand(half).intersect(board);
            gaps.add_colored_rect(rect, visuals.panel_fill);
        };
        for row in 1..rows {
            for col in 0..cols {
                if owner(row - 1, col) != owner(row, col) {
                    gap(pos2(x(col), y(row)), pos2(x(col + 1), y(row)));
                }
            }
        }
        for col in 1..cols {
            for row in 0..rows {
                if owner(row, col - 1) != owner(row, col) {
                    gap(pos2(x(col), y(row)), pos2(x(col), y(row + 1)));
                }
            }
        }
        painter.add(gaps);
    }

    painter.rect_stroke(board, 0.0, grid, StrokeKind::Outside);
}
