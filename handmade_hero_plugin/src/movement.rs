use handmade_hero_interface::{
    controller_state::ControllerState,
    units::si::{acceleration::Acceleration, length::Length, time::Time, velocity::Velocity},
    vector_2d::Vector2d,
};
use uom::si::{acceleration::meter_per_second_squared, time::second};

use crate::{entity::StorageEntity, high_entity::HighEntity, plugin_game_state::PluginGameState};

pub fn calculate_throttle(controller: &ControllerState) -> (Vector2d<f32>, bool) {
    let mut throttle = calculate_input_deltas(controller);
    let provided = throttle != Vector2d::default();
    let throttle_squared = throttle.length_squared();
    if throttle_squared > 1.0 {
        throttle /= throttle_squared.sqrt();
    }
    (throttle, provided)
}

fn calculate_input_deltas(controller: &ControllerState) -> Vector2d<f32> {
    let delta_x = calculate_controller_delta_x(controller);
    let delta_y = calculate_controller_delta_y(controller);
    Vector2d::from_x_y(delta_x, delta_y)
}

#[inline]
#[must_use]
fn calculate_controller_delta_x(controller: &ControllerState) -> f32 {
    if controller.left().ended_down() {
        -1.0
    } else if controller.right().ended_down() {
        1.0
    } else {
        controller.left_joystick().x_ratio()
    }
}

#[inline]
#[must_use]
fn calculate_controller_delta_y(controller: &ControllerState) -> f32 {
    if controller.up().ended_down() {
        1.0
    } else if controller.down().ended_down() {
        -1.0
    } else {
        controller.left_joystick().y_ratio()
    }
}

pub fn find_entity_motion(
    plugin_state: &PluginGameState,
    throttle: Vector2d<f32>,
    elapsed: Time,
    entity: &StorageEntity,
    high_entity: &HighEntity,
) -> (Vector2d<Length>, Vector2d<Velocity>) {
    let (position_delta, velocity_delta) = calculate_deltas(entity, throttle, elapsed);

    let collision_result = crate::collision_detection::collide_and_slide(
        plugin_state,
        high_entity,
        entity,
        position_delta,
        velocity_delta,
    );
    let new_position = collision_result.new_position();

    let new_velocity = collision_result.new_velocity();
    (new_position, new_velocity)
}

fn calculate_deltas(
    entity: &StorageEntity,
    throttle: Vector2d<f32>,
    elapsed: Time,
) -> (Vector2d<Length>, Vector2d<Velocity>) {
    let max_acceleration = Acceleration::new::<meter_per_second_squared>(50.0);
    let acceleration = throttle * max_acceleration;
    let velocity = entity.velocity(); // m/s
    let drag = 1.0 / Time::new::<second>(0.125); // hz (or 1/s)
    let drag_coefficient = drag * velocity; // m/s^2
    let acceleration = acceleration - drag_coefficient;
    let position_delta = (0.5 * acceleration * elapsed * elapsed) + velocity * elapsed; // m/s^2 * s^2 + m/s * s = m
    let velocity_delta = acceleration * elapsed; // m/s^2 * s = m/s
    (position_delta, velocity_delta)
}
