use eframe::egui::Color32;
use talos_solver::Piece;

/// 原程序的配色
pub(crate) const fn color(piece: Piece) -> Color32 {
    match piece {
        Piece::I => Color32::from_rgb(255, 255, 0),  // Yellow
        Piece::J => Color32::from_rgb(0, 255, 255),  // Aqua
        Piece::L => Color32::from_rgb(255, 0, 255),  // Fuchsia
        Piece::O => Color32::from_rgb(255, 0, 0),    // Red
        Piece::S => Color32::from_rgb(60, 179, 113), // MediumSeaGreen
        Piece::T => Color32::from_rgb(0, 250, 154),  // MediumSpringGreen
        Piece::Z => Color32::from_rgb(0, 191, 255),  // DeepSkyBlue
    }
}
