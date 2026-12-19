use handmade_hero_interface::{
    units::si::{length::Length, velocity::Velocity},
    vector_2d::Vector2d,
};

use crate::{
    collision_deltas::CollisionDeltas, entity::StorageEntity, high_entity::HighEntity,
    plugin_game_state::PluginGameState,
};
use uom::{
    num_traits::Zero,
    si::{f32::Ratio, length::meter, ratio::ratio},
};

const MAX_SLIDE_ITERATIONS: u8 = 4;

/// How far short of a wall, as a fraction of the movement, the entity stops.
const STOP_SHORT_FRACTION: f32 = 0.001;

/// How far behind a wall's face an entity can start and still be stopped by that wall.
const MAX_PENETRATION_METERS: f32 = 0.001;

#[derive(Debug)]
pub struct CollisionResult {
    new_position: Vector2d<Length>,
    new_velocity: Vector2d<Velocity>,
}

impl CollisionResult {
    #[inline]
    #[must_use]
    pub fn new_position(&self) -> Vector2d<Length> {
        self.new_position
    }

    #[inline]
    #[must_use]
    pub fn new_velocity(&self) -> Vector2d<Velocity> {
        self.new_velocity
    }
}

pub fn collide_and_slide(
    plugin_state: &PluginGameState,
    high_entity: &HighEntity,
    entity: &StorageEntity,
    distance: Vector2d<Length>,
    velocity_delta: Vector2d<Velocity>,
) -> CollisionResult {
    let mut new_position = *high_entity.position();
    let mut remaining_distance = distance;
    let mut new_velocity = entity.velocity() + velocity_delta;
    let collision_deltas = entity.collision().unwrap_or_default();
    let mut collided_with = None;

    for _ in 0..MAX_SLIDE_ITERATIONS {
        let (next_position, wall_normal, next_collided_with) = detect_collision(
            plugin_state,
            entity,
            high_entity,
            new_position,
            remaining_distance,
            collision_deltas,
        );
        let ending = new_position + remaining_distance;
        new_position = next_position;
        new_velocity -= new_velocity.dot(wall_normal) * wall_normal;
        remaining_distance = ending - new_position;
        remaining_distance -= remaining_distance.dot(wall_normal) * wall_normal;
        if collided_with.is_none() && next_collided_with.is_some() {
            collided_with = next_collided_with;
        }
        if ending == new_position {
            break;
        }
    }
    CollisionResult {
        new_position,
        new_velocity,
    }
}

