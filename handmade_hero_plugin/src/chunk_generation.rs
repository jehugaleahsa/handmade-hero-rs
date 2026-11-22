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

pub fn initialize_chunk(plugin_state: &mut PluginGameState, key: ChunkKey) {
    let chunk = plugin_state.world().get_chunk(key).unwrap();
    let rows = i16::from(chunk.rows());
    let columns = i16::from(chunk.columns());
    debug_assert!(rows > 2);
    debug_assert!(columns > 2);

    let mut generator = rand::rng();

    let has_stairs = is_neighbor_stairs(plugin_state, key, || generator.random());
    if has_stairs && let Some(_) = plugin_state.world().get_chunk(key) {
        add_entity(plugin_state, key, STAIRS_X, STAIRS_Y, EntityKind::Stairs);
    }

    let [top_door, bottom_door, left_door, right_door] =
        pick_doors(plugin_state, key, &mut generator);

    // Top and bottom
    let top = 0;
    let bottom = rows - 1;
    let middle_column = columns / 2;
    for column in 0..columns {
        if let Some(_) = plugin_state.world().get_chunk(key)
            && !(middle_column == column && top_door)
        {
            add_entity(plugin_state, key, column, top, EntityKind::Wall);
        }
        if let Some(_) = plugin_state.world().get_chunk(key)
            && !(middle_column == column && bottom_door)
        {
            add_entity(plugin_state, key, column, bottom, EntityKind::Wall);
        }
    }

    // Left and right
    let left = 0;
    let right = columns - 1;
    let middle_row = rows / 2;
    for row in 1..bottom {
        if let Some(_) = plugin_state.world().get_chunk(key)
            && !(middle_row == row && left_door)
        {
            add_entity(plugin_state, key, left, row, EntityKind::Wall);
        }
        if let Some(_) = plugin_state.world().get_chunk(key)
            && !(middle_row == row && right_door)
        {
            add_entity(plugin_state, key, right, row, EntityKind::Wall);
        }
    }
}

fn pick_doors(
    plugin_state: &PluginGameState,
    key: ChunkKey,
    generator: &mut ThreadRng,
) -> [bool; 4] {
    const TOP_INDEX: usize = 0;
    const BOTTOM_INDEX: usize = 1;
    const LEFT_INDEX: usize = 2;
    const RIGHT_INDEX: usize = 3;
    const WALL_CHANCE: [f64; 4] = [0.5, 0.35, 0.2, 0.0];
    let mut indexes = [0, 1, 2, 3];
    indexes.shuffle(generator);
    let mut doors = [false; 4];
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
        } else {
            doors[index] = true;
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
    let neighbor_coordinate = neighbor_coordinate.shifted_tiles(STAIRS_X, STAIRS_X);
    is_neighbor_entity_type(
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
    let bottom = i16::from(world.rows() - 1);
    let middle_column = i16::from(world.columns() / 2);
    let neighbor_key = key.shifted(0, -1, 0);
    let neighbor_coordinate = WorldCoordinate::new(world, neighbor_key);
    let neighbor_coordinate = neighbor_coordinate.shifted_tiles(middle_column, bottom);
    is_neighbor_entity_type(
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
    let top = 0;
    let middle_column = i16::from(world.columns()) / 2;
    let neighbor_key = key.shifted(0, 1, 0);
    let neighbor_coordinate = WorldCoordinate::new(world, neighbor_key);
    let neighbor_coordinate = neighbor_coordinate.shifted_tiles(middle_column, top);
    is_neighbor_entity_type(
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
    let right = i16::from(world.columns() - 1);
    let middle_row = i16::from(world.rows() / 2);
    let neighbor_key = key.shifted(-1, 0, 0);
    let neighbor_coordinate = WorldCoordinate::new(world, neighbor_key);
    let neighbor_coordinate = neighbor_coordinate.shifted_tiles(right, middle_row);
    is_neighbor_entity_type(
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
    let left = 0;
    let middle_row = i16::from(world.rows() / 2);
    let neighbor_key = key.shifted(1, 0, 0);
    let neighbor_coordinate = WorldCoordinate::new(world, neighbor_key);
    let neighbor_coordinate = neighbor_coordinate.shifted_tiles(left, middle_row);
    is_neighbor_entity_type(
        plugin_state,
        &neighbor_coordinate,
        EntityKind::Wall,
        generator,
    )
}

fn is_neighbor_entity_type(
    plugin_state: &PluginGameState,
    neighbor_coordinate: &WorldCoordinate,
    kind: EntityKind,
    generator: impl FnOnce() -> bool,
) -> bool {
    let is_neighbor_stairs = plugin_state
        .high_entities()
        .filter_map(|e| plugin_state.entity(e.index()))
        .filter(|e| e.kind() == kind)
        .any(|e| e.coordinate().is_same_tile(neighbor_coordinate));
    is_neighbor_stairs || generator()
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
    let high_index = plugin_state.add_entity_as_high(entity, &center, tile_size);
    if let Some(high_entity) = plugin_state.high_entity(high_index)
        && let Some(entity) = plugin_state.entity_mut(high_entity.index())
    {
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
