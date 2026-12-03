use rand::prelude::*;

use crate::{
    chunk_key::ChunkKey,
    collision_deltas::CollisionDeltas,
    entity::{Entity, EntityKind},
    plugin_game_state::PluginGameState,
    world_coordinate::WorldCoordinate,
};

// For now, assume stairs are always on the same tile
const STAIRS_X: i16 = 3;
const STAIRS_Y: i16 = 3;

const TOP_INDEX: usize = 0;
const BOTTOM_INDEX: usize = 1;
const LEFT_INDEX: usize = 2;
const RIGHT_INDEX: usize = 3;

pub fn initialize_chunk(plugin_state: &mut PluginGameState, key: ChunkKey) {
    let mut generator = rand::rng();

    let has_stairs = is_neighbor_stairs(plugin_state, key, || generator.random());
    if has_stairs {
        add_entity(plugin_state, key, STAIRS_X, STAIRS_Y, EntityKind::Stairs);
    }

    let doors = pick_doors(plugin_state, key, &mut generator);

    build_chunk(plugin_state, key, doors);
}

fn build_chunk(plugin_state: &mut PluginGameState, key: ChunkKey, doors: [bool; 4]) {
    let world = plugin_state.world();
    if world.get_chunk(key).is_none() {
        return;
    }
    let rows = i16::from(world.rows());
    let columns = i16::from(world.columns());
    debug_assert!(rows > 0 && rows % 2 == 1);
    debug_assert!(columns > 0 && columns % 2 == 1);

    let [top_door, bottom_door, left_door, right_door] = doors;

    // Top and bottom
    let top = rows - 1;
    let bottom = 0;
    let middle_column = columns / 2;
    let middle_columns = (middle_column - 1)..=(middle_column + 1);
    for column in 0..columns {
        if !middle_columns.contains(&column) || !top_door {
            add_entity(plugin_state, key, column, top, EntityKind::Wall);
        }
        if !middle_columns.contains(&column) || !bottom_door {
            add_entity(plugin_state, key, column, bottom, EntityKind::Wall);
        }
    }

    // Left and right
    let left = 0;
    let right = columns - 1;
    let middle_row = rows / 2;
    let middle_rows = (middle_row - 1)..=(middle_row + 1);
    for row in 1..top {
        if !middle_rows.contains(&row) || !left_door {
            add_entity(plugin_state, key, left, row, EntityKind::Wall);
        }
        if !middle_rows.contains(&row) || !right_door {
            add_entity(plugin_state, key, right, row, EntityKind::Wall);
        }
    }

    if let Some(chunk) = plugin_state.world_mut().get_chunk_mut(key) {
        chunk.set_initialized();
    }
}

fn pick_doors(
    plugin_state: &PluginGameState,
    key: ChunkKey,
    generator: &mut ThreadRng,
) -> [bool; 4] {
    const WALL_CHANCE: [f64; 4] = [0.5, 0.35, 0.2, 0.0];
    let mut indexes = [0, 1, 2, 3];
    indexes.shuffle(generator);
    let mut doors = [true; 4];
    let mut wall_count = 0;
    for index in indexes {
        let pick = || generator.random_bool(WALL_CHANCE[wall_count]);
        let is_wall = match index {
            TOP_INDEX => top_wall(plugin_state, key, pick),
            BOTTOM_INDEX => bottom_wall(plugin_state, key, pick),
            LEFT_INDEX => left_wall(plugin_state, key, pick),
            RIGHT_INDEX => right_wall(plugin_state, key, pick),
            _ => unreachable!(),
        };
        if is_wall {
            wall_count += 1;
            doors[index] = false;
        }
    }
    doors
}

fn is_neighbor_stairs(
    plugin_state: &mut PluginGameState,
    key: ChunkKey,
    generator: impl FnOnce() -> bool,
) -> bool {
    let z_delta = find_delta_z(key.z());
    let neighbor_chunk_key = key.shifted(0, 0, z_delta);
    let neighbor_coordinate = WorldCoordinate::new(plugin_state.world(), neighbor_chunk_key);
    let neighbor_coordinate = neighbor_coordinate.shifted_tiles(STAIRS_X, STAIRS_Y);
    mirror_neighbor_entity_type_or(
        plugin_state,
        &neighbor_coordinate,
        EntityKind::Stairs,
        generator,
    )
}

pub fn find_delta_z(current: i16) -> i16 {
    // For now, we will only support two floors. If we're on the top floor, we see if
    // the bottom floor already has stairs and mirror that. Reversed for the bottom floor.
    // If this chunk is generated first, we randomly decide if there are stairs or not.
    if current == 0 {
        1
    } else if current == 1 {
        -1
    } else {
        unreachable!("There should only ever be two floors");
    }
}

