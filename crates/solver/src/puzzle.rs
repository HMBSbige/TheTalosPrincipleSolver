use std::{error::Error, fmt};

use crate::{Infeasibility, Piece, invariant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Puzzle {
    rows: u8,
    cols: u8,
    counts: [u8; 7],
}

impl Puzzle {
    pub const MAX_AREA: usize = 128;

    /// `counts` 按 [`Piece::ALL`] 的顺序。
    ///
    /// # Errors
    /// 见 [`PuzzleError`]。
    pub const fn new(rows: u8, cols: u8, counts: [u8; 7]) -> Result<Self, PuzzleError> {
        let area = rows as usize * cols as usize;
        let mut pieces = 0;
        let mut i = 0;
        while i < counts.len() {
            pieces += counts[i] as usize;
            i += 1;
        }
        if area == 0 {
            Err(PuzzleError::EmptyBoard)
        } else if area > Self::MAX_AREA {
            Err(PuzzleError::BoardTooLarge { area })
        } else if area != 4 * pieces {
            Err(PuzzleError::AreaMismatch {
                area,
                piece_area: 4 * pieces,
            })
        } else {
            Ok(Self { rows, cols, counts })
        }
    }

    #[must_use]
    pub const fn rows(&self) -> u8 {
        self.rows
    }

    #[must_use]
    pub const fn cols(&self) -> u8 {
        self.cols
    }

    #[must_use]
    pub const fn area(&self) -> usize {
        self.rows as usize * self.cols as usize
    }

    #[must_use]
    pub const fn count(&self, piece: Piece) -> u8 {
        self.counts[piece as usize]
    }

    #[must_use]
    pub const fn counts(&self) -> [u8; 7] {
        self.counts
    }

    /// 不经搜索即可证明无解的原因；`None` 不代表有解
    #[must_use]
    pub fn infeasibility(&self) -> Option<Infeasibility> {
        invariant::check(self).err()
    }
}

/// 形如 `8x8 I5J0L1O5S2T2Z1`。
impl fmt::Display for Puzzle {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}x{} ", self.rows, self.cols)?;
        Piece::ALL
            .iter()
            .try_for_each(|&piece| write!(f, "{piece}{}", self.count(piece)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PuzzleError {
    EmptyBoard,
    BoardTooLarge { area: usize },
    AreaMismatch { area: usize, piece_area: usize },
}

impl fmt::Display for PuzzleError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Self::EmptyBoard => f.write_str("the board has no cells"),
            Self::BoardTooLarge { area } => write!(
                f,
                "the board has {area} cells, at most {} are supported",
                Puzzle::MAX_AREA
            ),
            Self::AreaMismatch { area, piece_area } => {
                write!(
                    f,
                    "the board has {area} cells but the pieces cover {piece_area}"
                )
            }
        }
    }
}

impl Error for PuzzleError {}
