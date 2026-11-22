use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};

#[derive(Debug, Serialize, Deserialize)]
pub struct Chunk {
    tiles: Vec<u8>,
    rows: u8,
    columns: u8,
}

impl Chunk {
    #[inline]
    #[must_use]
    pub fn new(rows: u8, columns: u8) -> Self {
        let tiles = vec![0; usize::from(rows) * usize::from(columns)];
        Self {
            tiles,
            rows,
            columns,
        }
    }

    #[inline]
    #[must_use]
    pub fn rows(&self) -> u8 {
        self.rows
    }

    #[inline]
    #[must_use]
    pub fn columns(&self) -> u8 {
        self.columns
    }

    #[inline]
    #[must_use]
    fn offset_of(&self, row: u8, column: u8) -> usize {
        usize::from(row) * usize::from(self.columns) + usize::from(column)
    }
}

impl Index<(u8, u8)> for Chunk {
    type Output = u8;

    #[inline]
    fn index(&self, index: (u8, u8)) -> &Self::Output {
        let (row, column) = index;
        let offset = self.offset_of(row, column);
        &self.tiles[offset]
    }
}

impl IndexMut<(u8, u8)> for Chunk {
    #[inline]
    fn index_mut(&mut self, index: (u8, u8)) -> &mut Self::Output {
        let (row, column) = index;
        let offset = self.offset_of(row, column);
        &mut self.tiles[offset]
    }
}
