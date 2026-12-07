use std::{fmt, mem};

use crate::{Piece, Puzzle, piece::Shape};

/// 不经搜索即可证明谜题无解的原因，见 [`Puzzle::infeasibility`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Infeasibility {
    DoesNotFit(Piece),
    /// 黑白棋盘着色：只有 T 块覆盖的黑白格数不等（差 2），矩形棋盘上即 T 的数量必须为偶数。
    CheckerboardParity,
    /// 行、列条纹着色：J、L、T 的数量奇偶不相容，矩形棋盘上即没有 T 时 J 与 L 的总数必须为偶数。
    StripeParity,
    /// 按行列取模把格子分类后，各类格数无法由这些块凑出。
    ResidueClasses,
}

impl fmt::Display for Infeasibility {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::DoesNotFit(piece) => {
                write!(f, "no rotation of the {piece} piece fits on the board")
            }
            Self::CheckerboardParity => {
                f.write_str("checkerboard colouring: the number of T pieces has the wrong parity")
            }
            Self::StripeParity => {
                f.write_str("stripe colouring: the numbers of J, L and T pieces are incompatible")
            }
            Self::ResidueClasses => {
                f.write_str("cell counts by row and column residue cannot be matched by the pieces")
            }
        }
    }
}

pub(crate) fn check(puzzle: &Puzzle) -> Result<(), Infeasibility> {
    let (rows, cols) = (puzzle.rows(), puzzle.cols());
    // limit = 1 只看贴在左上角的摆法：有它当且仅当某个朝向放得下
    let does_not_fit =
        |&p: &Piece| puzzle.count(p) > 0 && p.placements(rows, cols, 1).next().is_none();
    if let Some(piece) = Piece::ALL.into_iter().find(does_not_fit) {
        return Err(Infeasibility::DoesNotFit(piece));
    }
    let count = |piece| i32::from(puzzle.count(piece));
    ColourSums::of_board(rows, cols).check(count(Piece::T), count(Piece::J) + count(Piece::L))?;
    if span_mod4_ok(puzzle) && residues_mod8_ok(puzzle) {
        Ok(())
    } else {
        Err(Infeasibility::ResidueClasses)
    }
}

/// 一组格子的有符号着色和：Σ(−1)^(r+c)、Σ(−1)^c、Σ(−1)^r。
///
/// T 给棋盘和贡献 ±2，并只给列和、行和之一贡献 ±2；J/L 给列和与行和都贡献 ±2；
/// I 贡献 0 或 ±4；O/S/Z 贡献 0。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColourSums {
    pub(crate) checker: i32,
    pub(crate) columns: i32,
    pub(crate) rows: i32,
}

impl ColourSums {
    fn of_board(rows: u8, cols: u8) -> Self {
        let odd = |n: u8| i32::from(n % 2);
        Self {
            checker: odd(rows) * odd(cols),
            columns: i32::from(rows) * odd(cols),
            rows: i32::from(cols) * odd(rows),
        }
    }

    /// 用 `t` 块 T 与 `jl` 块 J/L（加上任意 I/O/S/Z）能否凑出这组着色和。
    fn check(self, t: i32, jl: i32) -> Result<(), Infeasibility> {
        let half = self.checker / 2;
        if (half - t) % 2 != 0 || half.abs() > t {
            return Err(Infeasibility::CheckerboardParity);
        }
        // 竖放的 T 改变列和，横放的改变行和
        let stripes_ok = |vertical: i32| {
            (self.columns / 2 - jl - vertical) % 2 == 0
                && (self.rows / 2 - jl - (t - vertical)) % 2 == 0
        };
        if (0..=t).any(stripes_ok) {
            Ok(())
        } else {
            Err(Infeasibility::StripeParity)
        }
    }

    /// T 已全部放完时的同一条件，供搜索在放下最后一块 T 后使用。
    #[inline]
    pub(crate) fn admits_without_t(self, jl: u8) -> bool {
        let jl = i32::from(jl);
        self.checker == 0 && (self.columns / 2 - jl) % 2 == 0 && (self.rows / 2 - jl) % 2 == 0
    }
}

