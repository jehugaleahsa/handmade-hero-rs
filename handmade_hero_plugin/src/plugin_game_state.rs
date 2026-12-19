use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use crate::entity::{StorageEntity, StorageEntityIndex};
use crate::high_entity::HighEntityIndex;
use crate::player::{Player, PlayerMut};
use crate::plugin_audio_state::PluginAudioState;
use crate::world::World;
use crate::world_coordinate::WorldCoordinate;
use crate::{chunk_key::ChunkKey, high_entity::HighEntity};
use handmade_hero_interface::units::si::length::Length;
use handmade_hero_interface::vector_2d::Vector2d;
use serde::{Deserialize, Serialize};
use uom::si::length::meter;

#[derive(Debug, Serialize, Deserialize)]
pub struct PluginGameState {
    entities: Vec<StorageEntity>,
    high_entities: Vec<HighEntity>,
    high_entity_lookup: HashMap<StorageEntityIndex, HighEntityIndex>,
    world: World,
    camera_position: WorldCoordinate,
    audio: PluginAudioState,
    primary_controller_index: Option<usize>,
    player_disabled: HashSet<StorageEntityIndex>,
    controller_player_indexes: Vec<Option<StorageEntityIndex>>,
    zoom: f32,
}

impl PluginGameState {
    pub const KEYBOARD_INDEX: usize = 0;

    #[must_use]
    pub fn new() -> Self {
        let tile_size = Length::new::<meter>(1.4);
        let world = World::new(World::TILE_ROWS, World::TILE_COLUMNS, tile_size);
        let current_chunk_key = ChunkKey::at_x_y_z(0, 0, 0);
        let camera_position = WorldCoordinate::new(&world, current_chunk_key).centered();
        Self {
            entities: Vec::new(),
            high_entities: Vec::new(),
            high_entity_lookup: HashMap::new(),
            world,
            camera_position,
            audio: PluginAudioState::new(),
            primary_controller_index: None,
            controller_player_indexes: Vec::new(),
            player_disabled: HashSet::new(),
            zoom: 1.0,
        }
    }

