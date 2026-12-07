use talos_solver::{Monitor, Outcome, Puzzle, solve};

fn main() {
    divan::main();
}

const fn puzzle(rows: u8, cols: u8, counts: [u8; 7]) -> Puzzle {
    match Puzzle::new(rows, cols, counts) {
        Ok(puzzle) => puzzle,
        Err(_) => panic!("invalid puzzle"),
    }
}

fn run(puzzle: Puzzle) -> Outcome {
    solve(&puzzle, &Monitor::new())
}

const ROOT_REJECTED: [Puzzle; 9] = [
    puzzle(4, 16, [3, 2, 3, 2, 4, 0, 2]),
    puzzle(4, 16, [4, 3, 2, 2, 1, 0, 4]),
    puzzle(4, 16, [2, 3, 2, 3, 3, 0, 3]),
    puzzle(8, 8, [5, 2, 3, 2, 2, 0, 2]),
    puzzle(8, 8, [4, 3, 2, 3, 1, 0, 3]),
    puzzle(6, 10, [4, 3, 2, 2, 2, 0, 2]),
    puzzle(6, 10, [2, 3, 2, 3, 3, 0, 2]),
    puzzle(12, 10, [16, 0, 0, 7, 2, 0, 5]),
    puzzle(8, 8, [7, 0, 0, 3, 3, 0, 3]),
];

const SOLVABLE: [Puzzle; 5] = [
    puzzle(8, 8, [5, 0, 1, 5, 2, 2, 1]),
    puzzle(10, 10, [9, 0, 2, 0, 6, 2, 6]),
    puzzle(12, 10, [1, 9, 1, 4, 4, 6, 5]),
    puzzle(12, 10, [10, 0, 0, 5, 8, 2, 5]),
    puzzle(9, 12, [0, 1, 1, 3, 5, 4, 13]),
];

const UNSOLVABLE: [Puzzle; 3] = [
    puzzle(8, 10, [0, 1, 0, 5, 5, 2, 7]),
    puzzle(10, 10, [2, 0, 2, 2, 15, 0, 4]),
    puzzle(9, 12, [3, 0, 0, 5, 3, 2, 14]),
];

const NARROW: [Puzzle; 4] = [
    puzzle(4, 32, [8, 7, 3, 3, 3, 4, 4]),
    puzzle(6, 16, [3, 3, 1, 0, 15, 0, 2]),
    puzzle(5, 24, [1, 4, 2, 5, 8, 4, 6]),
    puzzle(5, 24, [1, 3, 2, 5, 8, 4, 7]),
];

#[divan::bench(args = ROOT_REJECTED)]
fn root_rejected(puzzle: Puzzle) -> Outcome {
    run(puzzle)
}

#[divan::bench(args = SOLVABLE, sample_count = 20, sample_size = 1)]
fn solvable(puzzle: Puzzle) -> Outcome {
    run(puzzle)
}

#[divan::bench(args = UNSOLVABLE, sample_count = 20, sample_size = 1)]
fn unsolvable(puzzle: Puzzle) -> Outcome {
    run(puzzle)
}

#[divan::bench(args = NARROW, sample_count = 20, sample_size = 1)]
fn narrow(puzzle: Puzzle) -> Outcome {
    run(puzzle)
}