/// Moves an entity `distance` from `start`, stopping just short of the first wall it touches.
fn detect_collision(
    plugin_state: &PluginGameState,
    moving_entity: &StorageEntity,
    moving_high_entity: &HighEntity,
    starting: Vector2d<Length>,
    distance: Vector2d<Length>,
    collision_deltas: CollisionDeltas,
) -> (Vector2d<Length>, Vector2d<Ratio>, Option<usize>) {
    let mut min_percent = 1.0;
    // Stays zero when nothing is hit, which leaves the velocity and remaining distance untouched.
    let mut wall_normal = to_wall_normal(0.0, 0.0);
    let mut collided_with = None;
    for (high_entity_index, high_entity) in plugin_state.high_entities().enumerate() {
        if std::ptr::eq(moving_high_entity, high_entity) {
            // Don't collision detect with yourself!
            continue;
        }
        let Some(entity) = plugin_state.entity(high_entity.index()) else {
            continue;
        };
        // Entities on other floors are not in the way.
        if entity.coordinate().chunk_key().z() != moving_entity.coordinate().chunk_key().z() {
            continue;
        }
        let Some(collision) = entity.collision() else {
            continue;
        };

        // The Minkowski sum: instead of testing the moving entity's rectangle against the
        // obstacle's, grow the obstacle by the moving entity's shape mirrored through its position
        // and test the moving entity's position, a single point, against that. The moving entity's
        // right edge is what reaches the obstacle's left side, so the left side moves out by the
        // right delta, and likewise for the other sides. Each side starts from the obstacle's own
        // delta for that side, so neither box has to be centered on its entity's position.
        let min_x = collision.left - collision_deltas.right;
        let min_y = collision.bottom - collision_deltas.top;
        let min_corner = Vector2d::from_x_y(min_x, min_y);
        let max_x = collision.right - collision_deltas.left;
        let max_y = collision.top - collision_deltas.bottom;
        let max_corner = Vector2d::from_x_y(max_x, max_y);

        let relative = starting - *high_entity.position();

        // The vertical walls are tested along x. The horizontal walls swap the axes so the
        // same test runs along y.
        let flipped_relative = Vector2d::from_x_y(relative.y(), relative.x());
        let flipped_distance = Vector2d::from_x_y(distance.y(), distance.x());
        let x_span = (min_corner.x(), max_corner.x());
        let y_span = (min_corner.y(), max_corner.y());
        // A wall on the minimum side faces the negative direction, and a wall on the maximum
        // side faces the positive direction. A test only passes when its wall is closer than
        // every wall hit so far, so each hit replaces the normal rather than adding to it.
        if let Some(new_min_percent) = test_wall(
            min_corner.x(),
            -1.0,
            y_span,
            relative,
            distance,
            min_percent,
        ) {
            min_percent = new_min_percent;
            wall_normal = to_wall_normal(-1.0, 0.0);
            collided_with = Some(high_entity_index);
        }
        if let Some(new_min_percent) =
            test_wall(max_corner.x(), 1.0, y_span, relative, distance, min_percent)
        {
            min_percent = new_min_percent;
            wall_normal = to_wall_normal(1.0, 0.0);
            collided_with = Some(high_entity_index);
        }
        if let Some(new_min_percent) = test_wall(
            min_corner.y(),
            -1.0,
            x_span,
            flipped_relative,
            flipped_distance,
            min_percent,
        ) {
            min_percent = new_min_percent;
            wall_normal = to_wall_normal(0.0, -1.0);
            collided_with = Some(high_entity_index);
        }
        if let Some(new_min_percent) = test_wall(
            max_corner.y(),
            1.0,
            x_span,
            flipped_relative,
            flipped_distance,
            min_percent,
        ) {
            min_percent = new_min_percent;
            wall_normal = to_wall_normal(0.0, 1.0);
            collided_with = Some(high_entity_index);
        }
    }
    // Stopping exactly on a wall risks floating-point rounding placing the entity inside it on
    // the next move, so stop just short of it. Backing off only here, once the nearest wall is
    // known, keeps the walls compared by where the move actually reaches them.
    let stop_percent = if collided_with.is_some() {
        (min_percent - STOP_SHORT_FRACTION).max(0.0)
    } else {
        min_percent
    };
    let actual_end = starting + distance * stop_percent;
    (actual_end, wall_normal, collided_with)
}

/// Tests whether a move crosses a wall running parallel to the y-axis at `wall_x`, between
/// `min_y` and `max_y`, sooner than `min_percent`. On a hit, returns the fraction of the move
/// at which the wall is reached, which the caller takes as the new `min_percent`. The
/// horizontal walls use the same test with x and y swapped in every argument.
/// A wall only blocks movement heading into the side it faces. `facing` is `-1.0` when that
/// side looks toward negative x and `1.0` when it looks toward positive x. Movement along the
/// wall or away from it is never a hit, so an entity resting on a wall can always back off it.
fn test_wall(
    wall_x: Length,
    facing: f32,
    (min_y, max_y): (Length, Length),
    relative: Vector2d<Length>,
    delta: Vector2d<Length>,
    min_percent: f32,
) -> Option<f32> {
    // How far the move travels toward the wall's face, positive when heading into it.
    let approach = delta.x() * -facing;
    if approach <= Length::zero() {
        return None;
    }
    // How far the entity starts in front of the wall's face, negative when it is behind it.
    let gap = (relative.x() - wall_x) * facing;
    // Rounding can leave an entity a hair behind the face it stopped at. That still counts as
    // touching the wall. Anything deeper started on the far side, and this wall is not what
    // stands in its way.
    if gap < -Length::new::<meter>(MAX_PENETRATION_METERS) {
        return None;
    }
    let percent = (gap / approach).get::<ratio>().max(0.0);
    if percent >= min_percent {
        return None;
    }
    let y = relative.y() + delta.y() * percent;
    if y < min_y || y > max_y {
        return None;
    }
    Some(percent)
}

