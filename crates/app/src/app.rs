use std::time::Duration;

use eframe::egui;

use crate::{
    fonts,
    model::Input,
    session::Session,
    view::{
        board,
        controls::{self, Action},
    },
};

const LIVE_INTERVAL: Duration = Duration::from_millis(33);

pub(crate) struct SolverApp {
    input: Input,
    /// 应用退出时随 `SolverApp` 一起 drop，正在进行的求解随之取消并回收。
    session: Session,
}

impl SolverApp {
    pub(crate) fn new(cc: &eframe::CreationContext) -> Self {
        fonts::install(&cc.egui_ctx);
        let input = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, eframe::APP_KEY))
            .unwrap_or_default();
        Self {
            input,
            session: Session::default(),
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let solving = self.session.is_solving();
        let before = self.input;
        controls::input_form(ui, &mut self.input, !solving);
        if self.input != before {
            // 旧结果不再对应当前输入
            self.session.reset();
        }

        let assessment = self.input.assess();
        controls::assessment(ui, &self.input, &assessment);
        let puzzle = assessment.puzzle();
        match controls::run_button(ui, solving, puzzle.is_some()) {
            Some(Action::Start) if let Some(puzzle) = puzzle => {
                let ctx = ui.ctx().clone();
                self.session.start(puzzle, move || ctx.request_repaint());
            }
            Some(Action::Stop) => self.session.stop(),
            _ => {}
        }
        controls::status(ui, &self.session);
    }
}

impl eframe::App for SolverApp {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.session.update();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let panel_frame = egui::Frame::side_top_panel(ui.style()).inner_margin(16);
        egui::Panel::left("controls")
            .resizable(false)
            .exact_size(260.0)
            .frame(panel_frame)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(24))
            .show(ui, |ui| match self.session.board() {
                Some((puzzle, tiling)) => board::show(ui, puzzle.rows(), puzzle.cols(), tiling),
                None => board::show(ui, self.input.rows, self.input.cols, None),
            });
        // 放在 ui 末尾而不是 logic 里，点击开始的那一帧就能排上
        if self.session.is_solving() {
            ui.request_repaint_after(LIVE_INTERVAL);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.input);
    }
}
