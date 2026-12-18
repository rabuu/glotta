use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

macro_rules! define_arena_id {
    ($(#[$attr:meta])* $vis:vis struct $name:ident;) => {
        $(#[$attr])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        $vis struct $name(usize);

        impl $crate::util::arena::ArenaId for $name {
            fn from_index(index: usize) -> Self {
                Self(index)
            }

            fn index(self) -> usize {
                self.0
            }
        }
    };
}

pub(crate) use define_arena_id;

pub trait ArenaId: Copy + Eq + Ord + fmt::Debug {
    fn from_index(index: usize) -> Self;
    fn index(self) -> usize;
}

#[derive(Debug, Clone)]
struct IndexedVec<T, I> {
    elements: Vec<T>,
    _id: PhantomData<I>,
}

impl<T, I: ArenaId> IndexedVec<T, I> {
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
            _id: PhantomData,
        }
    }

    pub fn from_vec(elements: Vec<T>) -> Self {
        Self {
            elements,
            _id: PhantomData,
        }
    }

    pub fn push(&mut self, value: T) -> I {
        let id = self.next_id();
        self.elements.push(value);
        id
    }

    pub fn get(&self, id: I) -> &T {
        let index = id.index();
        &self.elements[index]
    }

    pub fn get_mut(&mut self, id: I) -> &mut T {
        let index = id.index();
        &mut self.elements[index]
    }

    pub fn next_id(&self) -> I {
        let index = self.elements.len();
        I::from_index(index)
    }

    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn inner(&self) -> &[T] {
        &self.elements
    }

    pub fn ids(&self) -> impl ExactSizeIterator<Item = I> {
        (0..self.elements.len()).into_iter().map(I::from_index)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &T> {
        self.elements.iter()
    }

    pub fn iter_with_ids(&self) -> impl ExactSizeIterator<Item = (I, &T)> {
        self.elements
            .iter()
            .enumerate()
            .map(|(index, value)| (I::from_index(index), value))
    }

    pub fn into_iter_with_ids(self) -> impl ExactSizeIterator<Item = (I, T)> {
        self.elements
            .into_iter()
            .enumerate()
            .map(|(index, value)| (I::from_index(index), value))
    }
}

#[derive(Debug, Clone)]
pub struct Arena<T, I>(IndexedVec<T, I>);

impl<T, I: ArenaId> Arena<T, I> {
    pub fn new() -> Self {
        Self(IndexedVec::new())
    }

    pub fn push(&mut self, value: T) -> I {
        self.0.push(value)
    }

    pub fn get(&self, id: I) -> &T {
        self.0.get(id)
    }

    pub fn next_id(&self) -> I {
        self.0.next_id()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn inner(&self) -> &[T] {
        self.0.inner()
    }

    pub fn ids(&self) -> impl ExactSizeIterator<Item = I> {
        self.0.ids()
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &T> {
        self.0.iter()
    }

    pub fn iter_with_ids(&self) -> impl ExactSizeIterator<Item = (I, &T)> {
        self.0.iter_with_ids()
    }
}

#[derive(Debug, Clone)]
pub struct TotalMap<I, T>(IndexedVec<T, I>);

impl<I: ArenaId, T> TotalMap<I, T> {
    pub fn get(&self, id: I) -> &T {
        self.0.get(id)
    }
}

/// Builds a [TotalMap] *in parallel* to building up an [Arena].
#[derive(Debug, Clone)]
pub struct TotalMapPushBuilder<I, T>(IndexedVec<T, I>);

impl<I: ArenaId, T> TotalMapPushBuilder<I, T> {
    pub fn new() -> Self {
        Self(IndexedVec::new())
    }

    /// Push the next map value.
    ///
    /// Panics if the given ID does not match the actual next ID.
    pub fn push(&mut self, id: I, value: T) {
        assert_eq!(id, self.0.next_id());
        self.0.push(value);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn build(self) -> TotalMap<I, T> {
        TotalMap(self.0)
    }
}

/// Builds a [TotalMap] on top of a already *finished* [Arena].
#[derive(Debug, Clone)]
pub struct TotalMapFillBuilder<I, T>(IndexedVec<Option<T>, I>);

impl<I: ArenaId, T> TotalMapFillBuilder<I, T> {
    pub fn new<U>(arena: &Arena<U, I>) -> Self {
        let mut elements = Vec::with_capacity(arena.len());
        for _ in 0..arena.len() {
            elements.push(None);
        }
        Self(IndexedVec::from_vec(elements))
    }

    pub fn fill(&mut self, id: I, value: T) {
        *self.0.get_mut(id) = Some(value);
    }

    pub fn len(&self) -> usize {
        self.0.iter().filter(|e| e.is_some()).count()
    }

    pub fn build(self) -> Option<TotalMap<I, T>> {
        let mut elements = Vec::new();
        for (_, value) in self.0.into_iter_with_ids() {
            elements.push(value?);
        }
        Some(TotalMap(IndexedVec::from_vec(elements)))
    }
}

#[derive(Debug, Clone)]
pub struct PartialMap<I, T>(BTreeMap<I, T>);

impl<I: ArenaId, T> PartialMap<I, T> {
    pub fn get(&self, id: I) -> Option<&T> {
        self.0.get(&id)
    }
}

#[derive(Debug, Clone)]
pub struct PartialMapBuilder<I, T>(BTreeMap<I, T>);

impl<I: ArenaId, T> PartialMapBuilder<I, T> {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn insert(&mut self, id: I, value: T) -> Option<T> {
        self.0.insert(id, value)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn build(self) -> PartialMap<I, T> {
        PartialMap(self.0)
    }
}