/// 格子按 (r mod 4, c mod 4) 分 16 类，比较各类格数的奇偶。
///
/// 每种块的 n 个摆法向量之和属于仿射集 n·v0 + span(V − v0)，用 GF(2) 高斯消元判断棋盘向量是否在其中。
fn span_mod4_ok(puzzle: &Puzzle) -> bool {
    let class = |(r, c): (u8, u8)| 1u16 << (r % 4 * 4 + c % 4);
    let encode = |cells: Shape| cells.into_iter().fold(0, |v, cell| v ^ class(cell));
    // 以最高位为主元的消元基
    let reduce = |basis: &[u16; 16], mut v: u16| {
        while v != 0 && basis[v.ilog2() as usize] != 0 {
            v ^= basis[v.ilog2() as usize];
        }
        v
    };
    let mut target = board_cells(puzzle).fold(0, |v, cell| v ^ class(cell));
    let mut basis = [0; 16];
    for piece in Piece::ALL {
        let n = puzzle.count(piece);
        if n == 0 {
            continue;
        }
        let mut vectors = piece
            .placements(puzzle.rows(), puzzle.cols(), 4)
            .map(encode);
        let Some(v0) = vectors.next() else {
            return false;
        };
        for v in vectors {
            let rest = reduce(&basis, v ^ v0);
            if rest != 0 {
                basis[rest.ilog2() as usize] = rest;
            }
        }
        if n % 2 == 1 {
            target ^= v0;
        }
    }
    reduce(&basis, target) == 0
}

/// 格子按 (r mod 2, c mod 2) 分 4 类，各类格数取模 8，每类占 3 位，打包成 12 位向量。
///
/// 精确 DP：可达集合从 {0} 开始，逐种块加上 n 个摆法向量之和。n 个向量之和 = n·v0 + 至多 n 个差向量
/// (v − v0) 之和，所以每轮只需扩展上一轮新增的状态，集合不再变化就提前停止。
fn residues_mod8_ok(puzzle: &Puzzle) -> bool {
    let class = |(r, c): (u8, u8)| 1u16 << (3 * (r % 2 * 2 + c % 2));
    let encode = |cells: Shape| {
        cells
            .into_iter()
            .fold(0, |v, cell| add_mod8(v, class(cell)))
    };
    let target = board_cells(puzzle).fold(0, |v, cell| add_mod8(v, class(cell)));
    let mut reach = vec![0];
    for piece in Piece::ALL {
        let n = puzzle.count(piece);
        if n == 0 {
            continue;
        }
        let mut vectors: Vec<u16> = piece
            .placements(puzzle.rows(), puzzle.cols(), 2)
            .map(encode)
            .collect();
        vectors.sort_unstable();
        vectors.dedup();
        let Some((&v0, others)) = vectors.split_first() else {
            return false;
        };
        let deltas: Vec<u16> = others.iter().map(|&v| sub_mod8(v, v0)).collect();
        let mut member = [false; 1 << 12];
        for &x in &reach {
            member[usize::from(x)] = true;
        }
        let mut frontier = reach.clone();
        for _ in 0..n {
            let mut next = Vec::new();
            for &x in &frontier {
                for &d in &deltas {
                    let y = add_mod8(x, d);
                    if !mem::replace(&mut member[usize::from(y)], true) {
                        next.push(y);
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            reach.extend_from_slice(&next);
            frontier = next;
        }
        let shift = (0..n).fold(0, |s, _| add_mod8(s, v0));
        for x in &mut reach {
            *x = add_mod8(*x, shift);
        }
    }
    reach.contains(&target)
}

/// 12 位向量逐分量模 8 相加：各分量低两位之和不超过 6，不会进位到相邻分量；最高位单独异或。
const fn add_mod8(x: u16, y: u16) -> u16 {
    const HIGH: u16 = 0b100_100_100_100;
    ((x & !HIGH) + (y & !HIGH)) ^ ((x ^ y) & HIGH)
}

const fn sub_mod8(x: u16, y: u16) -> u16 {
    // 逐分量取补码：按位取反再加 1
    add_mod8(x, add_mod8(!y & 0xFFF, 0b001_001_001_001))
}

fn board_cells(puzzle: &Puzzle) -> impl Iterator<Item = (u8, u8)> {
    let cols = puzzle.cols();
    (0..puzzle.rows()).flat_map(move |r| (0..cols).map(move |c| (r, c)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod8_arithmetic() {
        let pack = |v: [u16; 4]| v[0] | v[1] << 3 | v[2] << 6 | v[3] << 9;
        assert_eq!(
            add_mod8(pack([7, 3, 4, 0]), pack([1, 5, 4, 7])),
            pack([0, 0, 0, 7])
        );
        assert_eq!(
            sub_mod8(pack([0, 2, 7, 5]), pack([1, 2, 3, 6])),
            pack([7, 0, 4, 7])
        );
    }

    #[test]
    fn colouring_matches_closed_forms() {
        // 偶数格的矩形棋盘上，条件化为：T 为偶数；T 为 0 时 J+L 为偶数
        let sums = ColourSums::of_board(8, 8);
        assert_eq!(sums.check(1, 0), Err(Infeasibility::CheckerboardParity));
        assert_eq!(sums.check(0, 3), Err(Infeasibility::StripeParity));
        assert_eq!(sums.check(2, 3), Ok(()));
        assert_eq!(
            ColourSums::of_board(4, 5).check(0, 1),
            Err(Infeasibility::StripeParity)
        );
    }
}
