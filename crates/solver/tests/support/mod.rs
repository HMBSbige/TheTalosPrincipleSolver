//! 独立的参考实现：朴素回溯与解的校验，不复用求解器的任何内部代码。

use talos_solver::{Piece, Puzzle, Tiling};

type Cells = Vec<(i32, i32)>;

fn rotations(piece: Piece) -> Vec<Cells> {
    let normalize = |cells: &Cells| {
        let r0 = cells.iter().map(|c| c.0).min().unwrap();
        let c0 = cells.iter().map(|c| c.1).min().unwrap();
        let mut out: Cells = cells.iter().map(|&(r, c)| (r - r0, c - c0)).collect();
        out.sort_unstable();
        out
    };
    let mut cells: Cells = piece
        .cells()
        .iter()
        .map(|&(r, c)| (i32::from(r), i32::from(c)))
        .collect();
    let mut out = Vec::new();
    for _ in 0..4 {
        let shape = normalize(&cells);
        if !out.contains(&shape) {
            out.push(shape);
        }
        cells = cells.iter().map(|&(r, c)| (c, -r)).collect();
    }
    out
}

pub(crate) fn naive_solvable(puzzle: &Puzzle) -> bool {
    let shapes: Vec<Vec<Cells>> = Piece::ALL.iter().map(|&p| rotations(p)).collect();
    let (rows, cols) = (i32::from(puzzle.rows()), i32::from(puzzle.cols()));
    let mut filled = vec![false; puzzle.area()];
    let mut counts = puzzle.counts();
    search(rows, cols, &shapes, &mut filled, &mut counts)
}

fn search(
    rows: i32,
    cols: i32,
    shapes: &[Vec<Cells>],
    filled: &mut [bool],
    counts: &mut [u8; 7],
) -> bool {
    let Some(first) = filled.iter().position(|&f| !f) else {
        return true;
    };
    let first = i32::try_from(first).unwrap();
    let (r0, c0) = (first / cols, first % cols);
    for kind in 0..7 {
        if counts[kind] == 0 {
            continue;
        }
        for shape in &shapes[kind] {
            // 形状按行优先排序，它的第一格必须落在第一个空格上
            let (ar, ac) = shape[0];
            let cells: Vec<usize> = shape
                .iter()
                .map(|&(r, c)| (r0 + r - ar, c0 + c - ac))
                .filter(|&(r, c)| (0..rows).contains(&r) && (0..cols).contains(&c))
                .map(|(r, c)| usize::try_from(r * cols + c).unwrap())
                .filter(|&i| !filled[i])
                .collect();
            if cells.len() < 4 {
                continue;
            }
            for &i in &cells {
                filled[i] = true;
            }
            counts[kind] -= 1;
            if search(rows, cols, shapes, filled, counts) {
                return true;
            }
            counts[kind] += 1;
            for &i in &cells {
                filled[i] = false;
            }
        }
    }
    false
}

pub(crate) fn verify_partial(puzzle: &Puzzle, tiling: &Tiling) -> Result<(), String> {
    if (tiling.rows(), tiling.cols()) != (puzzle.rows(), puzzle.cols()) {
        return Err("board size differs from the puzzle".into());
    }
    let mut owner = vec![None; puzzle.area()];
    for (i, placement) in tiling.placements().iter().enumerate() {
        let cells: Cells = placement
            .cells
            .iter()
            .map(|&(r, c)| (i32::from(r), i32::from(c)))
            .collect();
        let (r0, c0) = (
            cells.iter().map(|c| c.0).min().unwrap(),
            cells.iter().map(|c| c.1).min().unwrap(),
        );
        let mut shape: Cells = cells.iter().map(|&(r, c)| (r - r0, c - c0)).collect();
        shape.sort_unstable();
        if !rotations(placement.piece).contains(&shape) {
            return Err(format!(
                "{} has an illegal shape {:?}",
                placement.piece, placement.cells
            ));
        }
        for &(r, c) in &placement.cells {
            if r >= puzzle.rows() || c >= puzzle.cols() {
                return Err(format!("cell ({r}, {c}) is off the board"));
            }
            let slot = &mut owner[usize::from(r) * usize::from(puzzle.cols()) + usize::from(c)];
            if slot.replace(i).is_some() {
                return Err(format!("cell ({r}, {c}) is covered twice"));
            }
        }
    }
    for r in 0..puzzle.rows() {
        for c in 0..puzzle.cols() {
            let expected = owner[usize::from(r) * usize::from(puzzle.cols()) + usize::from(c)];
            if tiling.placement_at(r, c) != expected
                || tiling.piece_at(r, c) != expected.map(|i| tiling.placements()[i].piece)
            {
                return Err(format!(
                    "cell lookup at ({r}, {c}) disagrees with the placements"
                ));
            }
        }
    }
    if tiling.placement_at(puzzle.rows(), 0).is_some()
        || tiling.piece_at(0, puzzle.cols()).is_some()
    {
        return Err("cell lookup off the board returned a piece".into());
    }
    Ok(())
}

pub(crate) fn verify(puzzle: &Puzzle, tiling: &Tiling) -> Result<(), String> {
    verify_partial(puzzle, tiling)?;
    let mut counts = [0; 7];
    for placement in tiling.placements() {
        counts[placement.piece as usize] += 1;
    }
    if counts != puzzle.counts() {
        return Err(format!(
            "piece counts {counts:?} differ from {:?}",
            puzzle.counts()
        ));
    }
    if !tiling.is_complete() {
        return Err("the board is not fully covered".into());
    }
    Ok(())
}

/// 和为 `total` 的全部 7 元非负整数组。
pub(crate) fn count_vectors(total: u8) -> Vec<[u8; 7]> {
    fn fill(left: u8, k: usize, current: &mut [u8; 7], out: &mut Vec<[u8; 7]>) {
        if k == 6 {
            current[6] = left;
            out.push(*current);
            return;
        }
        for v in 0..=left {
            current[k] = v;
            fill(left - v, k + 1, current, out);
        }
    }
    let mut out = Vec::new();
    fill(total, 0, &mut [0; 7], &mut out);
    out
}
