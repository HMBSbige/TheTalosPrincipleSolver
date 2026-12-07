use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use talos_solver::{Monitor, Outcome, Puzzle, Tiling};

/// drop 时取消搜索并等待线程退出
pub(crate) struct SolveTask {
    puzzle: Puzzle,
    monitor: Arc<Monitor>,
    started: Instant,
    result: Receiver<Finished>,
    worker: Option<JoinHandle<()>>,
}

pub(crate) struct Finished {
    pub(crate) outcome: Outcome,
    /// 求解线程上实测的耗时，不含线程启动与界面轮询的延迟。
    pub(crate) elapsed: Duration,
}

pub(crate) enum Poll {
    Running,
    Done(Finished),
    Panicked,
}

impl SolveTask {
    /// 启动求解；结果送达后调用 `wake`，让界面在下一帧取走结果。
    pub(crate) fn spawn(puzzle: Puzzle, wake: impl FnOnce() + Send + 'static) -> Self {
        let monitor = Arc::new(Monitor::new());
        let (tx, result) = mpsc::sync_channel(1);
        let worker_monitor = Arc::clone(&monitor);
        let worker = thread::Builder::new()
            .name("solver".into())
            .spawn(move || {
                let started = Instant::now();
                let outcome = talos_solver::solve(&puzzle, &worker_monitor);
                let elapsed = started.elapsed();
                // 先发送再唤醒，被唤醒的那一帧一定取得到结果。
                // 发送只会在任务已被 drop 时失败，那时也没人需要结果了
                let _ = tx.send(Finished { outcome, elapsed });
                wake();
            })
            .expect("failed to spawn the solver thread");
        Self {
            puzzle,
            monitor,
            started: Instant::now(),
            result,
            worker: Some(worker),
        }
    }

    pub(crate) const fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub(crate) fn nodes(&self) -> u64 {
        self.monitor.nodes()
    }

    pub(crate) fn cancel(&self) {
        self.monitor.cancel();
    }

    /// 取走上次请求后求解线程发布的部分摆放，并请求下一份。
    pub(crate) fn preview(&self) -> Option<Tiling> {
        let preview = self.monitor.take_preview();
        self.monitor.request_preview();
        preview
    }

    pub(crate) fn poll(&self) -> Poll {
        match self.result.try_recv() {
            Ok(finished) => Poll::Done(finished),
            Err(TryRecvError::Empty) => Poll::Running,
            Err(TryRecvError::Disconnected) => Poll::Panicked,
        }
    }
}

impl Drop for SolveTask {
    fn drop(&mut self) {
        self.cancel();
        if let Some(worker) = self.worker.take() {
            // 线程 panic 已经由 poll 报告为 Panicked，这里只负责回收
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn puzzle(rows: u8, cols: u8, counts: [u8; 7]) -> Puzzle {
        Puzzle::new(rows, cols, counts).expect("valid puzzle")
    }

    #[test]
    fn delivers_the_outcome_and_wakes() {
        let (woken, wakes) = mpsc::channel();
        let task = SolveTask::spawn(puzzle(8, 8, [5, 0, 1, 5, 2, 2, 1]), move || {
            woken.send(()).expect("test is waiting");
        });
        wakes.recv().expect("wake is called once");
        // 唤醒之前结果已送达
        let finished = task.poll();
        assert!(matches!(
            finished,
            Poll::Done(Finished {
                outcome: Outcome::Solved(_),
                ..
            })
        ));
        assert!(task.nodes() > 0);
    }

    #[test]
    fn drop_cancels_and_joins() {
        let started = Instant::now();
        drop(SolveTask::spawn(
            puzzle(9, 12, [3, 0, 0, 5, 3, 2, 14]),
            || {},
        ));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
