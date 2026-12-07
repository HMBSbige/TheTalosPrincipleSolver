use std::{
    num::NonZero,
    ops::ControlFlow,
    slice,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
    thread,
};

use super::{
    bits::Bits,
    memo::{LocalMemo, SharedMemo},
    problem::{Problem, State},
    search::{Search, Status},
};
use crate::{Monitor, Outcome};

/// 单线程阶段的节点上限：绝大多数题在此之内解完，免去启动线程的开销
const PHASE_ONE_NODES: u64 = 100_000;
/// 子树大小悬殊，每个线程多分几个子问题才能均衡
const TASKS_PER_THREAD: usize = 16;
const HEAD_REFINEMENTS: usize = 16;
const SHARED_SLOTS: usize = 1 << 23;
/// 逻辑核少于此数时不进入并行阶段，单线程一直搜完。
///
/// 并行阶段从根重来，白费第一阶段的节点，而结果又要等最前的子问题搜完，线程少时得不偿失。
const MIN_PARALLEL_THREADS: usize = 4;

pub(crate) fn solve<B: Bits>(problem: &Problem<B>, monitor: &Monitor) -> Outcome {
    let threads = thread::available_parallelism().map_or(1, NonZero::get);
    let mut search = Search::new(problem, LocalMemo::new(), monitor);
    if threads >= MIN_PARALLEL_THREADS {
        search = search.with_node_limit(PHASE_ONE_NODES);
    }
    match search.run(&problem.root(), 0) {
        Status::Found => Outcome::Solved(search.tiling()),
        Status::Exhausted => Outcome::Unsolvable,
        Status::Aborted if monitor.is_cancelled() => Outcome::Cancelled,
        Status::Aborted => {
            // 第一阶段的记忆在第二阶段从根重来时价值不大，及早释放
            drop(search);
            split(problem, monitor, threads)
        }
    }
}

/// 把顶层展开成子问题，各线程按序领取，共用一张无锁记忆表。
///
/// 子问题按 DFS 顺序编号。找到解后只放弃序号更大的子问题，更小的仍要搜完，
/// 所以结果总是序号最小的有解子问题里的第一个解，也就是单线程 DFS 会找到的那个解。
pub(crate) fn split<B: Bits>(problem: &Problem<B>, monitor: &Monitor, threads: usize) -> Outcome {
    let tasks = match frontier(problem, threads * TASKS_PER_THREAD) {
        ControlFlow::Continue(tasks) => tasks,
        ControlFlow::Break(solution) => return Outcome::Solved(problem.tiling(&solution)),
    };
    // 零初始化的大块分配由操作系统按需提交零页，建表是 O(1)
    let mut storage = vec![0; SHARED_SLOTS];
    let memo = SharedMemo::new(AtomicU64::from_mut_slice(&mut storage));
    let next = AtomicUsize::new(0);
    let best = AtomicUsize::new(usize::MAX);
    let found = Mutex::new(None);
    thread::scope(|scope| {
        for _ in 0..threads.min(tasks.len()) {
            if monitor.is_cancelled() {
                break;
            }
            scope.spawn(|| {
                let mut search = Search::new(problem, memo, monitor).with_best_task(&best);
                loop {
                    let task = next.fetch_add(1, Relaxed);
                    if task >= tasks.len() || task > best.load(Relaxed) || monitor.is_cancelled() {
                        break;
                    }
                    // 中止是被取消或被更小序号的解取代，下一轮领取时就会退出
                    if search.run(&tasks[task], task) == Status::Found {
                        best.fetch_min(task, Relaxed);
                        let mut found = found.lock().unwrap_or_else(PoisonError::into_inner);
                        if found.as_ref().is_none_or(|&(best, _)| task < best) {
                            *found = Some((task, search.tiling()));
                        }
                    }
                }
            });
        }
    });
    // 取消后可能有子问题没搜完，结论不可靠
    if monitor.is_cancelled() {
        return Outcome::Cancelled;
    }
    match found.into_inner().unwrap_or_else(PoisonError::into_inner) {
        Some((_, tiling)) => Outcome::Solved(tiling),
        None => Outcome::Unsolvable,
    }
}

