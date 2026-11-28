use crate::chunk::Chunk;
use crate::chunk_key::ChunkKey;
use handmade_hero_interface::units::si::length::Length;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

#[derive(Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub struct World {
    // TODO - Store something along with chunks.
    #[expect(clippy::zero_sized_map_values)]
    chunks: HashMap<ChunkKey, Chunk>,
    tile_size: Length,
    rows: u8,
    columns: u8,
}

impl World {
    pub const TILE_ROWS: u8 = 9;
    pub const TILE_COLUMNS: u8 = 17;

    #[inline]
    #[must_use]
    #[expect(clippy::zero_sized_map_values)]
    pub fn new(rows: u8, columns: u8, tile_size: Length) -> Self {
        let chunks = HashMap::new();
        Self {
            chunks,
            tile_size,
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
    pub fn tile_size(&self) -> Length {
        self.tile_size
    }

    pub fn add_chunk(&mut self, key: ChunkKey) -> (&mut Chunk, bool) {
        let entry = self.chunks.entry(key);
        match entry {
            Entry::Occupied(o) => (o.into_mut(), false),
            Entry::Vacant(v) => (v.insert(Chunk), true),
        }
    }

    #[inline]
    #[must_use]
    pub fn get_chunk(&self, key: ChunkKey) -> Option<&Chunk> {
        self.chunks.get(&key)
    }
}