#[inline]
#[must_use]
fn to_wall_normal(x: f32, y: f32) -> Vector2d<Ratio> {
    let x = Ratio::new::<ratio>(x);
    let y = Ratio::new::<ratio>(y);
    Vector2d::from_x_y(x, y)
}

#[cfg(test)]
mod tests {
    use handmade_hero_interface::{units::si::length::Length, vector_2d::Vector2d};
    use uom::si::length::meter;

    use crate::{
        chunk_generation,
        chunk_key::ChunkKey,
        collision_deltas::CollisionDeltas,
        collision_detection::{MAX_PENETRATION_METERS, collide_and_slide},
        entity::{EntityKind, StorageEntity, StorageEntityIndex},
        plugin_game_state::PluginGameState,
    };

    const PLAYER_TOP_METERS: f32 = 0.1;
    const PLAYER_HALF_WIDTH_METERS: f32 = 0.5;

    fn meters(x: f32, y: f32) -> Vector2d<Length> {
        let x = Length::new::<meter>(x);
        let y = Length::new::<meter>(y);
        Vector2d::from_x_y(x, y)
    }

    /// Builds the room the camera starts in and puts a player in it, `offset` from the
    /// camera. Returns the player's entity index.
    fn add_player_to_room(
        plugin_state: &mut PluginGameState,
        offset: Vector2d<Length>,
    ) -> StorageEntityIndex {
        let key = ChunkKey::at_x_y_z(0, 0, 0);
        plugin_state.world_mut().get_or_add_chunk(key);
        chunk_generation::initialize_chunk(plugin_state, key);
        let center = plugin_state.camera_position().clone();
        let tile_size = plugin_state.world().tile_size();
        let max_width = tile_size * f32::from(plugin_state.world().columns());
        let max_height = tile_size * f32::from(plugin_state.world().rows());
        plugin_state.make_high_entities(&center, key, max_width, max_height);
        add_player(plugin_state, offset)
    }

    /// Puts a player `offset` from the camera. Returns the player's entity index.
    fn add_player(
        plugin_state: &mut PluginGameState,
        offset: Vector2d<Length>,
    ) -> StorageEntityIndex {
        let tile_size = plugin_state.world().tile_size();
        let camera = plugin_state.camera_position().clone();
        let coordinate = camera.shifted(offset);
        let mut player = StorageEntity::new(EntityKind::Player, coordinate, tile_size, tile_size);
        let collision_deltas = CollisionDeltas {
            top: Length::new::<meter>(PLAYER_TOP_METERS),
            bottom: Length::new::<meter>(0.0),
            left: Length::new::<meter>(-PLAYER_HALF_WIDTH_METERS),
            right: Length::new::<meter>(PLAYER_HALF_WIDTH_METERS),
        };
        player.set_collision(collision_deltas);
        plugin_state.add_entity_as_high(player, &camera)
    }

