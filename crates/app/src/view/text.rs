use std::time::Duration;

use talos_solver::{Infeasibility, Puzzle, PuzzleError};

use crate::{model::Assessment, session::Verdict};

pub(crate) fn assessment(assessment: &Assessment) -> String {
    match *assessment {
        Assessment::Invalid(PuzzleError::EmptyBoard) => "行数和列数至少为 1".into(),
        Assessment::Invalid(PuzzleError::BoardTooLarge { area }) => {
            format!("棋盘过大：共 {area} 格，最多支持 {} 格", Puzzle::MAX_AREA)
        }
        Assessment::Invalid(PuzzleError::AreaMismatch { area, .. }) if area % 4 != 0 => {
            format!("棋盘共 {area} 格，不是 4 的倍数，无法铺满")
        }
        Assessment::Invalid(PuzzleError::AreaMismatch { area, piece_area }) => {
            format!("面积不符：需要 {} 块，当前 {} 块", area / 4, piece_area / 4)
        }
        Assessment::Infeasible(puzzle, reason) => match reason {
            Infeasibility::DoesNotFit(piece) => format!(
                "{piece} 块放不进 {}×{} 的棋盘，必然无解",
                puzzle.rows(),
                puzzle.cols()
            ),
            Infeasibility::CheckerboardParity => "T 块数为奇数，必然无解".into(),
            Infeasibility::StripeParity => "没有 T 块时 J、L 的总数须为偶数，必然无解".into(),
            Infeasibility::ResidueClasses => "格子按行列余数分类后的数目凑不出，必然无解".into(),
        },
        Assessment::Plausible(_) => "通过预检，可以开始求解".into(),
    }
}

pub(crate) const fn verdict(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Solved => "有解",
        Verdict::Unsolvable => "无解",
        Verdict::Cancelled => "已取消",
        Verdict::Crashed => "求解线程意外终止",
    }
}

/// 用 万、亿 缩写的计数，保留一到两位小数。
pub(crate) fn count(n: u64) -> String {
    const WAN: u64 = 10_000;
    const YI: u64 = 100_000_000;
    match n {
        ..WAN => n.to_string(),
        WAN..YI => format!("{}.{} 万", n / WAN, n % WAN / 1_000),
        _ => format!("{}.{:02} 亿", n / YI, n % YI / 1_000_000),
    }
}

pub(crate) fn rate(nodes: u64, elapsed: Duration) -> String {
    let per_second = u128::from(nodes) * 1_000_000_000 / elapsed.as_nanos().max(1);
    format!(
        "{}/秒",
        count(u64::try_from(per_second).unwrap_or(u64::MAX))
    )
}

pub(crate) fn duration(elapsed: Duration) -> String {
    let (micros, millis) = (elapsed.as_micros(), elapsed.as_millis());
    match elapsed.as_secs() {
        0 if millis == 0 => format!("{micros} 微秒"),
        0 => format!("{millis}.{} 毫秒", micros % 1_000 / 100),
        secs @ ..60 => format!("{secs}.{:02} 秒", millis % 1_000 / 10),
        secs => format!("{} 分 {:02} 秒", secs / 60, secs % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_use_chinese_units() {
        assert_eq!(count(9_999), "9999");
        assert_eq!(count(12_345), "1.2 万");
        assert_eq!(count(99_999_999), "9999.9 万");
        assert_eq!(count(123_456_789), "1.23 亿");
    }

    #[test]
    fn durations_pick_a_readable_unit() {
        assert_eq!(duration(Duration::from_nanos(99_900)), "99 微秒");
        assert_eq!(duration(Duration::from_micros(3_250)), "3.2 毫秒");
        assert_eq!(duration(Duration::from_millis(12_345)), "12.34 秒");
        assert_eq!(duration(Duration::from_secs(125)), "2 分 05 秒");
    }

    #[test]
    fn rate_survives_zero_elapsed() {
        assert_eq!(rate(5_000, Duration::from_millis(500)), "1.0 万/秒");
        assert_eq!(rate(0, Duration::ZERO), "0/秒");
    }
}
