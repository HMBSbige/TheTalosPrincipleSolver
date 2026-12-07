use std::fmt;

use crate::Piece;

/// 一块已放下的块：种类与它覆盖的四个 `(行, 列)` 格子（按行优先排序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placement {
    pub piece: Piece,
    pub cells: [(u8, u8); 4],
}

/// 棋盘上的一组摆放：求解得到的完整铺法，或搜索途中的部分快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tiling {
    rows: u8,
    cols: u8,
    placements: Vec<Placement>,
    /// 行优先，每格所属摆放在 `placements` 中的下标。
    owners: Box<[Option<u8>]>,
}

impl Tiling {
    pub(crate) fn new(rows: u8, cols: u8, placements: Vec<Placement>) -> Self {
        let mut owners = vec![None; usize::from(rows) * usize::from(cols)].into_boxed_slice();
        for (i, placement) in (0..).zip(&placements) {
            for &(r, c) in &placement.cells {
                owners[usize::from(r) * usize::from(cols) + usize::from(c)] = Some(i);
            }
        }
        Self {
            rows,
            cols,
            placements,
            owners,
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
    pub fn placements(&self) -> &[Placement] {
        &self.placements
    }

    #[must_use]
    pub fn placement_at(&self, row: u8, col: u8) -> Option<usize> {
        if row >= self.rows || col >= self.cols {
            return None;
        }
        self.owners[usize::from(row) * usize::from(self.cols) + usize::from(col)].map(usize::from)
    }

    #[must_use]
    pub fn piece_at(&self, row: u8, col: u8) -> Option<Piece> {
        self.placement_at(row, col)
            .map(|i| self.placements[i].piece)
    }

    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.owners.iter().all(Option::is_some)
    }
}

/// 每行一行字符，用块的字母表示格子，空格子为 `.`。
impl fmt::Display for Tiling {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for row in 0..self.rows {
            for col in 0..self.cols {
                f.write_str(self.piece_at(row, col).map_or(".", Piece::name))?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Solved(Tiling),
    Unsolvable,
    Cancelled,
}
