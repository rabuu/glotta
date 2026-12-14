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
pub struct Arena<T, I> {
    inner: Vec<T>,
    _id: PhantomData<I>,
}

impl<T, I: ArenaId> Arena<T, I> {
    pub fn new() -> Self {
        Self {
            inner: Vec::new(),
            _id: PhantomData,
        }
    }

    pub fn insert(&mut self, value: T) -> I {
        let id = self.next_id();
        self.inner.push(value);
        id
    }

    pub fn get(&self, id: I) -> &T {
        let index = id.index();
        &self.inner[index]
    }

    pub fn next_id(&self) -> I {
        let index = self.inner.len();
        I::from_index(index)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn inner(&self) -> &[T] {
        &self.inner
    }

    pub fn ids(&self) -> impl ExactSizeIterator<Item = I> {
        (0..self.inner.len()).into_iter().map(I::from_index)
    }

    pub fn iter_with_ids(&self) -> impl ExactSizeIterator<Item = (I, &T)> {
        self.inner
            .iter()
            .enumerate()
            .map(|(index, value)| (I::from_index(index), value))
    }
}

#[derive(Debug, Clone)]
pub struct TotalMap<I, T> {
    inner: Vec<T>,
    _id: PhantomData<I>,
}
