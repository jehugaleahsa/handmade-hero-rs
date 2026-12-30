use std::{
    alloc::{Allocator, Global},
    collections::HashMap,
};

use handmade_hero_interface::{
    rectangle::Rectangle, units::si::length::Length, vector_2d::Vector2d,
};

use crate::{
    chunk::Chunk,
    chunk_key::ChunkKey,
    entity::{SimulationEntity, StorageEntityIndex},
    plugin_game_state::PluginGameState,
    world::World,
    world_coordinate::WorldCoordinate,
};

#[derive(Debug)]
pub struct SimulationRegion<A: Allocator = Global> {
    center: WorldCoordinate,
    entities: Vec<SimulationEntity, A>,
    entity_lookup: HashMap<StorageEntityIndex, usize>,
}

impl<A: Allocator> SimulationRegion<A> {
    pub fn build(
        allocator: A,
        plugin_game_state: &PluginGameState,
        center: &WorldCoordinate,
    ) -> Self {
        let world = plugin_game_state.world();
        let curtain = Self::calculate_curtain(world);
        let max_width = curtain.width() / 2.0;
        let max_height = curtain.height() / 2.0;
        let min_chunk = center.shifted(Vector2d::from(curtain.bottom_left()));
        let max_chunk = center.shifted(Vector2d::from(curtain.top_right()));
        let min_chunk_key = min_chunk.chunk_key();
        let max_chunk_key = max_chunk.chunk_key();
        let chunk_z = center.chunk_key().z();

        let mut entities = Vec::new_in(allocator);
        let mut entity_lookup = HashMap::new(); // TODO: Allocator!
        for chunk_y in min_chunk_key.y()..=max_chunk_key.y() {
            for chunk_x in min_chunk_key.x()..=max_chunk_key.x() {
                let chunk_key = ChunkKey::at_x_y_z(chunk_x, chunk_y, chunk_z);
                let Some(chunk) = world.get_chunk(chunk_key) else {
                    continue;
                };
                Self::add_chunk_entities(
                    plugin_game_state,
                    chunk,
                    center,
                    max_width,
                    max_height,
                    &mut entities,
                    &mut entity_lookup,
                );
            }
        }

        Self {
            center: center.clone(),
            entities,
            entity_lookup,
        }
    }

    #[inline]
    #[must_use]
    pub fn center(&self) -> &WorldCoordinate {
        &self.center
    }

    fn calculate_curtain(world: &World) -> Rectangle<Length> {
        let tile_size = world.tile_size();
        let max_height = tile_size * f32::from(world.rows()) * 1.5;
        let max_width = tile_size * f32::from(world.columns()) * 1.5;
        Rectangle::new(-max_height, -max_width, max_height * 2.0, max_width * 2.0)
    }

    fn add_chunk_entities(
        plugin_game_state: &PluginGameState,
        chunk: &Chunk,
        center: &WorldCoordinate,
        max_width: Length,
        max_height: Length,
        entities: &mut Vec<SimulationEntity, A>,
        entity_lookup: &mut HashMap<StorageEntityIndex, usize>,
    ) {
        for entity_index in chunk.entity_indexes() {
            let Some(entity) = plugin_game_state.entity(entity_index) else {
                continue;
            };
            let distance = center.distance_to(entity.coordinate());
            if distance.x().abs() > max_width || distance.y().abs() > max_height {
                continue;
            }
            let simulation_entity = SimulationEntity::from_storage(entity_index, entity, distance);
            let simulation_index = entities.len();
            entities.push(simulation_entity);
            entity_lookup.insert(entity_index, simulation_index);
        }
    }

    #[inline]
    #[must_use]
    pub fn entity(&self, index: StorageEntityIndex) -> Option<&SimulationEntity> {
        self.entity_lookup
            .get(&index)
            .and_then(|ix| self.entities.get(*ix))
    }

    #[inline]
    #[must_use]
    pub fn entity_mut(&mut self, index: StorageEntityIndex) -> Option<&mut SimulationEntity> {
        self.entity_lookup
            .get(&index)
            .and_then(|ix| self.entities.get_mut(*ix))
    }

    #[inline]
    pub fn entities(&self) -> impl Iterator<Item = &SimulationEntity> {
        self.entities.iter()
    }

    pub fn end(self, plugin_game_state: &mut PluginGameState) {
        for simulation_entity in self.entities {
            let entity_index = simulation_entity.storage_index();
            let Some(entity) = plugin_game_state.entity_mut(entity_index) else {
                continue;
            };
            let old_coordinate = entity.coordinate().clone();
            let new_coordinate = self.center.shifted(simulation_entity.position());
            let new_coordinate = new_coordinate.elevated(simulation_entity.delta_z());
            *entity.coordinate_mut() = new_coordinate;
            entity.update_attributes(simulation_entity.attributes());
            plugin_game_state.move_entity_to_new_chunk(entity_index, &old_coordinate);
        }
    }
}
