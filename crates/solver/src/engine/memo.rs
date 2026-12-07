//! 失败记忆：记录已证明无解的状态键。键是完整状态，所以丢掉条目只会导致重搜，不会误判。

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub(crate) trait Memo {
    fn contains(&self, key: u64) -> bool;
    fn insert(&mut self, key: u64);
    fn prefetch(&self, key: u64);
}

/// 键永不为 0，空槽用 0 表示。
const EMPTY: u64 = 0;
const WAYS: usize = 8;

/// Fibonacci 散列：高位依赖键的每一位，用高位取桶号。
#[inline]
fn hash(key: u64) -> u64 {
    key.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// 一个桶正好是一条缓存行，查找只扫这 8 个槽。
#[derive(Clone, Copy)]
#[repr(align(64))]
struct Bucket([u64; WAYS]);

/// 从 512 桶开始，占用过半就翻倍；用高位取桶号，桶 i 恰好拆成 2i 和 2i + 1，重排不会溢出。
/// 到上限后不再增长，满桶按先进先出淘汰：内存有界且超限后平滑退化，而“满了就清空”要多搜数倍节点。
pub(crate) struct LocalMemo {
    buckets: Vec<Bucket>,
    shift: u32,
    len: usize,
}

impl LocalMemo {
    const INITIAL_LOG2: u32 = 9;
    const MAX_LOG2: u32 = 21;

    pub(crate) fn new() -> Self {
        Self {
            buckets: vec![Bucket([EMPTY; WAYS]); 1 << Self::INITIAL_LOG2],
            shift: u64::BITS - Self::INITIAL_LOG2,
            len: 0,
        }
    }

    #[inline]
    #[expect(clippy::cast_possible_truncation, reason = "结果小于桶数")]
    fn index(&self, key: u64) -> usize {
        (hash(key) >> self.shift) as usize
    }

    #[cold]
    fn grow(&mut self) {
        let shift = self.shift - 1;
        let mut buckets = vec![Bucket([EMPTY; WAYS]); self.buckets.len() * 2];
        for key in self
            .buckets
            .iter()
            .flat_map(|b| b.0)
            .filter(|&k| k != EMPTY)
        {
            #[expect(clippy::cast_possible_truncation, reason = "结果小于桶数")]
            let bucket = &mut buckets[(hash(key) >> shift) as usize].0;
            if let Some(slot) = bucket.iter_mut().find(|slot| **slot == EMPTY) {
                *slot = key;
            }
        }
        self.buckets = buckets;
        self.shift = shift;
    }
}

impl Memo for LocalMemo {
    #[inline]
    fn contains(&self, key: u64) -> bool {
        self.buckets[self.index(key)].0.contains(&key)
    }

    #[inline]
    fn insert(&mut self, key: u64) {
        if self.len * 2 > self.buckets.len() * WAYS && self.shift > u64::BITS - Self::MAX_LOG2 {
            self.grow();
        }
        let index = self.index(key);
        let bucket = &mut self.buckets[index].0;
        if let Some(slot) = bucket.iter_mut().find(|slot| **slot == EMPTY) {
            *slot = key;
            self.len += 1;
        } else {
            // 槽按插入先后排列，丢掉最旧的
            bucket.copy_within(1.., 0);
            bucket[WAYS - 1] = key;
        }
    }

    #[inline]
    fn prefetch(&self, key: u64) {
        prefetch(&self.buckets[self.index(key)]);
    }
}

/// 并行阶段各线程共用的无锁有损表：4 路组相联，读写都是单个 u64 的 Relaxed 原子操作。
///
/// 读到的要么是完整的键要么是 0，不会撕裂；并发覆盖只会丢条目。
#[derive(Clone, Copy)]
pub(crate) struct SharedMemo<'a> {
    slots: &'a [AtomicU64],
    shift: u32,
}

impl<'a> SharedMemo<'a> {
    const WAYS: usize = 4;

    /// `slots` 的长度须是 2 的幂且全为 0。
    pub(crate) fn new(slots: &'a [AtomicU64]) -> Self {
        assert!(slots.len().is_power_of_two() && slots.len() >= Self::WAYS);
        Self {
            slots,
            shift: u64::BITS - slots.len().ilog2(),
        }
    }

    #[inline]
    #[expect(clippy::cast_possible_truncation, reason = "结果小于槽数")]
    fn set(&self, key: u64) -> &'a [AtomicU64] {
        let start = (hash(key) >> self.shift) as usize & !(Self::WAYS - 1);
        &self.slots[start..start + Self::WAYS]
    }
}

impl Memo for SharedMemo<'_> {
    #[inline]
    fn contains(&self, key: u64) -> bool {
        self.set(key).iter().any(|slot| slot.load(Relaxed) == key)
    }

    #[inline]
    #[expect(clippy::cast_possible_truncation, reason = "只取低两位")]
    fn insert(&mut self, key: u64) {
        // 用与组号无关的位选路，减少同组键互相覆盖
        let way = (key ^ key >> 17) as usize & (Self::WAYS - 1);
        self.set(key)[way].store(key, Relaxed);
    }

    #[inline]
    fn prefetch(&self, key: u64) {
        prefetch(&self.set(key)[0]);
    }
}

#[cfg(target_arch = "x86_64")]
#[inline]
#[expect(
    unsafe_code,
    reason = "稳定版没有安全的预取接口（std::hint::prefetch_read 仍未稳定）"
)]
fn prefetch<T>(item: &T) {
    use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
    // SAFETY: 预取只是提示，不会解引用指针，指针无效也不会出错；SSE 属于 x86_64 基线指令集。
    unsafe { _mm_prefetch::<_MM_HINT_T0>(std::ptr::from_ref(item).cast()) }
}

#[cfg(not(target_arch = "x86_64"))]
#[inline]
fn prefetch<T>(_item: &T) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_memo_grows_without_losing_keys() {
        let mut memo = LocalMemo::new();
        let keys: Vec<u64> = (1..=20_000).map(|k| k * 0x1_0001).collect();
        for &k in &keys {
            memo.insert(k);
        }
        assert!(memo.buckets.len() > 1 << LocalMemo::INITIAL_LOG2);
        assert!(keys.iter().all(|&k| memo.contains(k)));
        assert!(!memo.contains(7));
    }

    #[test]
    fn full_bucket_evicts_oldest() {
        let mut memo = LocalMemo::new();
        // 同一桶的键：散列高位相同
        let target = memo.index(1);
        let same: Vec<u64> = (1..)
            .filter(|&k| memo.index(k) == target)
            .take(WAYS + 1)
            .collect();
        for &k in &same {
            memo.insert(k);
        }
        assert!(!memo.contains(same[0]));
        assert!(same[1..].iter().all(|&k| memo.contains(k)));
    }

    #[test]
    fn shared_memo_round_trip() {
        let mut storage = vec![0; 1 << 10];
        let mut memo = SharedMemo::new(AtomicU64::from_mut_slice(&mut storage));
        for k in 1..=100 {
            memo.insert(k);
        }
        assert!(memo.contains(100));
        assert!(!memo.contains(1000));
    }
}
