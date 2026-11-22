use std::marker::PhantomData;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArenaIndex<T> {
    raw: usize,
    _marker: PhantomData<fn() -> T>,
}

impl<T> From<usize> for ArenaIndex<T> {
    fn from(value: usize) -> Self {
        Self {
            raw: value,
            _marker: PhantomData,
        }
    }
}

impl<T> Into<usize> for ArenaIndex<T> {
    fn into(self) -> usize {
        self.raw
    }
}

#[derive(Debug, Clone)]
pub struct Arena<T> {
    data: Vec<T>,
}

impl<T> Arena<T> {
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    pub fn alloc(&mut self, value: T) -> ArenaIndex<T> {
        let index = ArenaIndex::from(self.data.len());
        self.data.push(value);
        index
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.data.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.data.iter_mut()
    }

    pub fn iter_with_indices(&self) -> impl Iterator<Item = (ArenaIndex<T>, &T)> {
        self.data
            .iter()
            .enumerate()
            .map(|(i, v)| (ArenaIndex::from(i), v))
    }

    pub fn get(&self, index: ArenaIndex<T>) -> &T {
        let index: usize = index.into();
        &self.data[index]
    }

    pub fn get_mut(&mut self, index: ArenaIndex<T>) -> &mut T {
        let index: usize = index.into();
        &mut self.data[index]
    }

    pub fn first(&self) -> Option<&T> {
        self.data.first()
    }

    pub fn last(&self) -> Option<&T> {
        self.data.last()
    }
}
