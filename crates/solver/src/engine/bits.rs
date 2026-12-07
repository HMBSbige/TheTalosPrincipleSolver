use std::{
    fmt::Debug,
    ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, Not, Shl, Shr},
};

/// 单字位棋盘：u64 或 u128，第 i 位对应布局中的第 i 格。
pub(crate) trait Bits:
    Copy
    + Eq
    + Debug
    + Send
    + Sync
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Not<Output = Self>
    + Shl<u32, Output = Self>
    + Shr<u32, Output = Self>
    + BitAndAssign
    + BitOrAssign
{
    const ZERO: Self;
    const BITS: u32;

    fn bit(index: u32) -> Self;
    fn trailing_zeros(self) -> u32;
    fn count_ones(self) -> u32;
    fn isolate_lowest_one(self) -> Self;
    fn low_u64(self) -> u64;
}

macro_rules! impl_bits {
    ($t:ty, $($low_u64:tt)*) => {
        impl Bits for $t {
            const ZERO: Self = 0;
            const BITS: u32 = <$t>::BITS;

            #[inline]
            fn bit(index: u32) -> Self {
                1 << index
            }

            #[inline]
            fn trailing_zeros(self) -> u32 {
                <$t>::trailing_zeros(self)
            }

            #[inline]
            fn count_ones(self) -> u32 {
                <$t>::count_ones(self)
            }

            #[inline]
            fn isolate_lowest_one(self) -> Self {
                <$t>::isolate_lowest_one(self)
            }

            #[inline]
            $($low_u64)*
        }
    };
}

impl_bits!(
    u64,
    fn low_u64(self) -> u64 {
        self
    }
);
impl_bits!(
    u128,
    #[expect(clippy::cast_possible_truncation, reason = "截断正是所需")]
    fn low_u64(self) -> u64 {
        self as u64
    }
);
