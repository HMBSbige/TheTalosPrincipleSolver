use serde::{Deserialize, Serialize};
use talos_solver::{Infeasibility, Puzzle, PuzzleError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Input {
    pub(crate) rows: u8,
    pub(crate) cols: u8,
    /// 按 [`talos_solver::Piece::ALL`] 的顺序。
    pub(crate) counts: [u8; 7],
}

impl Input {
    /// 1 行或 1 列时最长的棋盘；面积超限由预检提示
    pub(crate) const MAX_SIDE: u8 = 128;
    /// 单用一种块铺满最大棋盘所需的数量
    pub(crate) const MAX_COUNT: u8 = 32;

    pub(crate) fn pieces(&self) -> usize {
        self.counts.iter().copied().map(usize::from).sum()
    }

    pub(crate) fn assess(&self) -> Assessment {
        match Puzzle::new(self.rows, self.cols, self.counts) {
            Err(error) => Assessment::Invalid(error),
            Ok(puzzle) => match puzzle.infeasibility() {
                Some(reason) => Assessment::Infeasible(puzzle, reason),
                None => Assessment::Plausible(puzzle),
            },
        }
    }
}

/// 原程序的默认谜题
impl Default for Input {
    fn default() -> Self {
        Self {
            rows: 8,
            cols: 8,
            counts: [5, 0, 1, 5, 2, 2, 1],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Assessment {
    Invalid(PuzzleError),
    Infeasible(Puzzle, Infeasibility),
    Plausible(Puzzle),
}

impl Assessment {
    pub(crate) const fn puzzle(&self) -> Option<Puzzle> {
        match *self {
            Self::Invalid(_) => None,
            Self::Infeasible(puzzle, _) | Self::Plausible(puzzle) => Some(puzzle),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assessment_distinguishes_invalid_and_infeasible() {
        let input = |rows, cols, counts| Input { rows, cols, counts }.assess();
        assert_eq!(
            input(8, 8, [5, 0, 1, 5, 2, 2, 0]),
            Assessment::Invalid(PuzzleError::AreaMismatch {
                area: 64,
                piece_area: 60
            })
        );
        assert!(matches!(
            input(8, 8, [5, 0, 1, 5, 2, 1, 2]),
            Assessment::Infeasible(_, Infeasibility::CheckerboardParity)
        ));
    }
}
