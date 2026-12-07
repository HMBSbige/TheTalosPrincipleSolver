use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use super::{
    bits::Bits,
    memo::Memo,
    problem::{Problem, State},
};
use crate::{Monitor, Tiling};

/// 每搜索这么多节点做一次检查点：发布进度、响应预览请求、判断是否该停。
pub(crate) const CHECK_INTERVAL: u64 = 1024;
/// 失败子树至少进入这么多后代才写入记忆：更小的子树重搜比占表便宜（实测快 8%，内存减半）。
const MIN_MEMO_WORK: u64 = 2;
/// 128 格最多 32 块。
const MAX_PIECES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Found,
    Exhausted,
    Aborted,
}

/// 单线程深度优先搜索：分支格固定取第一个空格，尝试每种仍有剩余的块在该格的所有摆法，
/// 已证明无解的状态记入失败记忆。
///
/// 记忆只会剪掉无解的子树，所以第一个解与记忆内容无关：结果完全确定。
pub(crate) struct Search<'a, B, M> {
    problem: &'a Problem<B>,
    memo: M,
    monitor: &'a Monitor,
    node_limit: u64,
    /// 并行阶段已找到解的最小子问题序号；序号更大的子问题不必再搜。
    best_task: Option<&'a AtomicUsize>,
    task: usize,
    counts: [u8; 7],
    count_index: u32,
    stack: Vec<(u8, B)>,
    nodes: u64,
    aborted: bool,
}

impl<'a, B: Bits, M: Memo> Search<'a, B, M> {
    pub(crate) fn new(problem: &'a Problem<B>, memo: M, monitor: &'a Monitor) -> Self {
        Self {
            problem,
            memo,
            monitor,
            node_limit: u64::MAX,
            best_task: None,
            task: 0,
            counts: [0; 7],
            count_index: 0,
            stack: Vec::with_capacity(MAX_PIECES),
            nodes: 0,
            aborted: false,
        }
    }

    pub(crate) fn with_node_limit(mut self, limit: u64) -> Self {
        self.node_limit = limit;
        self
    }

    pub(crate) fn with_best_task(mut self, best_task: &'a AtomicUsize) -> Self {
        self.best_task = Some(best_task);
        self
    }

    /// 从 `state` 搜索；`task` 是并行阶段的子问题序号。
    pub(crate) fn run(&mut self, state: &State<B>, task: usize) -> Status {
        self.task = task;
        self.counts = state.counts;
        self.count_index = self.problem.count_index(state.counts);
        self.stack.clone_from(&state.placed);
        self.aborted = false;
        if self.dfs(state.empty, self.problem.key(state.empty, self.count_index)) {
            Status::Found
        } else if self.aborted {
            Status::Aborted
        } else {
            Status::Exhausted
        }
    }

    /// 当前已放下的块；找到解后就是完整铺法。
    pub(crate) fn tiling(&self) -> Tiling {
        self.problem.tiling(&self.stack)
    }

    #[cfg(test)]
    pub(crate) const fn nodes(&self) -> u64 {
        self.nodes
    }

    fn dfs(&mut self, empty: B, key: u64) -> bool {
        self.nodes += 1;
        if self.nodes.is_multiple_of(CHECK_INTERVAL) && !self.checkpoint() {
            self.aborted = true;
            return false;
        }
        if self.memo.contains(key) {
            return false;
        }
        let start = self.nodes;
        if self.expand(empty) {
            return true;
        }
        if !self.aborted && self.nodes - start >= MIN_MEMO_WORK {
            self.memo.insert(key);
        }
        false
    }

    fn expand(&mut self, empty: B) -> bool {
        let problem = self.problem;
        let anchor = empty.trailing_zeros();
        for &kind in problem.order() {
            let k = usize::from(kind);
            if self.counts[k] == 0 {
                continue;
            }
            let child_index = self.count_index - problem.radix(k);
            for &piece in problem.board.placements(anchor, k) {
                if piece & empty != piece {
                    continue;
                }
                let rest = empty ^ piece;
                if rest == B::ZERO {
                    self.stack.push((kind, piece));
                    return true;
                }
                let key = problem.key(rest, child_index);
                self.memo.prefetch(key);
                if !problem.admits(rest, piece, k, self.counts) {
                    continue;
                }
                self.counts[k] -= 1;
                self.count_index = child_index;
                self.stack.push((kind, piece));
                if self.dfs(rest, key) {
                    return true;
                }
                self.stack.pop();
                self.count_index += problem.radix(k);
                self.counts[k] += 1;
                if self.aborted {
                    return false;
                }
            }
        }
        false
    }

    /// 返回是否继续搜索。
    #[cold]
    #[inline(never)]
    fn checkpoint(&self) -> bool {
        let monitor = self.monitor;
        monitor.add_nodes(CHECK_INTERVAL);
        if monitor.take_preview_request() {
            monitor.publish_preview(self.tiling());
        }
        let superseded = self
            .best_task
            .is_some_and(|best| best.load(Relaxed) < self.task);
        !(monitor.is_cancelled() || self.nodes >= self.node_limit || superseded)
    }
}

impl<B, M> Drop for Search<'_, B, M> {
    /// 补上最后不满一个检查间隔的节点，使结束后的进度是精确值。
    fn drop(&mut self) {
        self.monitor.add_nodes(self.nodes % CHECK_INTERVAL);
    }
}
