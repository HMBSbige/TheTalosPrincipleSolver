use super::bits::Bits;
use crate::{Piece, invariant::ColourSums, piece::Shape};

/// 位序以短边为快轴：列数不多于行数时第 i 位是 (i / cols, i % cols)，否则是 (i % rows, i / rows)。
/// 于是"第一个空格"分支的已填前沿宽度等于短边 W，已填格总落在第一个空格之后 3W 位以内，
/// 失败记忆的键因此能精确压进 u64，窄长棋盘上比行优先快几个数量级。
pub(crate) struct Board<B> {
    rows: u8,
    cols: u8,
    column_major: bool,
    /// 快轴长度 W。
    width: u32,
    full: B,
    /// 不在快轴起点 / 终点的格子，用于屏蔽快轴方向移位时的回绕。
    not_first: B,
    not_last: B,
    /// (r + c) 为偶数的格子。
    black: B,
    odd_col: B,
    odd_row: B,
    /// 按锚点（摆法的最低位）归档：锚点为 a、种类为 k 的摆法是 `masks[ranges[a][k]..ranges[a][k + 1]]`。
    ranges: Box<[[u16; 8]]>,
    masks: Box<[B]>,
}

impl<B: Bits> Board<B> {
    pub(crate) fn new(rows: u8, cols: u8) -> Self {
        let area = u32::from(rows) * u32::from(cols);
        assert!(
            area <= B::BITS,
            "{rows}x{cols} does not fit in {} bits",
            B::BITS
        );
        let mut board = Self {
            rows,
            cols,
            column_major: cols > rows,
            width: u32::from(rows.min(cols)),
            full: B::ZERO,
            not_first: B::ZERO,
            not_last: B::ZERO,
            black: B::ZERO,
            odd_col: B::ZERO,
            odd_row: B::ZERO,
            ranges: Box::default(),
            masks: Box::default(),
        };
        for i in 0..area {
            let bit = B::bit(i);
            let (r, c) = board.coords(i);
            board.full |= bit;
            if i % board.width != 0 {
                board.not_first |= bit;
            }
            if i % board.width != board.width - 1 {
                board.not_last |= bit;
            }
            if (r + c) % 2 == 0 {
                board.black |= bit;
            }
            if c % 2 == 1 {
                board.odd_col |= bit;
            }
            if r % 2 == 1 {
                board.odd_row |= bit;
            }
        }

        let mut placements: Vec<(u32, usize, B)> = Piece::ALL
            .into_iter()
            .flat_map(|piece| {
                piece
                    .placements(rows, cols, u8::MAX)
                    .map(move |shape| (piece, shape))
            })
            .map(|(piece, shape)| {
                let mask = board.mask(shape);
                (mask.trailing_zeros(), piece as usize, mask)
            })
            .collect();
        // 稳定排序：同一锚点、同一种类内保持朝向顺序
        placements.sort_by_key(|&(anchor, kind, _)| (anchor, kind));
        let start = |anchor: u32, kind: usize| {
            let index = placements.partition_point(|&(a, k, _)| (a, k) < (anchor, kind));
            u16::try_from(index).expect("at most 128 × 19 placements")
        };
        // 第 8 项（kind = 7）就是下一个锚点的起点
        board.ranges = (0..area)
            .map(|anchor| std::array::from_fn(|kind| start(anchor, kind)))
            .collect();
        board.masks = placements.iter().map(|&(_, _, mask)| mask).collect();
        board
    }

    pub(crate) const fn rows(&self) -> u8 {
        self.rows
    }

    pub(crate) const fn cols(&self) -> u8 {
        self.cols
    }

    pub(crate) const fn width(&self) -> u32 {
        self.width
    }

    pub(crate) const fn full(&self) -> B {
        self.full
    }

    #[inline]
    pub(crate) fn placements(&self, anchor: u32, kind: usize) -> &[B] {
        let range = &self.ranges[anchor as usize];
        &self.masks[usize::from(range[kind])..usize::from(range[kind + 1])]
    }

    /// `x` 加上它的四邻格；可能含棋盘外的高位，调用方与空格相与即可。
    #[inline]
    pub(crate) fn grow(&self, x: B) -> B {
        x | ((x << 1) & self.not_first)
            | ((x >> 1) & self.not_last)
            | (x << self.width)
            | (x >> self.width)
    }