    /// Puts two players in an otherwise empty world, `first` and `second` from the camera,
    /// and moves the first one by `distance`. The first one is on the camera's floor and the
    /// second is `second_floor` floors above it. Returns where the first one ends up.
    fn move_player_past_another(
        first: Vector2d<Length>,
        second: Vector2d<Length>,
        second_floor: i16,
        distance: Vector2d<Length>,
    ) -> Vector2d<Length> {
        let mut plugin_state = PluginGameState::new();
        let tile_size = plugin_state.world().tile_size();
        let camera = plugin_state.camera_position().clone();
        let mut entity_indexes = Vec::new();
        for (offset, floor) in [(first, 0), (second, second_floor)] {
            let coordinate = camera.shifted(offset).elevated(floor);
            let mut player =
                StorageEntity::new(EntityKind::Player, coordinate, tile_size, tile_size);
            let collision_deltas = CollisionDeltas {
                top: Length::new::<meter>(PLAYER_TOP_METERS),
                bottom: Length::new::<meter>(0.0),
                left: Length::new::<meter>(-PLAYER_HALF_WIDTH_METERS),
                right: Length::new::<meter>(PLAYER_HALF_WIDTH_METERS),
            };
            player.set_collision(collision_deltas);
            entity_indexes.push(plugin_state.add_entity_as_high(player, &camera));
        }
        let entity_index = entity_indexes[0];
        let high_index = plugin_state.find_high_entity_index(entity_index).unwrap();
        let high_entity = plugin_state.high_entity(high_index).unwrap();
        let entity = plugin_state.entity(entity_index).unwrap();
        let result = collide_and_slide(
            &plugin_state,
            high_entity,
            entity,
            distance,
            Vector2d::default(),
        );
        result.new_position()
    }

    // A player's collision box sits on its position and reaches up from there, so it is not
    // centered on the position. These two tests approach such a box from either side.

    #[test]
    fn player_moving_up_stops_when_its_top_reaches_the_other_players_bottom() {
        let new_position =
            move_player_past_another(meters(0.0, 0.75), meters(0.0, 1.0), 0, meters(0.0, 0.25));

        let limit = Length::new::<meter>(1.0 - PLAYER_TOP_METERS);
        let tolerance = Length::new::<meter>(MAX_PENETRATION_METERS);
        assert!(new_position.y() <= limit + tolerance);
        assert!(new_position.y() >= limit - tolerance);
    }

    #[test]
    fn player_moving_down_stops_when_its_bottom_reaches_the_other_players_top() {
        let new_position =
            move_player_past_another(meters(0.0, 0.25), meters(0.0, 0.0), 0, meters(0.0, -0.25));

        let limit = Length::new::<meter>(PLAYER_TOP_METERS);
        let tolerance = Length::new::<meter>(MAX_PENETRATION_METERS);
        assert!(new_position.y() <= limit + tolerance);
        assert!(new_position.y() >= limit - tolerance);
    }

    /// How far above the camera the player's position can get before the top of its collision
    /// box reaches the bottom face of the room's top wall.
    fn top_wall_limit(plugin_state: &PluginGameState) -> Length {
        let world = plugin_state.world();
        let tile_size = world.tile_size();
        let rows_above_center = f32::from(world.rows() / 2);
        let half_tile_size = tile_size / 2.0;
        let player_top = Length::new::<meter>(PLAYER_TOP_METERS);
        rows_above_center * tile_size - half_tile_size - player_top
    }

    #[test]
    fn diagonal_move_toward_the_camera_stops_at_the_wall() {
        // Up and to the right of the camera, just under the top wall and well clear of where a
        // door could be. Moving up and to the left heads into the wall while getting closer to
        // the camera.
        let mut plugin_state = PluginGameState::new();
        let limit = top_wall_limit(&plugin_state);
        let start_y = limit.get::<meter>() - 0.05;
        let entity_index = add_player_to_room(&mut plugin_state, meters(5.6, start_y));
        let high_index = plugin_state.find_high_entity_index(entity_index).unwrap();
        let high_entity = plugin_state.high_entity(high_index).unwrap();
        let entity = plugin_state.entity(entity_index).unwrap();

        let result = collide_and_slide(
            &plugin_state,
            high_entity,
            entity,
            meters(-0.1, 0.1),
            Vector2d::default(),
        );

        let tolerance = Length::new::<meter>(MAX_PENETRATION_METERS);
        assert!(result.new_position().y() <= limit + tolerance);
        // The leftward part of the move is not blocked, so the player slides along the wall.
        assert!(result.new_position().x() < Length::new::<meter>(5.6));
    }

