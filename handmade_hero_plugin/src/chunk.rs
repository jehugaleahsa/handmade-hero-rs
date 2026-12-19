use serde::{Deserialize, Serialize};

use crate::entity::StorageEntityIndex;

/// A region of the world that has been generated.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Chunk {
    low_entity_indexes: Vec<StorageEntityIndex>,
    initialized: bool,
}

impl Chunk {
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            low_entity_indexes: Vec::new(),
            initialized: false,
        }
    }

    #[inline]
    #[must_use]
    pub fn initialized(&self) -> bool {
        self.initialized
    }

    #[inline]
    pub fn set_initialized(&mut self) {
        self.initialized = true;
    }

    #[inline]
    pub fn entity_indexes(&self) -> impl Iterator<Item = StorageEntityIndex> {
        self.low_entity_indexes.iter().copied()
    }

    #[inline]
    pub fn add_entity_index(&mut self, entity_index: StorageEntityIndex) {
        self.low_entity_indexes.push(entity_index);
    }

    pub fn remove_entity_index(&mut self, entity_index: StorageEntityIndex) {
        let position = self
            .low_entity_indexes
            .iter()
            .position(|i| *i == entity_index);
        if let Some(index) = position {
            self.low_entity_indexes.swap_remove(index);
        }
    }
}
