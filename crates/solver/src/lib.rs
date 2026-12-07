//! 《塔罗斯的法则》四格骨牌谜题的精确求解器：用给定数量的七种四格骨牌恰好铺满 R×C 棋盘，
//! 块可以旋转、不能镜像。
//!
//! ```
//! use talos_solver::{Monitor, Outcome, Puzzle, solve};
//!
//! let puzzle = Puzzle::new(8, 8, [5, 0, 1, 5, 2, 2, 1])?;
//! let Outcome::Solved(tiling) = solve(&puzzle, &Monitor::new()) else {
//!     panic!("the default puzzle is solvable");
//! };
//! assert!(tiling.is_complete());
//! # Ok::<(), talos_solver::PuzzleError>(())
//! ```
//!

mod engine;
mod invariant;
mod monitor;
mod piece;
mod puzzle;
mod tiling;

pub use invariant::Infeasibility;
pub use monitor::Monitor;
pub use piece::Piece;
pub use puzzle::{Puzzle, PuzzleError};
pub use tiling::{Outcome, Placement, Tiling};

/// 求解谜题。可在任意线程调用，阻塞到得出结论或被取消为止。
///
/// 结果是确定的：同一谜题总得到同一个解，与机器的核心数无关。
#[must_use]
pub fn solve(puzzle: &Puzzle, monitor: &Monitor) -> Outcome {
    if monitor.is_cancelled() {
        Outcome::Cancelled
    } else if puzzle.infeasibility().is_some() {
        Outcome::Unsolvable
    } else {
        engine::solve(puzzle, monitor)
    }
}
