use std::collections::HashSet;

use crate::chunk_key::ChunkKey;
use crate::entity::{StorageEntity, StorageEntityIndex};
use crate::plugin_audio_state::PluginAudioState;
use crate::world::World;
use crate::world_coordinate::WorldCoordinate;
use handmade_hero_interface::units::si::length::Length;
use serde::{Deserialize, Serialize};
use uom::si::length::meter;

#[derive(Debug, Serialize, Deserialize)]
pub struct PluginGameState {
    entities: Vec<StorageEntity>,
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
    pub fn camera_position(&self) -> &WorldCoordinate {
        &self.camera_position
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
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

    pub fn add_entity(&mut self, entity: StorageEntity) -> StorageEntityIndex {
        let index = StorageEntityIndex(self.entities.len());
        let chunk_key = entity.coordinate().chunk_key();
        self.entities.push(entity);
        let (chunk, _) = self.world.get_or_add_chunk(chunk_key);
        chunk.add_entity_index(index);
        index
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