fn top_wall(
    plugin_state: &PluginGameState,
    key: ChunkKey,
    generator: impl FnOnce() -> bool,
) -> bool {
    let world = plugin_state.world();
    let coordinate = WorldCoordinate::new(world, key);
    let top = i16::from(world.rows() - 1);
    let middle_column = i16::from(world.columns() / 2);
    let coordinate = coordinate.shifted_tiles(middle_column, top);
    let neighbor_coordinate = coordinate.shifted_tiles(0, 1);
    mirror_neighbor_entity_type_or(
        plugin_state,
        &neighbor_coordinate,
        EntityKind::Wall,
        generator,
    )
}

fn bottom_wall(
    plugin_state: &PluginGameState,
    key: ChunkKey,
    generator: impl FnOnce() -> bool,
) -> bool {
    let world = plugin_state.world();
    let coordinate = WorldCoordinate::new(world, key);
    let bottom = 0;
    let middle_column = i16::from(world.columns()) / 2;
    let coordinate = coordinate.shifted_tiles(middle_column, bottom);
    let neighbor_coordinate = coordinate.shifted_tiles(0, -1);
    mirror_neighbor_entity_type_or(
        plugin_state,
        &neighbor_coordinate,
        EntityKind::Wall,
        generator,
    )
}

fn left_wall(
    plugin_state: &PluginGameState,
    key: ChunkKey,
    generator: impl FnOnce() -> bool,
) -> bool {
    let world = plugin_state.world();
    let coordinate = WorldCoordinate::new(world, key);
    let left = 0;
    let middle_row = i16::from(world.rows() / 2);
    let coordinate = coordinate.shifted_tiles(left, middle_row);
    let neighbor_coordinate = coordinate.shifted_tiles(-1, 0);
    mirror_neighbor_entity_type_or(
        plugin_state,
        &neighbor_coordinate,
        EntityKind::Wall,
        generator,
    )
}

fn right_wall(
    plugin_state: &PluginGameState,
    key: ChunkKey,
    generator: impl FnOnce() -> bool,
) -> bool {
    let world = plugin_state.world();
    let coordinate = WorldCoordinate::new(world, key);
    let right = i16::from(world.columns() - 1);
    let middle_row = i16::from(world.rows() / 2);
    let coordinate = coordinate.shifted_tiles(right, middle_row);
    let neighbor_coordinate = coordinate.shifted_tiles(1, 0);
    mirror_neighbor_entity_type_or(
        plugin_state,
        &neighbor_coordinate,
        EntityKind::Wall,
        generator,
    )
}

fn mirror_neighbor_entity_type_or(
    plugin_state: &PluginGameState,
    neighbor_coordinate: &WorldCoordinate,
    kind: EntityKind,
    generator: impl FnOnce() -> bool,
) -> bool {
    if plugin_state
        .world()
        .get_chunk(neighbor_coordinate.chunk_key())
        .is_none()
    {
        // The neighbor chunk hasn't been generated yet.
        // We control whether there's an entity or not.
        return generator();
    }
    // The neighbor may be far enough from the camera that its entities are no longer high,
    // so this searches every entity. An entity's coordinate says where it is either way.
    plugin_state
        .entities()
        .filter(|e| e.kind() == kind)
        .any(|e| e.coordinate().is_same_tile(neighbor_coordinate))
}

#[must_use]
pub fn is_entity_kind(
    plugin_state: &PluginGameState,
    coordinate: &WorldCoordinate,
    kind: EntityKind,
) -> bool {
    let Some(chunk) = plugin_state.world().get_chunk(coordinate.chunk_key()) else {
        return false;
    };
    chunk
        .entity_indexes()
        .filter_map(|index| plugin_state.entity(index))
        .filter(|e| e.kind() == kind)
        .any(|e| e.coordinate().is_same_tile(coordinate))
}

