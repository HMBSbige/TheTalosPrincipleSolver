use talos_solver::{Infeasibility, Monitor, Outcome, Piece, Puzzle, PuzzleError, solve};

#[test]
fn validation() {
    assert_eq!(
        Puzzle::new(0, 4, [1, 0, 0, 0, 0, 0, 0]),
        Err(PuzzleError::EmptyBoard)
    );
    assert_eq!(Puzzle::new(4, 0, [0; 7]), Err(PuzzleError::EmptyBoard));
    assert_eq!(
        Puzzle::new(12, 11, [33, 0, 0, 0, 0, 0, 0]),
        Err(PuzzleError::BoardTooLarge { area: 132 })
    );
    assert_eq!(
        Puzzle::new(8, 8, [5, 0, 1, 5, 2, 2, 0]),
        Err(PuzzleError::AreaMismatch {
            area: 64,
            piece_area: 60
        })
    );
    assert!(matches!(
        Puzzle::new(11, 11, [30, 0, 0, 0, 0, 0, 0]),
        Err(PuzzleError::AreaMismatch { .. })
    ));
    assert!(Puzzle::new(1, 128, [32, 0, 0, 0, 0, 0, 0]).is_ok());
    assert!(Puzzle::new(255, 255, [255; 7]).is_err());
    assert_eq!(
        Puzzle::new(8, 8, [5, 0, 1, 5, 2, 2, 1])
            .unwrap()
            .to_string(),
        "8x8 I5J0L1O5S2T2Z1"
    );
}

#[test]
fn infeasibility_reasons() {
    let reason = |rows, cols, counts| Puzzle::new(rows, cols, counts).unwrap().infeasibility();
    assert_eq!(reason(8, 8, [5, 0, 1, 5, 2, 2, 1]), None);
    assert_eq!(
        reason(1, 8, [1, 0, 0, 1, 0, 0, 0]),
        Some(Infeasibility::DoesNotFit(Piece::O))
    );
    assert_eq!(
        reason(2, 2, [1, 0, 0, 0, 0, 0, 0]),
        Some(Infeasibility::DoesNotFit(Piece::I))
    );
    assert_eq!(
        reason(4, 4, [0, 0, 0, 3, 0, 1, 0]),
        Some(Infeasibility::CheckerboardParity)
    );
    assert_eq!(
        reason(8, 8, [5, 2, 3, 2, 2, 0, 2]),
        Some(Infeasibility::StripeParity)
    );
    assert_eq!(
        reason(2, 4, [0, 0, 0, 0, 2, 0, 0]),
        Some(Infeasibility::ResidueClasses)
    );
    assert_eq!(
        reason(12, 10, [16, 0, 0, 7, 2, 0, 5]),
        Some(Infeasibility::ResidueClasses)
    );
    assert_eq!(
        reason(8, 8, [7, 0, 0, 3, 3, 0, 3]),
        Some(Infeasibility::ResidueClasses)
    );
}

#[test]
fn tiling_display() {
    let puzzle = Puzzle::new(2, 4, [0, 0, 0, 2, 0, 0, 0]).unwrap();
    let Outcome::Solved(tiling) = solve(&puzzle, &Monitor::new()) else {
        panic!("two O pieces tile a 2x4 board");
    };
    assert_eq!(tiling.to_string(), "OOOO\nOOOO\n");
}
