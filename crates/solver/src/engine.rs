mod bits;
mod board;
mod memo;
mod parallel;
mod problem;
mod search;

use crate::{Monitor, Outcome, Puzzle};
use problem::Problem;

/// 按格数选位宽：不超过 64 格时 u64 比 u128 快 25–30%。
pub(crate) fn solve(puzzle: &Puzzle, monitor: &Monitor) -> Outcome {
    if puzzle.area() <= 64 {
        parallel::solve(&Problem::<u64>::new(puzzle), monitor)
    } else {
        parallel::solve(&Problem::<u128>::new(puzzle), monitor)
    }
}
