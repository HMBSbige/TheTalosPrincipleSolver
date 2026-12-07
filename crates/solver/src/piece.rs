use std::{fmt, iter};

/// 七种四格骨牌。块只能旋转、不能镜像，所以 `J` 与 `L`、`S` 与 `Z` 是不同的块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Piece {
    I,
    J,
    L,
    O,
    S,
    T,
    Z,
}

pub(crate) type Shape = [(u8, u8); 4];

impl Piece {
    /// 全部块种类；各类数量数组（如 [`Puzzle::counts`](crate::Puzzle::counts)）按这个顺序排列。
    pub const ALL: [Self; 7] = [
        Self::I,
        Self::J,
        Self::L,
        Self::O,
        Self::S,
        Self::T,
        Self::Z,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        ["I", "J", "L", "O", "S", "T", "Z"][self as usize]
    }

    /// 基本朝向的 `(行, 列)` 格子，按行优先排序；其余朝向都由它旋转得到。
    #[must_use]
    pub const fn cells(self) -> [(u8, u8); 4] {
        match self {
            Self::I => [(0, 0), (0, 1), (0, 2), (0, 3)],
            Self::J => [(0, 0), (0, 1), (0, 2), (1, 2)],
            Self::L => [(0, 0), (0, 1), (0, 2), (1, 0)],
            Self::O => [(0, 0), (0, 1), (1, 0), (1, 1)],
            Self::S => [(0, 1), (0, 2), (1, 0), (1, 1)],
            Self::T => [(0, 0), (0, 1), (0, 2), (1, 1)],
            Self::Z => [(0, 0), (0, 1), (1, 1), (1, 2)],
        }
    }

    /// 互不相同的朝向，从基本朝向开始依次顺时针旋转，均贴靠左上角并按行优先排序。
    pub(crate) fn orientations(self) -> impl Iterator<Item = Shape> {
        let base = self.cells();
        iter::once(base).chain(
            iter::successors(Some(rotate(base)), |&shape| Some(rotate(shape)))
                .take_while(move |&shape| shape != base),
        )
    }

    /// 所有左上角行、列都小于 `limit` 且整块落在 `rows`×`cols` 棋盘内的摆法。
    ///
    /// `limit` 取模数时，结果恰好覆盖棋盘上出现的每种左上角剩余类。
    pub(crate) fn placements(self, rows: u8, cols: u8, limit: u8) -> impl Iterator<Item = Shape> {
        self.orientations().flat_map(move |shape| {
            let (height, width) = extent(shape);
            let corners =
                |side: u8, size: u8| side.checked_sub(size).map_or(0, |d| (d + 1).min(limit));
            let (row_corners, col_corners) = (corners(rows, height), corners(cols, width));
            (0..row_corners).flat_map(move |r0| {
                (0..col_corners).map(move |c0| shape.map(|(r, c)| (r0 + r, c0 + c)))
            })
        })
    }
}

impl fmt::Display for Piece {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// 顺时针旋转 90°：(r, c) → (c, 最大行 − r)，结果仍贴靠左上角。
fn rotate(shape: Shape) -> Shape {
    let max_row = shape.iter().map(|&(r, _)| r).max().unwrap_or_default();
    let mut rotated = shape.map(|(r, c)| (c, max_row - r));
    rotated.sort_unstable();
    rotated
}

/// 形状的（高, 宽）。
fn extent(shape: Shape) -> (u8, u8) {
    shape
        .iter()
        .fold((0, 0), |(h, w), &(r, c)| (h.max(r + 1), w.max(c + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_counts() {
        let counts = Piece::ALL.map(|piece| piece.orientations().count());
        assert_eq!(counts, [2, 4, 4, 1, 2, 4, 2]);
    }

    #[test]
    fn orientations_are_rotations_only() {
        let all = |piece: Piece| piece.orientations().collect::<Vec<_>>();
        for (a, b) in [(Piece::J, Piece::L), (Piece::S, Piece::Z)] {
            assert!(all(a).iter().all(|shape| !all(b).contains(shape)));
        }
        for piece in Piece::ALL {
            assert!(all(piece).iter().all(|shape| shape.is_sorted()));
        }
    }

    #[test]
    fn placements_respect_board_and_limit() {
        // 2×5 棋盘：横 I 有 2 行 × 2 列个位置，竖 I 放不下
        assert_eq!(Piece::I.placements(2, 5, u8::MAX).count(), 4);
        assert_eq!(Piece::I.placements(2, 5, 1).count(), 1);
        assert_eq!(Piece::O.placements(1, 8, u8::MAX).count(), 0);
        for shape in Piece::T.placements(3, 4, u8::MAX) {
            assert!(shape.iter().all(|&(r, c)| r < 3 && c < 4));
        }
    }
}