    /// 放下 `piece` 后剩余空格 `rest` 的每个连通区域格数仍是 4 的倍数。
    ///
    /// 放之前 `piece` 所在区域的格数是 4 的倍数，其余区域不变，所以只需从新块的空邻格出发，
    /// 检查它拆出的各个区域；最后一个区域的格数由前面的推出，不必数完。
    #[inline]
    pub(crate) fn regions_ok(&self, rest: B, piece: B) -> bool {
        let mut pending = self.grow(piece) & rest;
        while pending != B::ZERO {
            let mut region = pending.isolate_lowest_one();
            loop {
                let grown = self.grow(region) & rest;
                if pending & !grown == B::ZERO {
                    return true;
                }
                if grown == region {
                    break;
                }
                region = grown;
            }
            if !region.count_ones().is_multiple_of(4) {
                return false;
            }
            pending &= !region;
        }
        true
    }

    pub(crate) fn colour_sums(&self, x: B) -> ColourSums {
        let count = |mask: B| (x & mask).count_ones().cast_signed();
        let n = count(self.full);
        ColourSums {
            checker: 2 * count(self.black) - n,
            columns: n - 2 * count(self.odd_col),
            rows: n - 2 * count(self.odd_row),
        }
    }

    /// 摆法掩码对应的 `(行, 列)` 格子，按行优先排序。
    pub(crate) fn cells(&self, mask: B) -> Shape {
        let mut rest = mask;
        let mut cells = [(0, 0); 4];
        for cell in &mut cells {
            *cell = self.coords(rest.trailing_zeros());
            rest = rest ^ rest.isolate_lowest_one();
        }
        cells.sort_unstable();
        cells
    }

    #[expect(clippy::cast_possible_truncation, reason = "行列都小于 128")]
    fn coords(&self, index: u32) -> (u8, u8) {
        let (slow, fast) = (index / self.width, index % self.width);
        let (slow, fast) = (slow as u8, fast as u8);
        if self.column_major {
            (fast, slow)
        } else {
            (slow, fast)
        }
    }

    fn mask(&self, shape: Shape) -> B {
        shape.into_iter().fold(B::ZERO, |mask, (r, c)| {
            let (slow, fast) = if self.column_major { (c, r) } else { (r, c) };
            mask | B::bit(u32::from(slow) * self.width + u32::from(fast))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_side_is_the_fast_axis() {
        let wide = Board::<u64>::new(4, 16);
        assert_eq!(wide.width(), 4);
        assert_eq!(wide.coords(1), (1, 0));
        assert_eq!(wide.coords(4), (0, 1));
        let tall = Board::<u64>::new(16, 4);
        assert_eq!(tall.coords(1), (0, 1));
        for board in [wide, tall] {
            for i in 0..64 {
                let (r, c) = board.coords(i);
                assert_eq!(board.mask([(r, c); 4]), u64::bit(i));
            }
        }
    }

    #[test]
    fn placement_table_is_complete() {
        let board = Board::<u128>::new(5, 24);
        let total: usize = Piece::ALL
            .iter()
            .map(|p| p.placements(5, 24, u8::MAX).count())
            .sum();
        assert_eq!(board.masks.len(), total);
        for anchor in 0..120 {
            for kind in 0..7 {
                for &mask in board.placements(anchor, kind) {
                    assert_eq!(mask.trailing_zeros(), anchor);
                    assert_eq!(mask.count_ones(), 4);
                    let cells = board.cells(mask);
                    assert!(Piece::ALL[kind].orientations().any(|shape| {
                        let (r0, c0) = (cells[0].0, cells.iter().map(|c| c.1).min().unwrap());
                        shape.map(|(r, c)| (r + r0, c + c0)) == cells
                    }));
                }
            }
        }
    }

    #[test]
    fn regions_check_detects_splits() {
        // 1×8 棋盘中间放一块 I：左右各剩 2 格，拆出格数不是 4 的倍数的区域
        let board = Board::<u64>::new(1, 8);
        let piece = board.mask([(0, 2), (0, 3), (0, 4), (0, 5)]);
        assert!(!board.regions_ok(board.full() ^ piece, piece));
        let piece = board.mask([(0, 0), (0, 1), (0, 2), (0, 3)]);
        assert!(board.regions_ok(board.full() ^ piece, piece));
        // 4×4 棋盘左列竖 I：剩余 12 格连通
        let board = Board::<u64>::new(4, 4);
        let piece = board.mask([(0, 0), (1, 0), (2, 0), (3, 0)]);
        assert!(board.regions_ok(board.full() ^ piece, piece));
        // 第二列竖 I：左列 4 格 + 右侧 8 格
        let piece = board.mask([(0, 1), (1, 1), (2, 1), (3, 1)]);
        assert!(board.regions_ok(board.full() ^ piece, piece));
    }
}
