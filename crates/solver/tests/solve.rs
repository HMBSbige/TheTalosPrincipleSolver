mod support;

use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use support::{count_vectors, naive_solvable, verify, verify_partial};
use talos_solver::{Infeasibility, Monitor, Outcome, Puzzle, solve};

const CROSS_CHECK_AREA: u8 = 28;

fn puzzle(rows: u8, cols: u8, counts: [u8; 7]) -> Puzzle {
    Puzzle::new(rows, cols, counts).unwrap_or_else(|e| panic!("{rows}x{cols} {counts:?}: {e}"))
}

#[test]
fn matches_naive_search_on_every_small_puzzle() {
    let (mut solvable, mut unsolvable) = (0, 0);
    for rows in 1..=CROSS_CHECK_AREA {
        for cols in (1..=CROSS_CHECK_AREA / rows).filter(|cols| (rows * cols).is_multiple_of(4)) {
            for counts in count_vectors(rows * cols / 4) {
                let puzzle = puzzle(rows, cols, counts);
                let expected = naive_solvable(&puzzle);
                if puzzle.infeasibility().is_some() {
                    assert!(
                        !expected,
                        "{puzzle}: infeasibility {:?} is wrong",
                        puzzle.infeasibility()
                    );
                }
                match solve(&puzzle, &Monitor::new()) {
                    Outcome::Solved(tiling) => {
                        assert!(expected, "{puzzle}: solved an unsolvable puzzle\n{tiling}");
                        verify(&puzzle, &tiling)
                            .unwrap_or_else(|e| panic!("{puzzle}: {e}\n{tiling}"));
                        solvable += 1;
                    }
                    Outcome::Unsolvable => {
                        assert!(!expected, "{puzzle}: missed a solution");
                        unsolvable += 1;
                    }
                    Outcome::Cancelled => panic!("{puzzle}: cancelled without a request"),
                }
            }
        }
    }
    eprintln!("cross-checked {solvable} solvable and {unsolvable} unsolvable puzzles");
    assert!(solvable > 1000 && unsolvable > 1000);
}

#[test]
fn known_hard_puzzles_fail_the_stripe_parity() {
    let hard = [
        (4, 16, [3, 2, 3, 2, 4, 0, 2]),
        (4, 16, [4, 3, 2, 2, 1, 0, 4]),
        (4, 16, [2, 3, 2, 3, 3, 0, 3]),
        (8, 8, [5, 2, 3, 2, 2, 0, 2]),
        (8, 8, [4, 3, 2, 3, 1, 0, 3]),
        (6, 10, [4, 3, 2, 2, 2, 0, 2]),
        (6, 10, [2, 3, 2, 3, 3, 0, 2]),
    ];
    for (rows, cols, counts) in hard {
        let puzzle = puzzle(rows, cols, counts);
        assert_eq!(
            puzzle.infeasibility(),
            Some(Infeasibility::StripeParity),
            "{puzzle}"
        );
        let monitor = Monitor::new();
        assert_eq!(solve(&puzzle, &monitor), Outcome::Unsolvable, "{puzzle}");
        assert_eq!(monitor.nodes(), 0, "{puzzle}");
    }
}

#[test]
fn larger_puzzles_match_known_verdicts() {
    let cases = [
        (8, 8, [5, 0, 1, 5, 2, 2, 1], true),
        (4, 32, [8, 7, 3, 3, 3, 4, 4], true),
        (5, 24, [1, 4, 2, 5, 8, 4, 6], true),
        (12, 10, [10, 0, 0, 5, 8, 2, 5], true),
        (9, 12, [0, 1, 1, 3, 5, 4, 13], true),
        (5, 24, [1, 3, 2, 5, 8, 4, 7], false),
        (10, 10, [2, 0, 2, 2, 15, 0, 4], false),
        (9, 12, [3, 0, 0, 5, 3, 2, 14], false),
    ];
    for (rows, cols, counts, solvable) in cases {
        let puzzle = puzzle(rows, cols, counts);
        match solve(&puzzle, &Monitor::new()) {
            Outcome::Solved(tiling) if solvable => {
                verify(&puzzle, &tiling).unwrap_or_else(|e| panic!("{puzzle}: {e}\n{tiling}"));
            }
            Outcome::Unsolvable if !solvable => {}
            outcome => panic!("{puzzle}: unexpected {outcome:?}"),
        }
    }
}

#[test]
fn results_are_reproducible() {
    // 前者在单线程阶段解完，后者进入并行阶段
    for puzzle in [
        puzzle(8, 8, [5, 0, 1, 5, 2, 2, 1]),
        puzzle(9, 12, [0, 1, 1, 3, 5, 4, 13]),
    ] {
        let first = solve(&puzzle, &Monitor::new());
        assert!(matches!(first, Outcome::Solved(_)));
        for _ in 0..3 {
            assert_eq!(solve(&puzzle, &Monitor::new()), first, "{puzzle}");
        }
    }
}

#[test]
fn cancel_before_start() {
    let monitor = Monitor::new();
    monitor.cancel();
    assert_eq!(
        solve(&puzzle(8, 8, [5, 0, 1, 5, 2, 2, 1]), &monitor),
        Outcome::Cancelled
    );
    assert_eq!(monitor.nodes(), 0);
}

#[test]
fn cancel_while_searching() {
    // 单线程约 400 万节点：取消时一定还在搜索
    let puzzle = puzzle(9, 12, [0, 1, 1, 3, 5, 4, 13]);
    let monitor = Arc::new(Monitor::new());
    let worker = {
        let monitor = Arc::clone(&monitor);
        thread::spawn(move || solve(&puzzle, &monitor))
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while monitor.nodes() == 0 {
        assert!(
            Instant::now() < deadline,
            "the search never reported progress"
        );
        thread::yield_now();
    }
    let cancelled_at = Instant::now();
    monitor.cancel();
    assert_eq!(worker.join().unwrap(), Outcome::Cancelled);
    assert!(cancelled_at.elapsed() < Duration::from_secs(1));
}

#[test]
fn progress_and_preview() {
    let puzzle = puzzle(10, 10, [2, 0, 2, 2, 15, 0, 4]);
    let monitor = Monitor::new();
    assert_eq!(monitor.take_preview(), None);
    monitor.request_preview();
    assert_eq!(solve(&puzzle, &monitor), Outcome::Unsolvable);
    assert!(monitor.nodes() > 100_000);
    let preview = monitor.take_preview().expect("a preview was requested");
    verify_partial(&puzzle, &preview).unwrap_or_else(|e| panic!("{e}\n{preview}"));
    assert!(!preview.placements().is_empty() && !preview.is_complete());
    assert_eq!(monitor.take_preview(), None);
}
