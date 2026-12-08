use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
};

use crate::Tiling;

/// 求解线程与观察者（如界面）之间共享的状态：取消、进度与实时预览。
///
/// 每次求解用一个新的 `Monitor`，通常放在 `Arc` 里交给求解线程。
#[derive(Debug, Default)]
pub struct Monitor {
    cancelled: AtomicBool,
    nodes: AtomicU64,
    preview_requested: AtomicBool,
    preview: Mutex<Option<Tiling>>,
}

impl Monitor {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 请求取消；求解随后返回 [`Outcome::Cancelled`](crate::Outcome::Cancelled)。
    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }

    /// 已搜索的节点数。求解途中各搜索线程每 1024 个节点汇报一次，读数会滞后；求解结束后是精确值。
    #[must_use]
    pub fn nodes(&self) -> u64 {
        self.nodes.load(Relaxed)
    }

    /// 请求一份当前部分摆放的快照，求解线程会在下一个检查点发布，之后用 [`Self::take_preview`] 取走。
    pub fn request_preview(&self) {
        self.preview_requested.store(true, Relaxed);
    }

    #[must_use]
    pub fn take_preview(&self) -> Option<Tiling> {
        self.preview
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    pub(crate) fn add_nodes(&self, nodes: u64) {
        self.nodes.fetch_add(nodes, Relaxed);
    }

    /// 读取并清除预览请求；只有一个线程能拿到同一次请求。
    pub(crate) fn take_preview_request(&self) -> bool {
        self.preview_requested.load(Relaxed) && self.preview_requested.swap(false, Relaxed)
    }

    pub(crate) fn publish_preview(&self, tiling: Tiling) {
        *self.preview.lock().unwrap_or_else(PoisonError::into_inner) = Some(tiling);
    }
}
