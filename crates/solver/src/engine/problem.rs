use std::cmp::Reverse;

use super::{bits::Bits, board::Board};
use crate::{Piece, Placement, Puzzle, Tiling};

const J: usize = Piece::J as usize;
const L: usize = Piece::L as usize;
const T: usize = Piece::T as usize;

/// 键中锚点占的位数（锚点 < 128）。
const ANCHOR_BITS: u32 = 7;

#[derive(Clone, Debug)]
pub(crate) struct State<B> {
    pub(crate) empty: B,
    pub(crate) counts: [u8; 7],
    pub(crate) placed: Vec<(u8, B)>,
}

pub(crate) struct Problem<B> {
    pub(crate) board: Board<B>,
    counts: [u8; 7],
    /// 分支时尝试种类的顺序：初始数量降序，相同时按 I..Z，只含数量非 0 的种类。
    /// 在根部算一次后固定；实测比固定 I..Z 顺序在有解题上快约 5 倍，比每节点动态排序在无解题上快 16%。
    order: Box<[u8]>,
    /// 混合基数：`radix[k] = Π_{j<k} (n_j + 1)`，剩余数量编码为 `Σ c_k · radix[k]`。
    radix: [u32; 7],
    count_bits: u32,
}

impl<B: Bits> Problem<B> {
    pub(crate) fn new(puzzle: &Puzzle) -> Self {
        let board = Board::new(puzzle.rows(), puzzle.cols());
        let counts = puzzle.counts();
        let mut order: Vec<u8> = (0..7).filter(|&k| counts[usize::from(k)] > 0).collect();
        order.sort_by_key(|&k| Reverse(counts[usize::from(k)]));
        let mut radix = [0; 7];
        let mut states = 1;
        for (r, &n) in radix.iter_mut().zip(&counts) {
            *r = states;
            states *= u32::from(n) + 1;
        }
        let count_bits = (states - 1).bit_width();
        // 128 格时短边 W ≤ 11、count_bits ≤ 18，键最多 3·11 + 7 + 18 = 58 位
        assert!(3 * board.width() + ANCHOR_BITS + count_bits <= u64::BITS);
        Self {
            board,
            counts,
            order: order.into(),
            radix,
            count_bits,
        }
    }

    pub(crate) fn root(&self) -> State<B> {
        State {
            empty: self.board.full(),
            counts: self.counts,
            placed: Vec::new(),
        }
    }

    pub(crate) fn order(&self) -> &[u8] {
        &self.order
    }

    #[inline]
    pub(crate) fn radix(&self, kind: usize) -> u32 {
        self.radix[kind]
    }

    pub(crate) fn count_index(&self, counts: [u8; 7]) -> u32 {
        counts
            .iter()
            .zip(self.radix)
            .map(|(&n, r)| u32::from(n) * r)
            .sum()
    }

    /// 状态的精确记忆键：`已填格相对锚点的位图 | 锚点 | 剩余数量编码`。
    ///
    /// 锚点 f 是第一个空格，之前的格子全满；之后的已填格来自锚点都不晚于 f 的块，
    /// 而一块最多从锚点延伸 3W 位，所以位图不超过 3W 位。剩余数量编码非 0（否则已是满盘），所以键非 0。
    #[inline]
    pub(crate) fn key(&self, empty: B, count_index: u32) -> u64 {
        let anchor = empty.trailing_zeros();
        let filled = ((self.board.full() ^ empty) >> anchor).low_u64();
        debug_assert!(
            filled >> (3 * self.board.width()) == 0,
            "filled cells escaped the window"
        );
        filled << (ANCHOR_BITS + self.count_bits)
            | u64::from(anchor) << self.count_bits
            | u64::from(count_index)
    }

    /// 剪枝：`counts` 是放下 `piece`（种类 `kind`）之前的剩余数量，`rest` 是之后的空格。
    #[inline]
    pub(crate) fn admits(&self, rest: B, piece: B, kind: usize, counts: [u8; 7]) -> bool {
        // 放下最后一块 T 后，剩余空格要满足 T = 0 时的着色条件
        if kind == T
            && counts[T] == 1
            && !self
                .board
                .colour_sums(rest)
                .admits_without_t(counts[J] + counts[L])
        {
            return false;
        }
        self.board.regions_ok(rest, piece)
    }

    /// 按 DFS 的分支顺序列出通过剪枝的子状态。
    pub(crate) fn children<'a>(
        &'a self,
        state: &'a State<B>,
    ) -> impl Iterator<Item = State<B>> + 'a {
        let anchor = state.empty.trailing_zeros();
        self.order
            .iter()
            .copied()
            .filter(|&kind| state.counts[usize::from(kind)] > 0)
            .flat_map(move |kind| {
                let k = usize::from(kind);
                self.board
                    .placements(anchor, k)
                    .iter()
                    .filter_map(move |&piece| {
                        let rest = state.empty ^ piece;
                        (piece & state.empty == piece && self.admits(rest, piece, k, state.counts))
                            .then(|| {
                                let mut child = state.clone();
                                child.empty = rest;
                                child.counts[k] -= 1;
                                child.placed.push((kind, piece));
                                child
                            })
                    })
            })
    }

    pub(crate) fn tiling(&self, placed: &[(u8, B)]) -> Tiling {
        let placements = placed
            .iter()
            .map(|&(kind, mask)| Placement {
                piece: Piece::ALL[usize::from(kind)],
                cells: self.board.cells(mask),
            })
            .collect();
        Tiling::new(self.board.rows(), self.board.cols(), placements)
    }
}