    #[inline]
    #[must_use]
    pub fn entity(&self, index: StorageEntityIndex) -> Option<&StorageEntity> {
        self.entities.get(index.0)
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn entity_mut(&mut self, index: StorageEntityIndex) -> Option<&mut StorageEntity> {
        self.entities.get_mut(index.0)
    }

    #[inline]
    pub fn entities(&self) -> impl Iterator<Item = &StorageEntity> {
        self.entities.iter()
    }

    #[inline]
    #[must_use]
    pub fn high_entity(&self, index: HighEntityIndex) -> Option<&HighEntity> {
        self.high_entities.get(index.0)
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn high_entity_mut(&mut self, index: HighEntityIndex) -> Option<&mut HighEntity> {
        self.high_entities.get_mut(index.0)
    }

    #[inline]
    pub fn high_entities(&self) -> impl Iterator<Item = &HighEntity> {
        self.high_entities.iter()
    }

    #[inline]
    #[must_use]
    pub fn high_entity_count(&self) -> usize {
        self.high_entities.len()
    }

    #[inline]
    pub fn remove_high_entity(&mut self, index: HighEntityIndex) {
        let removed = self.high_entities.swap_remove(index.0);
        self.high_entity_lookup.remove(&removed.index());
        // `swap_remove` fills the gap with the last high entity, whose lookup entry still
        // names the slot it was moved out of.
        if let Some(moved) = self.high_entities.get(index.0) {
            self.high_entity_lookup.insert(moved.index(), index);
        }
    }

    #[inline]
    #[must_use]
    pub fn find_high_entity_index(
        &self,
        entity_index: StorageEntityIndex,
    ) -> Option<HighEntityIndex> {
        self.high_entity_lookup.get(&entity_index).copied()
    }

    #[inline]
    #[must_use]
    pub fn camera_position(&self) -> &WorldCoordinate {
        &self.camera_position
    }

    #[inline]
    #[must_use]
    pub fn camera_position_mut(&mut self) -> &mut WorldCoordinate {
        &mut self.camera_position
    }

    #[inline]
    #[must_use]
    pub fn world(&self) -> &World {
        &self.world
    }

    #[inline]
    #[must_use]
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn audio(&self) -> &PluginAudioState {
        &self.audio
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn audio_mut(&mut self) -> &mut PluginAudioState {
        &mut self.audio
    }

    #[inline]
    #[must_use]
    pub fn primary_controller_index(&self) -> Option<usize> {
        self.primary_controller_index
    }

    #[inline]
    pub fn set_primary_controller_index(&mut self, index: usize) {
        self.primary_controller_index = Some(index);
    }

    #[inline]
    pub fn clear_primary_controller_index(&mut self) {
        self.primary_controller_index = None;
    }

    #[inline]
    #[cfg(feature = "tile_render_debug")]
    pub fn players(&self) -> impl Iterator<Item = &StorageEntity> {
        self.controller_player_indexes
            .iter()
            .filter_map(|o| o.and_then(|i| self.entity(i)))
    }

    #[inline]
    #[must_use]
    pub fn player_index_by_controller_index(
        &self,
        controller_index: usize,
    ) -> Option<StorageEntityIndex> {
        self.controller_player_indexes
            .get(controller_index)
            .and_then(|i| *i)
    }

    pub fn map_controller_to_player_index(
        &mut self,
        controller_index: usize,
        entity_index: StorageEntityIndex,
    ) {
        if controller_index >= self.controller_player_indexes.len() {
            self.controller_player_indexes
                .resize(controller_index + 1, None);
        }
        self.controller_player_indexes[controller_index] = Some(entity_index);
    }

    pub fn player_by_controller_index(&self, controller_index: usize) -> Option<Player<'_>> {
        let entity_index = self.player_index_by_controller_index(controller_index)?;
        let high_index = self.find_high_entity_index(entity_index)?;
        let high_entity = self.high_entity(high_index)?;
        let entity = self.entity(entity_index)?;
        let primary = self
            .primary_controller_index
            .is_some_and(|ix| ix == controller_index);
        let enabled = !self.is_player_disabled(entity_index);
        let player = Player::new(
            entity_index,
            entity,
            high_index,
            high_entity,
            controller_index,
            primary,
            enabled,
        );
        Some(player)
    }

    pub fn player_by_controller_index_mut(
        &mut self,
        controller_index: usize,
    ) -> Option<PlayerMut<'_>> {
        let entity_index = self.player_index_by_controller_index(controller_index)?;
        let high_index = self.find_high_entity_index(entity_index)?;
        let high_entity = self.high_entities.get_mut(high_index.0)?;
        let entity = self.entities.get_mut(entity_index.0)?;
        let primary = self
            .primary_controller_index
            .is_some_and(|ix| ix == controller_index);
        let enabled = !self.player_disabled.contains(&entity_index);
        let player = PlayerMut::new(
            entity_index,
            entity,
            high_index,
            high_entity,
            controller_index,
            primary,
            enabled,
        );
        Some(player)
    }

    pub fn add_entity(&mut self, entity: StorageEntity) -> StorageEntityIndex {
        let index = StorageEntityIndex(self.entities.len());
        let chunk_key = entity.coordinate().chunk_key();
        self.entities.push(entity);
        let (chunk, _) = self.world.get_or_add_chunk(chunk_key);
        chunk.add_entity_index(index);
        index
    }

    /// Adds an entity, makes it high, and returns its entity index.
    pub fn add_entity_as_high(
        &mut self,
        entity: StorageEntity,
        center: &WorldCoordinate,
    ) -> StorageEntityIndex {
        let index = self.add_entity(entity);
        self.make_high_entity_relative_to(index, center);
        index
    }

    fn make_high_entity_relative_to(
        &mut self,
        entity_index: StorageEntityIndex,
        center: &WorldCoordinate,
    ) -> HighEntityIndex {
        let entity = &self.entities[entity_index.0];
        let position = center.distance_to(entity.coordinate());
        self.make_high_entity(entity_index, position)
    }

    pub fn make_high_entities(
        &mut self,
        center: &WorldCoordinate,
        chunk_key: ChunkKey,
        max_width: Length,
        max_height: Length,
    ) {
        let Some(chunk) = self.world.get_chunk(chunk_key) else {
            return;
        };
        for entity_index in chunk.entity_indexes() {
            let Some(entity) = self.entities.get(entity_index.0) else {
                continue;
            };
            let distance = center.distance_to(entity.coordinate());
            if distance.x().abs() > max_width || distance.y().abs() > max_height {
                continue;
            }
            match self.high_entity_lookup.entry(entity_index) {
                Entry::Vacant(entry) => {
                    let high_entity = HighEntity::new(entity_index, distance);
                    let high_entity_index = HighEntityIndex(self.high_entities.len());
                    self.high_entities.push(high_entity);
                    entry.insert(high_entity_index);
                }
                Entry::Occupied(_) => {}
            }
        }
    }

    fn make_high_entity(
        &mut self,
        entity_index: StorageEntityIndex,
        position: Vector2d<Length>,
    ) -> HighEntityIndex {
        match self.high_entity_lookup.entry(entity_index) {
            Entry::Occupied(e) => *e.get(),
            Entry::Vacant(e) => {
                let high_entity = HighEntity::new(entity_index, position);
                let high_entity_index = HighEntityIndex(self.high_entities.len());
                self.high_entities.push(high_entity);
                e.insert(high_entity_index);
                high_entity_index
            }
        }
    }

    pub fn move_entity_to_new_chunk(
        &mut self,
        entity_index: StorageEntityIndex,
        old_coordinate: &WorldCoordinate,
    ) {
        let Some(entity) = self.entities.get(entity_index.0) else {
            return;
        };
        let old_chunk_key = old_coordinate.chunk_key();
        let new_chunk_key = entity.coordinate().chunk_key();
        if old_chunk_key == new_chunk_key {
            return;
        }
        if let Some(old_chunk) = self.world.get_chunk_mut(old_chunk_key) {
            old_chunk.remove_entity_index(entity_index);
        }
        let (chunk, _) = self.world.get_or_add_chunk(new_chunk_key);
        chunk.add_entity_index(entity_index);
    }

    #[inline]
    #[must_use]
    pub fn is_player_disabled(&self, entity_index: StorageEntityIndex) -> bool {
        self.player_disabled.contains(&entity_index)
    }

    #[inline]
    pub fn enable_player(&mut self, entity_index: StorageEntityIndex) {
        self.player_disabled.remove(&entity_index);
    }

    #[inline]
    pub fn disable_player(&mut self, entity_index: StorageEntityIndex) {
        self.player_disabled.insert(entity_index);
    }

    #[inline]
    #[must_use]
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    #[inline]
    pub fn set_zoom(&mut self, value: f32) {
        self.zoom = value;
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        chunk_key::ChunkKey,
        entity::{EntityKind, StorageEntity, StorageEntityIndex},
        plugin_game_state::PluginGameState,
        world_coordinate::WorldCoordinate,
    };

    /// Adds a wall as a high entity and returns its entity index.
    fn add_wall(plugin_state: &mut PluginGameState) -> StorageEntityIndex {
        let tile_size = plugin_state.world().tile_size();
        let key = ChunkKey::at_x_y_z(0, 0, 0);
        let coordinate = WorldCoordinate::new(plugin_state.world(), key);
        let wall = StorageEntity::new(EntityKind::Wall, coordinate, tile_size, tile_size);
        let camera = plugin_state.camera_position().clone();
        plugin_state.add_entity_as_high(wall, &camera)
    }

    #[test]
    fn removing_a_high_entity_keeps_the_lookup_in_step() {
        let mut plugin_state = PluginGameState::new();
        let first = add_wall(&mut plugin_state);
        let middle = add_wall(&mut plugin_state);
        let last = add_wall(&mut plugin_state);
        let removed_slot = plugin_state.find_high_entity_index(first).unwrap();

        plugin_state.remove_high_entity(removed_slot);

        // The removed entity is no longer high, so it can be promoted again later.
        assert_eq!(plugin_state.find_high_entity_index(first), None);
        // Every remaining entity's lookup entry leads back to its own high entity, including
        // the one that was moved to fill the gap.
        for entity_index in [middle, last] {
            let high_index = plugin_state.find_high_entity_index(entity_index).unwrap();
            let high_entity = plugin_state.high_entity(high_index).unwrap();
            assert_eq!(high_entity.index(), entity_index);
        }
    }

    #[test]
    fn controller_still_finds_its_player_after_another_entity_is_demoted() {
        let mut plugin_state = PluginGameState::new();
        let wall = add_wall(&mut plugin_state);

        let tile_size = plugin_state.world().tile_size();
        let camera = plugin_state.camera_position().clone();
        let player = StorageEntity::new(EntityKind::Player, camera.clone(), tile_size, tile_size);
        let player_index = plugin_state.add_entity_as_high(player, &camera);
        plugin_state.map_controller_to_player_index(PluginGameState::KEYBOARD_INDEX, player_index);

        // The player is the last high entity, so it gets moved into the wall's slot.
        let wall_slot = plugin_state.find_high_entity_index(wall).unwrap();
        plugin_state.remove_high_entity(wall_slot);

        let player = plugin_state
            .player_by_controller_index(PluginGameState::KEYBOARD_INDEX)
            .unwrap();
        assert_eq!(player.entity().kind(), EntityKind::Player);
    }
}
