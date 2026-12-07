use eframe::egui::{self, Color32, DragValue, RichText, vec2};
use talos_solver::Piece;

use super::{piece_icon::piece_icon, text};
use crate::{
    model::{Assessment, Input},
    session::{Session, Verdict},
};

pub(crate) enum Action {
    Start,
    Stop,
}

const DRAG_SPEED: f64 = 0.1;

pub(crate) fn input_form(ui: &mut egui::Ui, input: &mut Input, enabled: bool) {
    ui.add_enabled_ui(enabled, |ui| {
        section(ui, "棋盘");
        ui.horizontal(|ui| {
            let side = 1..=Input::MAX_SIDE;
            ui.add(
                DragValue::new(&mut input.rows)
                    .range(side.clone())
                    .speed(DRAG_SPEED)
                    .suffix(" 行"),
            );
            ui.label("×");
            ui.add(
                DragValue::new(&mut input.cols)
                    .range(side)
                    .speed(DRAG_SPEED)
                    .suffix(" 列"),
            );
        });

        section(ui, "方块");
        egui::Grid::new("piece_counts")
            .num_columns(3)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                for (piece, count) in Piece::ALL.into_iter().zip(&mut input.counts) {
                    piece_icon(ui, piece);
                    ui.strong(piece.name());
                    ui.add(
                        DragValue::new(count)
                            .range(0..=Input::MAX_COUNT)
                            .speed(DRAG_SPEED)
                            .suffix(" 块"),
                    );
                    ui.end_row();
                }
            });
    });
}

pub(crate) fn assessment(ui: &mut egui::Ui, input: &Input, assessment: &Assessment) {
    ui.add_space(8.0);
    let area = usize::from(input.rows) * usize::from(input.cols);
    ui.weak(format!("棋盘 {area} 格，方块共 {} 块", input.pieces()));
    let visuals = ui.visuals();
    let color = match assessment {
        Assessment::Invalid(_) => visuals.error_fg_color,
        Assessment::Infeasible(..) => visuals.warn_fg_color,
        Assessment::Plausible(_) => success_color(visuals),
    };
    ui.label(RichText::new(text::assessment(assessment)).color(color));
}

pub(crate) fn run_button(ui: &mut egui::Ui, solving: bool, ready: bool) -> Option<Action> {
    ui.add_space(12.0);
    let (label, action) = if solving {
        ("停止", Action::Stop)
    } else {
        ("开始求解", Action::Start)
    };
    let button = egui::Button::new(RichText::new(label).size(16.0));
    // add_sized 的居中布局让文字居中；Button::min_size 会把文字留在左侧
    ui.add_enabled_ui(solving || ready, |ui| {
        ui.add_sized(vec2(ui.available_width(), 36.0), button)
    })
    .inner
    .on_disabled_hover_text("请先修正输入")
    .clicked()
    .then_some(action)
}

pub(crate) fn status(ui: &mut egui::Ui, session: &Session) {
    section(ui, "状态");
    egui::Grid::new("status")
        .num_columns(2)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            ui.weak("结果");
            match session {
                Session::Idle => {
                    ui.label("尚未开始");
                }
                // 不用 Spinner：它每帧请求重绘，会让节流失效
                Session::Solving { .. } => {
                    ui.label("求解中…");
                }
                Session::Finished(report) => {
                    let color = verdict_color(ui.visuals(), report.verdict);
                    ui.label(
                        RichText::new(text::verdict(report.verdict))
                            .strong()
                            .color(color),
                    );
                }
            }
            ui.end_row();

            if let Some(progress) = session.progress() {
                ui.weak("用时");
                ui.monospace(text::duration(progress.elapsed));
                ui.end_row();
                ui.weak("节点");
                ui.monospace(text::count(progress.nodes));
                ui.end_row();
                ui.weak("速率");
                ui.monospace(text::rate(progress.nodes, progress.elapsed));
                ui.end_row();
            }
        });
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(title).strong().size(15.0));
    ui.add_space(4.0);
}

fn success_color(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_rgb(110, 200, 130)
    } else {
        Color32::from_rgb(30, 130, 60)
    }
}

fn verdict_color(visuals: &egui::Visuals, verdict: Verdict) -> Color32 {
    match verdict {
        Verdict::Solved => success_color(visuals),
        Verdict::Unsolvable => visuals.warn_fg_color,
        Verdict::Cancelled => visuals.weak_text_color(),
        Verdict::Crashed => visuals.error_fg_color,
    }
}