/// 用与 DFS 相同的分支顺序和剪枝逐层广度展开，直到子问题不少于 `target` 个或不再增长；
/// 再把排在最前的子问题反复换成它的子状态，沿最左路径细分 [`HEAD_REFINEMENTS`] 次。
///
/// 结果按 DFS 顺序排列。DFS 的第一个解多半落在最前的子问题里，而结果必须等它搜完，细分后它也能分给多个线程。
/// 中途出现满盘时，它就是 DFS 的第一个解，以 `Break` 返回。
fn frontier<B: Bits>(
    problem: &Problem<B>,
    target: usize,
) -> ControlFlow<Vec<(u8, B)>, Vec<State<B>>> {
    let expand = |states: &[State<B>]| {
        let mut children: Vec<_> = states
            .iter()
            .flat_map(|state| problem.children(state))
            .collect();
        // 同一层的状态放了同样多的块，有满盘时第一个就是
        if children.first().is_some_and(|first| first.empty == B::ZERO) {
            ControlFlow::Break(children.swap_remove(0).placed)
        } else {
            ControlFlow::Continue(children)
        }
    };
    let mut tasks = vec![problem.root()];
    while tasks.len() < target {
        let next = expand(&tasks)?;
        let grew = next.len() > tasks.len();
        tasks = next;
        if !grew {
            break;
        }
    }
    for _ in 0..HEAD_REFINEMENTS {
        let Some(head) = tasks.first() else {
            break;
        };
        let children = expand(slice::from_ref(head))?;
        tasks.splice(..1, children);
    }
    ControlFlow::Continue(tasks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Puzzle;

    fn single_threaded<B: Bits>(problem: &Problem<B>) -> (Status, Option<crate::Tiling>, u64) {
        let monitor = Monitor::new();
        let mut search = Search::new(problem, LocalMemo::new(), &monitor);
        let status = search.run(&problem.root(), 0);
        (
            status,
            (status == Status::Found).then(|| search.tiling()),
            search.nodes(),
        )
    }

    #[test]
    fn split_finds_the_single_threaded_solution() {
        // 单线程约 400 万节点，有解
        let puzzle = Puzzle::new(9, 12, [0, 1, 1, 3, 5, 4, 13]).unwrap();
        let problem = Problem::<u128>::new(&puzzle);
        let (status, expected, nodes) = single_threaded(&problem);
        assert_eq!(status, Status::Found);
        assert!(nodes > PHASE_ONE_NODES);
        for threads in [2, 7, 32] {
            assert_eq!(
                split(&problem, &Monitor::new(), threads),
                Outcome::Solved(expected.clone().unwrap())
            );
        }
    }

    #[test]
    fn split_proves_unsolvable() {
        let puzzle = Puzzle::new(10, 10, [2, 0, 2, 2, 15, 0, 4]).unwrap();
        let problem = Problem::<u128>::new(&puzzle);
        assert_eq!(single_threaded(&problem).0, Status::Exhausted);
        assert_eq!(split(&problem, &Monitor::new(), 8), Outcome::Unsolvable);
    }

    #[test]
    fn frontier_follows_dfs_order() {
        let puzzle = Puzzle::new(8, 8, [5, 0, 1, 5, 2, 2, 1]).unwrap();
        let problem = Problem::<u64>::new(&puzzle);
        let ControlFlow::Continue(tasks) = frontier(&problem, 64) else {
            panic!("the frontier is too shallow to hold a solution");
        };
        assert!(tasks.len() >= 64);
        assert!(tasks[0].placed.len() > tasks[tasks.len() - 1].placed.len());
        // 每一步的分支序号 = (种类在顺序中的位置, 摆法在锚点表中的位置)；DFS 顺序即这些序列的字典序
        let rank = |state: &State<u64>| -> Vec<(usize, usize)> {
            state
                .placed
                .iter()
                .map(|&(kind, mask)| {
                    let k = usize::from(kind);
                    let placements = problem.board.placements(mask.trailing_zeros(), k);
                    (
                        problem.order().iter().position(|&o| o == kind).unwrap(),
                        placements.iter().position(|&m| m == mask).unwrap(),
                    )
                })
                .collect()
        };
        assert!(tasks.windows(2).all(|w| rank(&w[0]) < rank(&w[1])));
    }

    #[test]
    fn cancellation_stops_both_phases() {
        let puzzle = Puzzle::new(10, 10, [2, 0, 2, 2, 15, 0, 4]).unwrap();
        let problem = Problem::<u128>::new(&puzzle);
        let monitor = Monitor::new();
        monitor.cancel();
        let mut search = Search::new(&problem, LocalMemo::new(), &monitor);
        assert_eq!(search.run(&problem.root(), 0), Status::Aborted);
        assert_eq!(search.nodes(), super::super::search::CHECK_INTERVAL);
        drop(search);
        assert_eq!(monitor.nodes(), super::super::search::CHECK_INTERVAL);
        assert_eq!(split(&problem, &monitor, 4), Outcome::Cancelled);
    }

    #[test]
    fn node_limit_aborts_phase_one() {
        let puzzle = Puzzle::new(10, 10, [2, 0, 2, 2, 15, 0, 4]).unwrap();
        let problem = Problem::<u128>::new(&puzzle);
        let monitor = Monitor::new();
        let mut search =
            Search::new(&problem, LocalMemo::new(), &monitor).with_node_limit(PHASE_ONE_NODES);
        assert_eq!(search.run(&problem.root(), 0), Status::Aborted);
        assert!(search.nodes() >= PHASE_ONE_NODES && search.nodes() < PHASE_ONE_NODES + 1024);
        assert!(!monitor.is_cancelled());
    }
}
