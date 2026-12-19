use crate::{
    entity::{StorageEntity, StorageEntityIndex},
    high_entity::{HighEntity, HighEntityIndex},
};

#[derive(Debug)]
#[allow(dead_code)]
pub struct Player<'a> {
    entity_index: StorageEntityIndex,
    entity: &'a StorageEntity,
    high_entity_index: HighEntityIndex,
    high_entity: &'a HighEntity,
    controller_index: usize,
    primary: bool,
    enabled: bool,
}

impl<'a> Player<'a> {
    #[inline]
    #[must_use]
    pub fn new(
        entity_index: StorageEntityIndex,
        entity: &'a StorageEntity,
        high_entity_index: HighEntityIndex,
        high_entity: &'a HighEntity,
        controller_index: usize,
        primary: bool,
        enabled: bool,
    ) -> Self {
        Self {
            entity_index,
            entity,
            high_entity_index,
            high_entity,
            controller_index,
            primary,
            enabled,
        }
    }

    #[inline]
    #[must_use]
    pub fn entity_index(&self) -> StorageEntityIndex {
        self.entity_index
    }

    #[inline]
    #[must_use]
    pub fn entity(&self) -> &StorageEntity {
        self.entity
    }

    #[inline]
    #[must_use]
    pub fn high_entity(&self) -> &HighEntity {
        self.high_entity
    }
}

#[derive(Debug)]
#[allow(dead_code)]
pub struct PlayerMut<'a> {
    entity_index: StorageEntityIndex,
    entity: &'a mut StorageEntity,
    high_entity_index: HighEntityIndex,
    high_entity: &'a mut HighEntity,
    controller_index: usize,
    primary: bool,
    enabled: bool,
}

impl<'a> PlayerMut<'a> {
    #[inline]
    #[must_use]
    pub fn new(
        entity_index: StorageEntityIndex,
        entity: &'a mut StorageEntity,
        high_entity_index: HighEntityIndex,
        high_entity: &'a mut HighEntity,
        controller_index: usize,
        primary: bool,
        enabled: bool,
    ) -> Self {
        Self {
            entity_index,
            entity,
            high_entity_index,
            high_entity,
            controller_index,
            primary,
            enabled,
        }
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn entity_index(&self) -> StorageEntityIndex {
        self.entity_index
    }

    #[inline]
    #[must_use]
    pub fn entity(&mut self) -> &mut StorageEntity {
        self.entity
    }

    #[inline]
    #[must_use]
    pub fn high_entity(&mut self) -> &mut HighEntity {
        self.high_entity
    }
}
