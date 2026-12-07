use std::time::Duration;

use talos_solver::{Outcome, Puzzle, Tiling};

use crate::solve_task::{Finished, Poll, SolveTask};

#[derive(Default)]
pub(crate) enum Session {
    #[default]
    Idle,
    Solving {
        task: SolveTask,
        preview: Option<Tiling>,
    },
    Finished(Report),
}

pub(crate) struct Report {
    pub(crate) puzzle: Puzzle,
    pub(crate) verdict: Verdict,
    pub(crate) elapsed: Duration,
    pub(crate) nodes: u64,
    /// 有解时是解；取消时是最后一份快照。
    pub(crate) tiling: Option<Tiling>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Solved,
    Unsolvable,
    Cancelled,
    Crashed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Progress {
    pub(crate) elapsed: Duration,
    pub(crate) nodes: u64,
}

impl Session {
    /// 开始求解；正在进行的求解会先被取消并回收。
    pub(crate) fn start(&mut self, puzzle: Puzzle, wake: impl FnOnce() + Send + 'static) {
        // 先回收旧线程再启动新线程，两次搜索不会争抢核心
        *self = Self::Idle;
        *self = Self::Solving {
            task: SolveTask::spawn(puzzle, wake),
            preview: None,
        };
    }

    pub(crate) fn stop(&self) {
        if let Self::Solving { task, .. } = self {
            task.cancel();
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::Idle;
    }

    pub(crate) const fn is_solving(&self) -> bool {
        matches!(self, Self::Solving { .. })
    }

    /// 每帧调用一次：取走结果或最新快照。
    pub(crate) fn update(&mut self) {
        let Self::Solving { task, preview } = self else {
            return;
        };
        let (verdict, elapsed, tiling) = match task.poll() {
            Poll::Running => {
                if let Some(latest) = task.preview() {
                    *preview = Some(latest);
                }
                return;
            }
            Poll::Done(Finished { outcome, elapsed }) => match outcome {
                Outcome::Solved(solution) => (Verdict::Solved, elapsed, Some(solution)),
                Outcome::Unsolvable => (Verdict::Unsolvable, elapsed, None),
                Outcome::Cancelled => (Verdict::Cancelled, elapsed, preview.take()),
            },
            Poll::Panicked => (Verdict::Crashed, task.elapsed(), None),
        };
        let report = Report {
            puzzle: *task.puzzle(),
            verdict,
            elapsed,
            nodes: task.nodes(),
            tiling,
        };
        *self = Self::Finished(report);
    }

    pub(crate) fn progress(&self) -> Option<Progress> {
        match self {
            Self::Idle => None,
            Self::Solving { task, .. } => Some(Progress {
                elapsed: task.elapsed(),
                nodes: task.nodes(),
            }),
            Self::Finished(report) => Some(Progress {
                elapsed: report.elapsed,
                nodes: report.nodes,
            }),
        }
    }

    pub(crate) fn board(&self) -> Option<(Puzzle, Option<&Tiling>)> {
        match self {
            Self::Idle => None,
            Self::Solving { task, preview } => Some((*task.puzzle(), preview.as_ref())),
            Self::Finished(report) => Some((report.puzzle, report.tiling.as_ref())),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    fn finish(session: &mut Session) -> &Report {
        while session.is_solving() {
            session.update();
            thread::yield_now();
        }
        match session {
            Session::Finished(report) => report,
            _ => unreachable!("a finished solve leaves a report"),
        }
    }

    #[test]
    fn solved_report_carries_the_solution() {
        let puzzle = Puzzle::new(8, 8, [5, 0, 1, 5, 2, 2, 1]).expect("valid puzzle");
        let mut session = Session::default();
        session.start(puzzle, || {});
        let report = finish(&mut session);
        assert_eq!(report.verdict, Verdict::Solved);
        assert_eq!(report.puzzle, puzzle);
        assert!(report.tiling.as_ref().is_some_and(Tiling::is_complete));
    }

    #[test]
    fn stop_reports_cancelled() {
        let puzzle = Puzzle::new(9, 12, [3, 0, 0, 5, 3, 2, 14]).expect("valid puzzle");
        let mut session = Session::default();
        session.start(puzzle, || {});
        session.stop();
        assert_eq!(finish(&mut session).verdict, Verdict::Cancelled);
        session.reset();
        assert!(session.progress().is_none());
    }
}