    /// How far right of the camera the room the camera is in ends and the next one begins.
    fn right_room_edge() -> Length {
        let plugin_state = PluginGameState::new();
        let world = plugin_state.world();
        f32::from(world.columns()) / 2.0 * world.tile_size()
    }

    #[test]
    fn player_is_stopped_by_a_player_in_the_neighboring_room() {
        // The players stand on either side of the line between two rooms.
        let edge = right_room_edge().get::<meter>();
        let first = meters(edge - 0.4, 0.0);
        let second = meters(edge + 1.0, 0.0);

        let new_position = move_player_past_another(first, second, 0, meters(0.75, 0.0));

        let limit = second.x() - Length::new::<meter>(2.0 * PLAYER_HALF_WIDTH_METERS);
        let tolerance = Length::new::<meter>(MAX_PENETRATION_METERS);
        assert!(new_position.x() <= limit + tolerance);
    }

    #[test]
    fn player_is_not_stopped_by_a_player_on_another_floor() {
        let first = meters(0.0, 0.0);
        let second = meters(1.0, 0.0);
        let distance = meters(0.75, 0.0);

        let new_position = move_player_past_another(first, second, 1, distance);

        assert_eq!(new_position, first + distance);
    }

    /// Adds a wall the size of a tile, centered `offset` from the camera.
    fn add_wall(plugin_state: &mut PluginGameState, offset: Vector2d<Length>) {
        let tile_size = plugin_state.world().tile_size();
        let half_tile_size = tile_size / 2.0;
        let camera = plugin_state.camera_position().clone();
        let coordinate = camera.shifted(offset);
        let mut wall = StorageEntity::new(EntityKind::Wall, coordinate, tile_size, tile_size);
        let collision_deltas = CollisionDeltas {
            top: half_tile_size,
            bottom: -half_tile_size,
            left: -half_tile_size,
            right: half_tile_size,
        };
        wall.set_collision(collision_deltas);
        plugin_state.add_entity_as_high(wall, &camera);
    }

    #[test]
    fn sliding_under_a_row_of_walls_is_not_stopped_by_the_seam_between_them() {
        // Two walls sit side by side above the player. Moving up and to the right, the player
        // reaches the underside of the left wall a hair before it reaches the line where the
        // two walls meet. The right wall's side is buried against the left wall, so only the
        // underside is really in the way, and the player keeps sliding to the right.
        let mut plugin_state = PluginGameState::new();
        let tile_size = plugin_state.world().tile_size().get::<meter>();
        let half_tile_size = tile_size / 2.0;
        let wall_y = 2.0;
        // The right wall is added first so its buried side is tested before the underside.
        add_wall(&mut plugin_state, meters(tile_size, wall_y));
        add_wall(&mut plugin_state, meters(0.0, wall_y));

        let step = 0.2;
        let underside = wall_y - half_tile_size - PLAYER_TOP_METERS;
        let seam = half_tile_size - PLAYER_HALF_WIDTH_METERS;
        // Half the move reaches the underside. The seam is 0.05% of the move further on.
        let start = meters(seam - step * 0.5005, underside - step * 0.5);
        let entity_index = add_player(&mut plugin_state, start);
        let high_index = plugin_state.find_high_entity_index(entity_index).unwrap();
        let high_entity = plugin_state.high_entity(high_index).unwrap();
        let entity = plugin_state.entity(entity_index).unwrap();

        let result = collide_and_slide(
            &plugin_state,
            high_entity,
            entity,
            meters(step, step),
            Vector2d::default(),
        );

        let tolerance = Length::new::<meter>(MAX_PENETRATION_METERS);
        assert!(result.new_position().y() <= Length::new::<meter>(underside) + tolerance);
        // Well past the seam, most of the way to where the move would end without the walls.
        assert!(result.new_position().x() > Length::new::<meter>(seam + step * 0.25));
    }
}