fn add_entity(
    plugin_state: &mut PluginGameState,
    key: ChunkKey,
    tile_x: i16,
    tile_y: i16,
    kind: EntityKind,
) {
    let tile_size = plugin_state.world().tile_size();
    let coordinate = WorldCoordinate::new(plugin_state.world(), key);
    let coordinate = coordinate.shifted_tiles(tile_x, tile_y);
    let entity = Entity::new(kind, coordinate, tile_size, tile_size);
    let center = plugin_state.camera_position().clone();
    let entity_index = if key.z() == center.chunk_key().z() {
        plugin_state.add_entity_as_high(entity, &center)
    } else {
        plugin_state.add_entity(entity)
    };
    let collides = kind.collides();
    if collides && let Some(entity) = plugin_state.entity_mut(entity_index) {
        let half_tile_size = tile_size / 2.0;
        let deltas = CollisionDeltas {
            top: half_tile_size,
            right: half_tile_size,
            bottom: -half_tile_size,
            left: -half_tile_size,
        };
        entity.set_collision(deltas);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        chunk_generation::{bottom_wall, build_chunk, left_wall, right_wall, top_wall},
        chunk_key::ChunkKey,
        high_entity::HighEntityIndex,
        plugin_game_state::PluginGameState,
        world_coordinate::WorldCoordinate,
    };

    #[test]
    fn shares_door_with_left_neighbor() {
        let mut plugin_state = PluginGameState::new();
        let neighbor_chunk_key = ChunkKey::at_x_y_z(-1, 0, 0);
        let (_, neighbor_new) = plugin_state
            .world_mut()
            .get_or_add_chunk(neighbor_chunk_key);
        assert!(neighbor_new);

        let chunk_key = ChunkKey::at_x_y_z(0, 0, 0);
        let (_, center_new) = plugin_state.world_mut().get_or_add_chunk(chunk_key);
        assert!(center_new);

        *plugin_state.camera_position_mut() =
            WorldCoordinate::new(plugin_state.world(), chunk_key).centered();

        build_chunk(
            &mut plugin_state,
            neighbor_chunk_key,
            [false, false, false, true], // Right
        );

        let is_wall = left_wall(&plugin_state, chunk_key, || true);
        // Since our neighbor had a door, we should have a door.
        assert!(!is_wall);
    }

    #[test]
    fn shares_door_with_right_neighbor() {
        let mut plugin_state = PluginGameState::new();
        let neighbor_chunk_key = ChunkKey::at_x_y_z(1, 0, 0);
        let (_, neighbor_new) = plugin_state
            .world_mut()
            .get_or_add_chunk(neighbor_chunk_key);
        assert!(neighbor_new);

        let chunk_key = ChunkKey::at_x_y_z(0, 0, 0);
        let (_, center_new) = plugin_state.world_mut().get_or_add_chunk(chunk_key);
        assert!(center_new);

        *plugin_state.camera_position_mut() =
            WorldCoordinate::new(plugin_state.world(), chunk_key).centered();

        build_chunk(
            &mut plugin_state,
            neighbor_chunk_key,
            [false, false, true, false], // Left
        );

        let is_wall = right_wall(&plugin_state, chunk_key, || true);
        // Since our neighbor had a door, we should have a door.
        assert!(!is_wall);
    }

    #[test]
    fn shares_door_with_top_neighbor() {
        let mut plugin_state = PluginGameState::new();
        let neighbor_chunk_key = ChunkKey::at_x_y_z(0, 1, 0);
        let (_, neighbor_new) = plugin_state
            .world_mut()
            .get_or_add_chunk(neighbor_chunk_key);
        assert!(neighbor_new);

        let chunk_key = ChunkKey::at_x_y_z(0, 0, 0);
        let (_, center_new) = plugin_state.world_mut().get_or_add_chunk(chunk_key);
        assert!(center_new);

        *plugin_state.camera_position_mut() =
            WorldCoordinate::new(plugin_state.world(), chunk_key).centered();

        build_chunk(
            &mut plugin_state,
            neighbor_chunk_key,
            [false, true, false, false], // Bottom
        );

        let is_wall = top_wall(&plugin_state, chunk_key, || true);
        // Since our neighbor had a door, we should have a door.
        assert!(!is_wall);
    }

    #[test]
    fn shares_door_with_bottom_neighbor() {
        let mut plugin_state = PluginGameState::new();
        let neighbor_chunk_key = ChunkKey::at_x_y_z(0, -1, 0);
        let (_, neighbor_new) = plugin_state
            .world_mut()
            .get_or_add_chunk(neighbor_chunk_key);
        assert!(neighbor_new);

        let chunk_key = ChunkKey::at_x_y_z(0, 0, 0);
        let (_, center_new) = plugin_state.world_mut().get_or_add_chunk(chunk_key);
        assert!(center_new);

        *plugin_state.camera_position_mut() =
            WorldCoordinate::new(plugin_state.world(), chunk_key).centered();

        build_chunk(
            &mut plugin_state,
            neighbor_chunk_key,
            [true, false, false, false], // Top
        );

        let is_wall = bottom_wall(&plugin_state, chunk_key, || true);
        // Since our neighbor had a door, we should have a door.
        assert!(!is_wall);
    }

    #[test]
    fn shares_wall_with_neighbor_that_is_no_longer_high() {
        let mut plugin_state = PluginGameState::new();
        let neighbor_chunk_key = ChunkKey::at_x_y_z(-1, 0, 0);
        let (_, neighbor_new) = plugin_state
            .world_mut()
            .get_or_add_chunk(neighbor_chunk_key);
        assert!(neighbor_new);

        let chunk_key = ChunkKey::at_x_y_z(0, 0, 0);
        let (_, center_new) = plugin_state.world_mut().get_or_add_chunk(chunk_key);
        assert!(center_new);

        build_chunk(
            &mut plugin_state,
            neighbor_chunk_key,
            [false, false, false, false], // No doors
        );

        // The camera wandered off far enough that none of the neighbor's entities are high.
        while plugin_state.high_entity_count() > 0 {
            plugin_state.remove_high_entity(HighEntityIndex(0));
        }

        let is_wall = left_wall(&plugin_state, chunk_key, || false);
        // Since our neighbor had a wall, we should have a wall.
        assert!(is_wall);
    }
}
