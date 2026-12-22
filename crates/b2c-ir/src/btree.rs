//! Collecting into a `BTreeSet` or a `BTreeMap` one item at a time.
//!
//! `collect()` into a `BTreeSet` or a `BTreeMap` (and `From<[_; N]>`)
//! gathers the items in a `Vec`, sorts it with the stable sort and builds
//! the tree from it, so the WebAssembly core carries a copy of the stable
//! sort and of the bulk builder for every element type collected that way
//! (expr-slots.md §5, R13s). [`CollectBTree`] inserts the items one by one
//! instead, as `Extend` does, which reuses the tree's `insert`.
//!
//! The result is the same set or map: both keep one entry per key, in key
//! order, with the value of the last item of that key. They differ only in
//! *which* of several equal keys is kept (`collect` keeps the last, `insert`
//! the first), which no caller can tell apart: every key type collected
//! with these methods has an `Ord` under which equal keys are equal values
//! (strings, numbers, IDs, derived orders, and references to them, whose
//! addresses the compiler never compares).

use std::collections::{BTreeMap, BTreeSet};

/// `collect()` into a `BTreeSet` or a `BTreeMap` by inserting each item.
pub trait CollectBTree: Iterator + Sized {
    /// The items as a set, inserted one at a time.
    fn collect_set(self) -> BTreeSet<Self::Item>
    where
        Self::Item: Ord,
    {
        let mut set = BTreeSet::new();
        set.extend(self);
        set
    }

    /// The pairs as a map, inserted one at a time: a later value of a key
    /// replaces an earlier one, as with `collect()`.
    fn collect_map<K: Ord, V>(self) -> BTreeMap<K, V>
    where
        Self: Iterator<Item = (K, V)>,
    {
        let mut map = BTreeMap::new();
        map.extend(self);
        map
    }
}

impl<I: Iterator> CollectBTree for I {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_as_collect() {
        let items = [3, 1, 2, 3, 1];
        assert_eq!(items.iter().collect_set(), items.iter().collect::<BTreeSet<_>>());
        let pairs = [(2, "b"), (1, "a"), (2, "c")];
        assert_eq!(
            pairs.into_iter().collect_map(),
            pairs.into_iter().collect::<BTreeMap<_, _>>()
        );
        assert_eq!(pairs.into_iter().collect_map::<i32, &str>()[&2], "c");
        assert!(std::iter::empty::<u8>().collect_set().is_empty());
    }
}
