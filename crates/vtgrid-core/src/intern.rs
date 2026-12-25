//! An append-only interner: each distinct value gets a stable `u32` id. Growth is bounded by
//! the input (a value enters only when an operation produces it).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

#[derive(Clone, Debug, Default)]
pub(crate) struct Interner<K> {
    list: Vec<K>,
    index: BTreeMap<K, u32>,
}

impl<K: Ord + Clone> Interner<K> {
    pub(crate) fn new() -> Interner<K> {
        Interner {
            list: Vec::new(),
            index: BTreeMap::new(),
        }
    }

    pub(crate) fn intern<Q>(&mut self, key: &Q) -> u32
    where
        K: core::borrow::Borrow<Q>,
        Q: Ord + ?Sized + alloc::borrow::ToOwned<Owned = K>,
    {
        if let Some(&id) = self.index.get(key) {
            return id;
        }
        let id = u32::try_from(self.list.len()).unwrap_or(u32::MAX);
        self.list.push(key.to_owned());
        self.index.insert(key.to_owned(), id);
        id
    }

    pub(crate) fn lookup<Q>(&self, key: &Q) -> Option<u32>
    where
        K: core::borrow::Borrow<Q>,
        Q: Ord + ?Sized,
    {
        self.index.get(key).copied()
    }

    pub(crate) fn get(&self, id: u32) -> &K {
        &self.list[id as usize]
    }
}
