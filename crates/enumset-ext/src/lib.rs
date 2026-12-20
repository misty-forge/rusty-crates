#![doc = include_str!("../README.md")]

use enumset::{EnumSet, EnumSetType};

pub mod convert;

/// Additional set operations for [`EnumSet`].
pub trait EnumSetExt<T: EnumSetType> {
    /// Returns whether the two sets share at least one value.
    fn intersects(&self, other: Self) -> bool;
    /// Returns whether this set contains every value in `other`.
    fn includes(&self, other: Self) -> bool;
}

impl<T: EnumSetType> EnumSetExt<T> for EnumSet<T> {
    #[inline]
    fn intersects(&self, other: Self) -> bool {
        !self.intersection(other).is_empty()
    }

    #[inline]
    fn includes(&self, other: Self) -> bool {
        self.intersection(other) == other
    }
}
