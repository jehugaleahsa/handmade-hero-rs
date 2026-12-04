use crate::chunk_key::ChunkKey;
use crate::collision_deltas::CollisionDeltas;
use crate::entity::{Entity, EntityKind, LowEntityIndex};
use crate::high_entity::{HighEntity, HighEntityIndex};
use crate::image::Image;
use crate::player::Player;
use crate::viewport::Viewport;
use crate::world::World;
use crate::world_coordinate::WorldCoordinate;
use crate::{chunk_generation, collision_detection};
use handmade_hero_interface::application::Application;
use handmade_hero_interface::application_error::{ApplicationError, Result};
use handmade_hero_interface::audio_context::AudioContext;
use handmade_hero_interface::back_buffer::BackBuffer;
use handmade_hero_interface::button::Button;
use handmade_hero_interface::color::Color;
use handmade_hero_interface::controller_state::ControllerState;
use handmade_hero_interface::display::Display;
use handmade_hero_interface::display_settings::DisplaySettings;
use handmade_hero_interface::game_state::GameState;
use handmade_hero_interface::initialize_context::InitializeContext;
use handmade_hero_interface::input_state::InputState;
use handmade_hero_interface::io::Io;
use handmade_hero_interface::key::Key;
use handmade_hero_interface::monitor::Monitor;
use handmade_hero_interface::monitor_mode::MonitorMode;
use handmade_hero_interface::plugin_state::PluginState;
use handmade_hero_interface::point_2d::Point2d;
use handmade_hero_interface::rectangle::Rectangle;
#[allow(unused)]
use handmade_hero_interface::stereo_sample::StereoSample;
use handmade_hero_interface::units::si::acceleration::Acceleration;
#[allow(unused)]
use handmade_hero_interface::units::si::frequency::Frequency;
use handmade_hero_interface::units::si::length::Length;
use handmade_hero_interface::units::si::time::Time;
use handmade_hero_interface::units::si::velocity::Velocity;
use handmade_hero_interface::update_render_context::UpdateRenderContext;
use handmade_hero_interface::vector_2d::Vector2d;
use image::ImageReader;
use std::f32;
use std::io::Cursor;
use uom::num::Zero;
use uom::si::acceleration::meter_per_second_squared;
use uom::si::frequency::hertz;
#[cfg(feature = "audio_debug")]
use uom::si::ratio::ratio;
use uom::si::time::second;

use crate::plugin_game_state::PluginGameState;

#[derive(Debug)]
pub struct ApplicationPlugin {
    player_image: Option<Image>,
}

impl ApplicationPlugin {
    #[unsafe(no_mangle)]
    #[must_use]
    pub extern "Rust" fn create_application() -> Box<dyn Application> {
        Box::new(Self { player_image: None })
    }

    fn initialize_direct(
        &mut self,
        #[allow(unused_variables)] game_state: &GameState,
        plugin_state: &mut PluginGameState,
        io: &dyn Io,
        back_buffer: &BackBuffer,
    ) {
        #[cfg(feature = "audio_debug")]
        Self::initialize_audio_debugging(game_state, plugin_state);
        self.player_image = Self::load_image(io, "player.bmp");

        // Create the primary player, initially linked to the keyboard
        let entity_index = Self::add_player(plugin_state, back_buffer);
        plugin_state.map_controller_to_player_index(PluginGameState::KEYBOARD_INDEX, entity_index);
    }

    #[cfg(feature = "audio_debug")]
    fn initialize_audio_debugging(game_state: &GameState, plugin_state: &mut PluginGameState) {
        // Track how many audio cursors to render at one time
        let audio = plugin_state.audio_mut();
        let update_frequency = game_state.game_update_frequency().get::<hertz>();
        #[expect(clippy::cast_sign_loss)]
        #[expect(clippy::cast_possible_truncation)]
        let max_cursor_count = (update_frequency / 2.0).round() as usize;
        audio.set_max_cursor_count(max_cursor_count);
    }

    fn load_image(io: &dyn Io, path: &str) -> Option<Image> {
        let Ok(image_bytes) = io.read_file_contents(path) else {
            return None;
        };
        let mut reader = ImageReader::new(Cursor::new(image_bytes));
        reader.set_format(image::ImageFormat::Bmp);
        let Ok(image) = reader.decode() else {
            return None;
        };
        let Ok(image_width) = usize::try_from(image.width()) else {
            return None;
        };
        let Ok(image_height) = usize::try_from(image.height()) else {
            return None;
        };
        let image_pixels = image.into_rgba32f();
        let mut image_buffer = BackBuffer::default();
        let Ok(()) = image_buffer.resize(image_width, image_height) else {
            return None;
        };
        let buffer_pixels = image_buffer.pixels_mut();
        for (position, pixel) in image_pixels.pixels().enumerate() {
            let [red, green, blue, alpha] = pixel.0;
            let color = Color::from_rgba(red, green, blue, alpha);
            buffer_pixels[position] = Color::from(color);
        }
        // For now, assume the player's feet are horizontally centered, sitting
        // just above some transparent padding at the bottom. The alignment is
        // the pixel under the feet, measured from the bottom-left corner.
        let alignment = Vector2d::from_x_y(50, 8);
        let image = Image::new(image_buffer, alignment);
        Some(image)
    }

    /// F11 switches between windowed and fullscreen on the monitor the window is on.
    fn process_display_hotkey(input_state: &InputState, display: &mut Display<'_>) {
        if !input_state.keyboard().key(Key::F11).was_pressed() {
            return;
        }
        let settings = match display.current() {
            DisplaySettings::Fullscreen { .. } => DisplaySettings::Windowed,
            DisplaySettings::Windowed => {
                let monitors = display.monitors();
                let Some(monitor) = monitors.iter().find(|monitor| monitor.current()) else {
                    return;
                };
                let current_refresh_rate = monitor.modes().find(|mode| mode.current());
                let Some(mode) = monitor
                    .modes()
                    .filter(|mode| {
                        current_refresh_rate.is_none_or(|m| mode.refresh_rate() == m.refresh_rate())
                    })
                    .max_by_key(|mode| Self::create_mode_key(mode))
                else {
                    return;
                };
                DisplaySettings::Fullscreen {
                    monitor_identifier: monitor.identifier().to_owned(),
                    mode: mode.clone(),
                }
            }
        };
        display.request(settings);
    }

    #[inline]
    #[must_use]
    fn create_mode_key(mode: &MonitorMode) -> (u32, u32, u32) {
        let resolution = mode.resolution();
        (
            resolution.width_px(),
            resolution.height_px(),
            mode.refresh_rate().get::<hertz>(),
        )
    }

    fn update_render_direct(
        &self,
        game_state: &GameState,
        plugin_state: &mut PluginGameState,
        input_state: &InputState,
        buffer: &mut BackBuffer,
    ) {
        let viewport = Viewport::fit(
            plugin_state.world(),
            buffer.width_px(),
            buffer.height_px(),
            plugin_state.zoom(),
        );

        Self::detect_controllers(plugin_state, input_state, buffer);

        if Self::ensure_chunks(plugin_state, &viewport) {
            Self::promote_entities_to_high(plugin_state);
        }

        #[cfg(not(feature = "tile_render_debug"))]
        let _ = Self::render_floor(&viewport, buffer);

        #[cfg(feature = "tile_render_debug")]
        let _ = Self::render_tile_debug(plugin_state, &viewport, buffer);

        self.update_and_render_players(game_state, input_state, plugin_state, &viewport, buffer);

        #[cfg(feature = "audio_debug")]
        let _ = Self::render_audio(game_state, plugin_state, &viewport, buffer);

        #[cfg(feature = "mouse_debug")]
        let _ = Self::render_mouse(input_state, &viewport, buffer);
    }

    fn detect_controllers(
        plugin_state: &mut PluginGameState,
        input_state: &InputState,
        back_buffer: &BackBuffer,
    ) {
        for (index, controller) in input_state.controllers().enumerate() {
            let index = index + 1; // Reserve 0 for the keyboard!
            if controller.enabled() {
                if Self::is_player_is_disabled(plugin_state, index)
                    && Self::is_input_detected(controller)
                {
                    let entity_index = if plugin_state.primary_controller_index().is_some() {
                        // The primary index is already assigned - new player
                        Self::add_player(plugin_state, back_buffer)
                    } else {
                        // This is the first controller registered - share the keyboard player
                        plugin_state.set_primary_controller_index(index);
                        plugin_state
                            .player_index_by_controller_index(PluginGameState::KEYBOARD_INDEX)
                            .unwrap() // SAFETY: Always a keyboard
                    };
                    plugin_state.map_controller_to_player_index(index, entity_index);
                    plugin_state.enable_player(entity_index);
                }
            } else {
                if let Some(entity_index) = plugin_state.player_index_by_controller_index(index) {
                    plugin_state.disable_player(entity_index);
                }
                if let Some(primary_index) = plugin_state.primary_controller_index()
                    && primary_index == index
                {
                    plugin_state.clear_primary_controller_index();
                }
            }
        }
    }

    fn is_player_is_disabled(plugin_state: &PluginGameState, controller_index: usize) -> bool {
        if let Some(entity_index) = plugin_state.player_index_by_controller_index(controller_index)
        {
            plugin_state.is_player_disabled(entity_index)
        } else {
            true
        }
    }

    /// For local development purposes, we detect inputs by checking for any sort of input.
    fn is_input_detected(controller: &ControllerState) -> bool {
        let button_pressed = Button::ALL
            .iter()
            .map(|b| controller.button(*b))
            .any(|b| b.half_transition_count() > 0);
        if button_pressed {
            return true;
        }
        let left_joystick = controller.left_joystick();
        if left_joystick.x_ratio() != 0.0 || left_joystick.y_ratio() != 0.0 {
            return true;
        }
        let right_joystick = controller.right_joystick();
        if right_joystick.x_ratio() != 0.0 || right_joystick.y_ratio() != 0.0 {
            return true;
        }
        controller.left_trigger_ratio() != 0.0 || controller.right_trigger_ratio() != 0.0
    }

    fn add_player(plugin_state: &mut PluginGameState, back_buffer: &BackBuffer) -> LowEntityIndex {
        let player = Self::create_player(plugin_state, back_buffer);
        let center = Self::view_center(plugin_state).clone();
        plugin_state.add_entity_as_high(player, &center)
    }

    fn create_player(plugin_state: &PluginGameState, back_buffer: &BackBuffer) -> Entity {
        let world = plugin_state.world();
        let position = Self::view_center(plugin_state).centered();

        // The collision bounds are measured in pixels of the player image as drawn without
        // zoom, so they convert to meters at a zoom of 1.0 whatever the current zoom is.
        let viewport = Viewport::fit(world, back_buffer.width_px(), back_buffer.height_px(), 1.0);
        let height = viewport.to_meters(100.0);
        let width = viewport.to_meters(100.0);

        let top = height * 0.0625;
        let left_delta_px = -42.0;
        let left = viewport.to_meters(left_delta_px);
        let right_delta_px = 42.0;
        let right = viewport.to_meters(right_delta_px);
        let deltas = CollisionDeltas {
            top,
            bottom: Length::zero(),
            left,
            right,
        };

        let mut player = Entity::new(EntityKind::Player, position, height, width);
        player.set_collision(deltas);
        player
    }

    fn ensure_chunks(plugin_state: &mut PluginGameState, viewport: &Viewport) -> bool {
        let center = Self::view_center(plugin_state).clone();
        let [width, height] = viewport.bounds().values();
        // We give ourselves an extra tile of margin on either side
        let tile_size = plugin_state.world().tile_size();
        let margin = Vector2d::from_x_y(width, height) / 2.0 + Vector2d::splat(tile_size);
        let bottom_left = center.shifted(-margin).chunk_key();
        let top_right = center.shifted(margin).chunk_key();
        Self::ensure_level_chunks(
            plugin_state,
            bottom_left,
            top_right,
            chunk_generation::initialize_chunk,
        )
    }

    fn ensure_level_chunks(
        plugin_state: &mut PluginGameState,
        min: ChunkKey,
        max: ChunkKey,
        initializer: impl Fn(&mut PluginGameState, ChunkKey),
    ) -> bool {
        debug_assert_eq!(min.z(), max.z());
        let mut generated = false;
        let z = min.z();
        for y in min.y()..=max.y() {
            for x in min.x()..=max.x() {
                let key = ChunkKey::at_x_y_z(x, y, z);
                if let (chunk, _) = plugin_state.world_mut().get_or_add_chunk(key)
                    && !chunk.initialized()
                {
                    initializer(plugin_state, key);
                    generated = true;
                }
            }
        }
        generated
    }

    fn floor_color() -> Color<u8> {
        Color::from_rgb(0xCC, 0xCC, 0xCC)
    }

    /// Fills the whole buffer with the floor color, ready for the entities to be drawn over it.
    #[cfg(not(feature = "tile_render_debug"))]
    fn render_floor(viewport: &Viewport, buffer: &mut BackBuffer) -> Result<()> {
        let pixels = buffer.pixels_mut();
        let color = Self::floor_color();
        Self::render_rectangle(viewport, &viewport.bounds_px(), color, pixels)
    }

    /// Draws the floor in a way that makes mistakes in chunk generation and coordinate math
    /// visible. Space with no generated chunk behind it is magenta, and the tile each player's
    /// coordinate resolves to is black.
    #[cfg(feature = "tile_render_debug")]
    fn render_tile_debug(
        plugin_state: &PluginGameState,
        viewport: &Viewport,
        buffer: &mut BackBuffer,
    ) -> Result<()> {
        let pixels = buffer.pixels_mut();
        let missing_chunk_color = Color::from_rgb(0xCC, 0x00, 0xCC);
        Self::render_rectangle(viewport, &viewport.bounds_px(), missing_chunk_color, pixels)?;

        // Every generated chunk in view on the camera's floor covers the magenta with floor.
        let world = plugin_state.world();
        let tile_size = world.tile_size();
        let half_tile = Vector2d::splat(tile_size / 2.0);
        let chunk_height = f32::from(world.rows()) * tile_size;
        let chunk_width = f32::from(world.columns()) * tile_size;
        let center = Self::view_center(plugin_state);
        let [width, height] = viewport.bounds().values();
        let half_view = Vector2d::from_x_y(width, height) / 2.0;
        let min = center.shifted(-half_view).chunk_key();
        let max = center.shifted(half_view).chunk_key();
        for y in min.y()..=max.y() {
            for x in min.x()..=max.x() {
                let key = ChunkKey::at_x_y_z(x, y, min.z());
                if world.get_chunk(key).is_none() {
                    continue;
                }
                // A new coordinate sits at the center of the chunk's bottom-left tile.
                let corner_tile = WorldCoordinate::new(world, key);
                let bottom_left = center.distance_to(&corner_tile) - half_tile;
                let chunk_rectangle =
                    Rectangle::new(bottom_left.y(), bottom_left.x(), chunk_height, chunk_width);
                let chunk_rectangle = viewport.to_buffer_rectangle(&chunk_rectangle);
                let color = Self::floor_color();
                Self::render_rectangle(viewport, &chunk_rectangle, color, pixels)?;
            }
        }

        let player_tile_color = Color::from_rgb(0x00, 0x00, 0x00);
        for player in plugin_state.players() {
            let coordinate = player.coordinate();
            if coordinate.chunk_key().z() != center.chunk_key().z() {
                continue;
            }
            // Backing the offset within the tile out of the player's position leaves the
            // center of the tile the player is in.
            let position = center.distance_to(coordinate);
            let (offset_x, offset_y) = coordinate.tile_offset().to_tuple();
            let tile_center = Point2d::from_x_y(position.x() - offset_x, position.y() - offset_y);
            let tile_rectangle =
                Rectangle::from_center_height_width(tile_center, tile_size, tile_size);
            let tile_rectangle = viewport.to_buffer_rectangle(&tile_rectangle);
            Self::render_rectangle(viewport, &tile_rectangle, player_tile_color, pixels)?;
        }
        Ok(())
    }

    fn update_and_render_players(
        &self,
        game_state: &GameState,
        input_state: &InputState,
        plugin_state: &mut PluginGameState,
        viewport: &Viewport,
        buffer: &mut BackBuffer,
    ) {
        let mut primary_rendered = false;
        for (index, controller) in input_state.controllers().enumerate() {
            if controller.enabled() {
                let index = index + 1; // 0 is reserved for the keyboard!
                Self::update_zoom(game_state, plugin_state, controller);
                if let Some(player) = plugin_state.player_by_controller_index(index) {
                    let old_coordinate = player.entity().coordinate().clone();
                    let (new_coordinate, new_position, new_velocity, provided) =
                        Self::find_player_motion(game_state, plugin_state, controller, &player);
                    // Render non-primary players immediately. Only render the primary
                    // player if input was provided. Otherwise, fallback to the keyboard.
                    // This prevents double movement for the primary player.
                    let player_index = player.entity_index();
                    let is_not_primary = plugin_state
                        .primary_controller_index()
                        .is_none_or(|pi| pi != index);
                    if (is_not_primary || provided)
                        && let Some(mut player) = plugin_state.player_by_controller_index_mut(index)
                    {
                        *player.high_entity().position_mut() = new_position;
                        *player.entity().coordinate_mut() = new_coordinate.clone();
                        *player.entity().velocity_mut() = new_velocity;
                        if let Some(offset) =
                            Self::update_camera(plugin_state, &old_coordinate, &new_coordinate)
                        {
                            Self::adjust_high_entities(plugin_state, offset);
                            Self::promote_entities_to_high(plugin_state);
                        }
                    }
                    plugin_state.move_entity(player_index, &old_coordinate);
                    primary_rendered = provided;
                }
            }
        }

        if !primary_rendered {
            let keyboard = input_state.keyboard().as_controller();
            Self::update_zoom(game_state, plugin_state, keyboard);
            if let Some(player) =
                plugin_state.player_by_controller_index(PluginGameState::KEYBOARD_INDEX)
            {
                let old_coordinate = player.entity().coordinate().clone();
                let (new_coordinate, new_position, new_velocity, _) =
                    Self::find_player_motion(game_state, plugin_state, keyboard, &player);
                let player_index = player.entity_index();
                if let Some(mut player) =
                    plugin_state.player_by_controller_index_mut(PluginGameState::KEYBOARD_INDEX)
                {
                    *player.high_entity().position_mut() = new_position;
                    *player.entity().coordinate_mut() = new_coordinate.clone();
                    *player.entity().velocity_mut() = new_velocity;
                    if let Some(offset) =
                        Self::update_camera(plugin_state, &old_coordinate, &new_coordinate)
                    {
                        Self::adjust_high_entities(plugin_state, offset);
                        Self::promote_entities_to_high(plugin_state);
                    }
                }
                plugin_state.move_entity(player_index, &old_coordinate);
            }
        }
        self.render_high_entities(plugin_state, viewport, buffer);
    }

    fn render_high_entities(
        &self,
        plugin_state: &PluginGameState,
        viewport: &Viewport,
        buffer: &mut BackBuffer,
    ) {
        let mut sorted_entities: Vec<&HighEntity> = plugin_state.high_entities().collect();
        sorted_entities.sort_by(|x, y| {
            x.position()
                .y()
                .partial_cmp(&y.position().y())
                .unwrap()
                .reverse()
        });
        let z = Self::view_center(plugin_state).chunk_key().z();
        for high_entity in sorted_entities {
            if let Some(entity) = plugin_state.entity(high_entity.index()) {
                if entity.coordinate().chunk_key().z() != z {
                    // Only render entities in the current layer
                    continue;
                }
                match entity.kind() {
                    EntityKind::Player => {
                        self.render_player(viewport, buffer, *high_entity.position());
                    }
                    EntityKind::Stairs => {
                        let color = Color::from_rgb(0xAA, 0xAA, 0xAA);
                        Self::render_tile(
                            viewport,
                            buffer,
                            plugin_state.world(),
                            high_entity,
                            color,
                        );
                    }
                    EntityKind::Wall => {
                        let color = Color::from_rgb(0xFF, 0xFF, 0xFF);
                        Self::render_tile(
                            viewport,
                            buffer,
                            plugin_state.world(),
                            high_entity,
                            color,
                        );
                    }
                }
            }
        }
    }

    fn render_tile(
        viewport: &Viewport,
        buffer: &mut BackBuffer,
        world: &World,
        high_entity: &HighEntity,
        color: Color<u8>,
    ) {
        let [x, y] = high_entity.position().values();
        let center = Point2d::from_x_y(x, y);
        let tile_size = world.tile_size();
        let rectangle = Rectangle::from_center_height_width(center, tile_size, tile_size);
        let rectangle = viewport.to_buffer_rectangle(&rectangle);
        let pixels = buffer.pixels_mut();
        let _ = Self::render_rectangle(viewport, &rectangle, color, pixels);
    }

    fn update_zoom(
        game_state: &GameState,
        plugin_state: &mut PluginGameState,
        controller: &ControllerState,
    ) {
        let zoom = Self::calculate_zoom(game_state, plugin_state.zoom(), controller);
        plugin_state.set_zoom(zoom);
    }

    /// Scales the zoom by the right joystick's vertical tilt.
    ///
    /// Zooming multiplies rather than adds, so each second the stick is held changes the zoom
    /// by the same ratio at every level, and tilting the other way exactly undoes it.
    #[must_use]
    fn calculate_zoom(
        game_state: &GameState,
        previous_zoom: f32,
        controller: &ControllerState,
    ) -> f32 {
        const MIN_ZOOM: f32 = 0.25;
        const MAX_ZOOM: f32 = 2.0;
        // A fully tilted stick doubles or halves the zoom this many times per second.
        const DOUBLINGS_PER_SECOND: f32 = 1.0;

        let tilt = controller.right_joystick().y_ratio();
        let seconds = game_state.frame_duration().get::<second>();
        let zoom = previous_zoom * (DOUBLINGS_PER_SECOND * tilt * seconds).exp2();
        zoom.clamp(MIN_ZOOM, MAX_ZOOM)
    }

    fn find_player_motion(
        game_state: &GameState,
        plugin_state: &PluginGameState,
        controller: &ControllerState,
        player: &Player<'_>,
    ) -> (WorldCoordinate, Vector2d<Length>, Vector2d<Velocity>, bool) {
        let entity = player.entity();
        let (position_delta, velocity_delta, provided) =
            Self::calculate_deltas(game_state, entity, controller);

        let high_entity = player.high_entity();
        let old_coordinate = entity.coordinate();
        let collision_result = collision_detection::collide_and_slide(
            plugin_state,
            high_entity,
            entity,
            position_delta,
            velocity_delta,
        );
        let new_position = collision_result.new_position();
        let center = Self::view_center(plugin_state);
        let mut new_coordinate = center.shifted(new_position);
        if !old_coordinate.is_same_tile(&new_coordinate)
            && chunk_generation::is_entity_kind(plugin_state, &new_coordinate, EntityKind::Stairs)
        {
            let player_z = old_coordinate.chunk_key().z();
            if player_z == 0 {
                new_coordinate = new_coordinate.elevated(1);
            } else if player_z == 1 {
                new_coordinate = new_coordinate.elevated(-1);
            }
        }
        let new_velocity = collision_result.new_velocity();
        (new_coordinate, new_position, new_velocity, provided)
    }

    fn calculate_deltas(
        game_state: &GameState,
        player: &Entity,
        controller: &ControllerState,
    ) -> (Vector2d<Length>, Vector2d<Velocity>, bool) {
        let (throttle, provided) = Self::calculate_throttle(controller);
        let max_acceleration = Acceleration::new::<meter_per_second_squared>(50.0);
        let acceleration = throttle * max_acceleration;
        let velocity = player.velocity(); // m/s
        let drag = 1.0 / Time::new::<second>(0.125); // hz (or 1/s)
        let drag_coefficient = drag * velocity; // m/s^2
        let acceleration = acceleration - drag_coefficient;
        let elapsed = game_state.frame_duration(); // s
        let position_delta = (0.5 * acceleration * elapsed * elapsed) + velocity * elapsed; // m/s^2 * s^2 + m/s * s = m
        let velocity_delta = acceleration * elapsed; // m/s^2 * s = m/s
        (position_delta, velocity_delta, provided)
    }

    fn calculate_throttle(controller: &ControllerState) -> (Vector2d<f32>, bool) {
        let mut throttle = Self::calculate_input_deltas(controller);
        let provided = throttle != Vector2d::default();
        let throttle_squared = throttle.length_squared();
        if throttle_squared > 1.0 {
            throttle /= throttle_squared.sqrt();
        }
        (throttle, provided)
    }

    fn calculate_input_deltas(controller: &ControllerState) -> Vector2d<f32> {
        let delta_x = Self::calculate_controller_delta_x(controller);
        let delta_y = Self::calculate_controller_delta_y(controller);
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

    /// The world position drawn at the center of the screen.
    fn view_center(plugin_state: &PluginGameState) -> &WorldCoordinate {
        plugin_state.camera_position()
    }

    fn render_player(
        &self,
        viewport: &Viewport,
        buffer: &mut BackBuffer,
        position: Vector2d<Length>,
    ) {
        let Some(ref image) = self.player_image else {
            return;
        };
        #[expect(clippy::cast_precision_loss)]
        let height = viewport.to_meters(image.buffer().height_px() as f32);
        #[expect(clippy::cast_precision_loss)]
        let width = viewport.to_meters(image.buffer().width_px() as f32);
        // The player's coordinate is where their feet touch the ground, the same point the
        // collision box grows up from, so the image's alignment point is placed right on it.
        #[expect(clippy::cast_precision_loss)]
        let x_alignment = viewport.to_meters(image.offset_px().x() as f32);
        #[expect(clippy::cast_precision_loss)]
        let y_alignment = viewport.to_meters(image.offset_px().y() as f32);
        let left = position.x() - x_alignment;
        let bottom = position.y() - y_alignment;
        let rectangle = Rectangle::new(bottom, left, height, width);
        let rectangle = viewport.to_buffer_rectangle(&rectangle);
        #[expect(clippy::cast_possible_truncation)]
        buffer.copy_from_buffer(
            image.buffer(),
            rectangle.left() as isize,
            rectangle.bottom() as isize,
        );
    }

    fn update_camera(
        plugin_state: &mut PluginGameState,
        old_coordinate: &WorldCoordinate,
        new_coordinate: &WorldCoordinate,
    ) -> Option<Vector2d<Length>> {
        if old_coordinate.chunk_key() == new_coordinate.chunk_key() {
            return None;
        }
        let old_camera_coordinate = plugin_state.camera_position().clone();
        let camera_coordinate = new_coordinate.centered();
        *plugin_state.camera_position_mut() = camera_coordinate.clone();

        // All high entities are adjusted by the same offset from the old and new coordinates.
        let offset = camera_coordinate.distance_to(&old_camera_coordinate);
        Some(offset)
    }

    fn adjust_high_entities(plugin_state: &mut PluginGameState, offset: Vector2d<Length>) {
        let center = Self::view_center(plugin_state).clone();
        let curtain = Self::calculate_camera_curtain(plugin_state);
        // Update the camera-relative positions when entering a new chunk
        let mut index = 0;
        while index < plugin_state.high_entity_count() {
            let high_entity_index = HighEntityIndex(index);
            if Self::is_high_entity_in_curtiain(
                plugin_state,
                high_entity_index,
                curtain,
                center.chunk_key().z(),
            ) {
                if let Some(high_entity) = plugin_state.high_entity_mut(high_entity_index) {
                    *high_entity.position_mut() += offset;
                }
                index += 1;
            } else {
                // The entity's coordinate needs no update here - it's already current.
                plugin_state.remove_high_entity(high_entity_index);
            }
        }
    }

    fn is_high_entity_in_curtiain(
        plugin_state: &PluginGameState,
        high_entity_index: HighEntityIndex,
        curtain: Rectangle<Length>,
        z: i16,
    ) -> bool {
        let Some(high_entity) = plugin_state.high_entity(high_entity_index) else {
            return false;
        };
        let Some(entity) = plugin_state.entity(high_entity.index()) else {
            return false;
        };
        if entity.coordinate().chunk_key().z() != z {
            return false;
        }
        let position = *high_entity.position();
        let [x, y] = position.values();
        let point = Point2d::from_x_y(x, y);
        curtain.contains_point(point)
    }

    fn promote_entities_to_high(plugin_state: &mut PluginGameState) {
        let center = Self::view_center(plugin_state).clone();
        let curtain = Self::calculate_camera_curtain(plugin_state);
        let max_width = curtain.width() / 2.0;
        let max_height = curtain.height() / 2.0;
        let min_chunk = center.shifted(Vector2d::from(curtain.bottom_left()));
        let max_chunk = center.shifted(Vector2d::from(curtain.top_right()));
        for chunk_y in min_chunk.chunk_key().y()..=max_chunk.chunk_key().y() {
            for chunk_x in min_chunk.chunk_key().x()..=max_chunk.chunk_key().x() {
                let chunk_key = ChunkKey::at_x_y_z(chunk_x, chunk_y, center.chunk_key().z());
                plugin_state.make_high_entities(&center, chunk_key, max_width, max_height);
            }
        }
    }

    fn calculate_camera_curtain(plugin_state: &PluginGameState) -> Rectangle<Length> {
        let tile_size = plugin_state.world().tile_size();
        let max_height = tile_size * f32::from(plugin_state.world().rows()) * 1.5;
        let max_width = tile_size * f32::from(plugin_state.world().columns()) * 1.5;
        Rectangle::new(-max_height, -max_width, max_height * 2.0, max_width * 2.0)
    }

    fn render_rectangle(
        viewport: &Viewport,
        rectangle: &Rectangle<f32>,
        color: Color<u8>,
        pixels: &mut [Color<u8>],
    ) -> Result<()> {
        let window_bounds = viewport.bounds_px();
        let rectangle = rectangle.bound_to(&window_bounds);
        let rectangle = rectangle.round_to_usize()?;
        if rectangle.width() == 0 {
            // Avoid iterating over rows when there are no columns.
            return Ok(());
        }

        #[expect(clippy::cast_sign_loss)]
        #[expect(clippy::cast_possible_truncation)]
        let pitch = window_bounds.width() as usize;
        let mut index = rectangle.bottom() * pitch + rectangle.left();
        for _y in rectangle.bottom()..rectangle.top() {
            let row = index;
            for _x in rectangle.left()..rectangle.right() {
                pixels[index] = color;
                index += 1;
            }
            index = row + pitch;
        }
        Ok(())
    }

    #[cfg(feature = "audio_debug")]
    fn render_audio(
        game_state: &GameState,
        plugin_state: &PluginGameState,
        viewport: &Viewport,
        buffer: &mut BackBuffer,
    ) -> Result<()> {
        use uom::si::information::byte;

        let Some(buffer_length) = game_state.audio().buffer_length() else {
            return Ok(());
        };
        let window_bounds = viewport.bounds_px();
        let padding_x = 50.0;
        let padding_y = 50.0;
        let height = 100.0;
        let line_bottom = window_bounds.top() - padding_y - height;
        let play_color = Color::from_rgb(0xFF, 0x00, 0x00);
        let write_color = Color::from_rgb(0x00, 0xFF, 0x00);
        let boundary_color = Color::from_rgb(0xFF, 0xFF, 0x00);
        let pixels = buffer.pixels_mut();

        let window_width = window_bounds.width();
        let buffer_length_bytes = buffer_length.get::<byte>();
        #[expect(clippy::cast_precision_loss)]
        let chunk = (window_width - 2.0 * padding_x) / buffer_length_bytes as f32;
        let audio = plugin_state.audio();
        for (index, (play_cursor, write_cursor)) in audio
            .flip_play_cursors()
            .zip(audio.flip_write_cursors())
            .enumerate()
        {
            let bottom = if index + 1 == audio.flips_len() {
                line_bottom - height * 3.0
            } else {
                line_bottom
            };
            #[expect(clippy::cast_precision_loss)]
            let x = padding_x + chunk * play_cursor as f32;
            let line = Rectangle::new(bottom, x, height, 1.0);
            let line = viewport.flip_to_buffer(&line);
            Self::render_rectangle(viewport, &line, play_color, pixels)?;

            #[expect(clippy::cast_precision_loss)]
            let x = padding_x + chunk * write_cursor as f32;
            let line = Rectangle::new(bottom, x, height, 1.0);
            let line = viewport.flip_to_buffer(&line);
            Self::render_rectangle(viewport, &line, write_color, pixels)?;
        }

        if let Some(play_cursor) = game_state.audio().output_play_cursor() {
            let bottom = line_bottom - height;
            #[expect(clippy::cast_precision_loss)]
            let x = padding_x + chunk * play_cursor as f32;
            let line = Rectangle::new(bottom, x, height, 1.0);
            let line = viewport.flip_to_buffer(&line);
            Self::render_rectangle(viewport, &line, play_color, pixels)?;
        }

        if let Some(write_cursor) = game_state.audio().output_write_cursor() {
            let bottom = line_bottom - height;
            #[expect(clippy::cast_precision_loss)]
            let x = padding_x + chunk * write_cursor as f32;
            let line = Rectangle::new(bottom, x, height, 1.0);
            let line = viewport.flip_to_buffer(&line);
            Self::render_rectangle(viewport, &line, write_color, pixels)?;
        }

        if let Some(expected_frame_boundary) = game_state.audio().expected_frame_boundary() {
            let bottom = line_bottom - height;
            #[expect(clippy::cast_precision_loss)]
            let x = padding_x + chunk * expected_frame_boundary as f32;
            let line = Rectangle::new(bottom, x, height, 1.0);
            let line = viewport.flip_to_buffer(&line);
            Self::render_rectangle(viewport, &line, boundary_color, pixels)?;
        }

        if let Some(write_offset) = game_state.audio().output_write_offset() {
            let bottom = line_bottom - 2.0 * height;
            #[expect(clippy::cast_precision_loss)]
            let x = padding_x + chunk * write_offset as f32;
            let line = Rectangle::new(bottom, x, height, 1.0);
            let line = viewport.flip_to_buffer(&line);
            Self::render_rectangle(viewport, &line, play_color, pixels)?;

            if let Some(write_length) = game_state.audio().output_write_length() {
                #[expect(clippy::cast_precision_loss)]
                let write_end = write_offset as f32 + write_length.get::<byte>() as f32;
                let x = padding_x + chunk * write_end;
                let line = Rectangle::new(bottom, x, height, 1.0);
                let line = viewport.flip_to_buffer(&line);
                Self::render_rectangle(viewport, &line, write_color, pixels)?;
            }
        }

        Ok(())
    }

    #[cfg(feature = "mouse_debug")]
    fn render_mouse(
        input_state: &InputState,
        viewport: &Viewport,
        buffer: &mut BackBuffer,
    ) -> Result<()> {
        let mouse = input_state.mouse();
        let pixels = buffer.pixels_mut();

        // The position does not need translated into world-relative coordinates
        #[expect(clippy::cast_precision_loss)]
        let bottom = mouse.y() as f32;
        #[expect(clippy::cast_precision_loss)]
        let left = mouse.x() as f32;
        let length = 10.0;
        let position = Rectangle::new(bottom - length / 2.0, left - length / 2.0, length, length);
        let color = Color::from_rgb(0xFF, 0x00, 0x00);
        Self::render_rectangle(viewport, &position, color, pixels)?;

        for (index, button) in mouse.buttons().enumerate() {
            if button.ended_down() {
                let bottom = 100.0;
                #[expect(clippy::cast_precision_loss)]
                let offset = index as f32 * 25.0 + 100.0;
                let indicator = Rectangle::new(bottom, offset, length, length);
                let indicator = viewport.flip_to_buffer(&indicator);
                Self::render_rectangle(viewport, &indicator, color, pixels)?;
            }
        }

        Ok(())
    }

    #[cfg(feature = "audio_debug")]
    fn write_sound_direct(
        game_state: &GameState,
        plugin_state: &mut PluginGameState,
        sound_buffer: &mut [StereoSample],
    ) {
        const C_HERTZ: f32 = 261.63;
        const TWO_PI: f32 = 2.0 * f32::consts::PI;

        let audio_state = game_state.audio();
        let frequency = audio_state.frequency();
        let volume = audio_state.volume();

        #[expect(clippy::cast_sign_loss)]
        #[expect(clippy::cast_possible_truncation)]
        let tone = Frequency::new::<hertz>(C_HERTZ as u32);
        let period = if tone == Frequency::zero() {
            0
        } else {
            (frequency / tone).get::<ratio>()
        };

        let plugin_audio_state = plugin_state.audio_mut();
        let mut theta = plugin_audio_state.theta();
        for outbound in sound_buffer {
            #[expect(clippy::cast_precision_loss)]
            let step = if period == 0 {
                0.0
            } else {
                1.0 / period as f32
            };
            theta += TWO_PI * step;
            if theta >= TWO_PI {
                theta -= TWO_PI;
            }
            let value = f32::from(volume) * theta.sin();
            #[expect(clippy::cast_possible_truncation)]
            let value = value as i16;
            let sample = StereoSample::from_left_right(value, value);
            *outbound = sample;
        }
        plugin_audio_state.set_theta(theta);
    }

    #[cfg(feature = "audio_debug")]
    fn capture_audio_flip(game_state: &GameState, plugin_state: &mut PluginGameState) {
        let audio = game_state.audio();
        if let Some(play_cursor) = audio.flip_play_cursor()
            && let Some(write_cursor) = audio.flip_write_cursor()
        {
            plugin_state
                .audio_mut()
                .add_flip_data(play_cursor, write_cursor);
        }
    }
}

impl Application for ApplicationPlugin {
    #[inline]
    fn name(&self) -> String {
        String::from("Handmade Hero")
    }

    fn suggest_frame_duration(&self, _monitors: &[Monitor]) -> Option<Time> {
        None
    }

    #[inline]
    fn create_plugin_state(&self) -> Box<dyn PluginState> {
        Box::new(PluginGameState::new())
    }

    fn deserialize_plugin_state(
        &self,
        deserializer: &mut dyn erased_serde::Deserializer<'_>,
    ) -> Result<Box<dyn PluginState>> {
        // This is the only place that knows the bytes describe a `PluginGameState`, which is
        // why deserialization has to happen on this side of the plugin boundary.
        let plugin_state: PluginGameState = erased_serde::deserialize(deserializer)
            .map_err(|e| ApplicationError::wrap("Could not deserialize the game state", e))?;
        Ok(Box::new(plugin_state))
    }

    fn initialize(&mut self, context: InitializeContext<'_>) {
        let InitializeContext {
            game_state,
            plugin_state,
            io,
            back_buffer,
            ..
        } = context;
        if let Some(plugin_state) = plugin_state.downcast_mut::<PluginGameState>() {
            self.initialize_direct(game_state, plugin_state, io, back_buffer);
        }
    }

    fn update_render(&mut self, context: UpdateRenderContext<'_>) {
        let UpdateRenderContext {
            game_state,
            plugin_state,
            input_state,
            buffer,
            mut display,
            ..
        } = context;
        Self::process_display_hotkey(input_state, &mut display);
        if let Some(plugin_state) = plugin_state.downcast_mut::<PluginGameState>() {
            self.update_render_direct(game_state, plugin_state, input_state, buffer);
        }
    }

    fn write_sound(&mut self, #[allow(unused)] context: AudioContext<'_>) {
        #[cfg(feature = "audio_debug")]
        {
            let AudioContext {
                game_state,
                plugin_state,
                mut sound_buffer,
                ..
            } = context;
            let Some(plugin_state) = plugin_state.downcast_mut::<PluginGameState>() else {
                return;
            };
            let Some(samples) = sound_buffer.as_samples_mut::<StereoSample>() else {
                return;
            };
            Self::write_sound_direct(game_state, plugin_state, samples);
            Self::capture_audio_flip(game_state, plugin_state);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        application_plugin::ApplicationPlugin,
        chunk_key::ChunkKey,
        entity::{Entity, EntityKind},
        plugin_game_state::PluginGameState,
        world_coordinate::WorldCoordinate,
    };

    #[test]
    fn demoting_an_entity_on_another_floor_leaves_it_where_it_was() {
        let mut plugin_state = PluginGameState::new();
        let tile_size = plugin_state.world().tile_size();
        let old_camera = plugin_state.camera_position().clone();
        // A wall one floor above the camera, three tiles to its right.
        let wall_coordinate = old_camera.shifted_tiles(3, 0).elevated(1);
        let wall = Entity::new(
            EntityKind::Wall,
            wall_coordinate.clone(),
            tile_size,
            tile_size,
        );
        let wall_index = plugin_state.add_entity_as_high(wall, &old_camera);

        // The camera moves far enough away that the wall stops being high.
        let far_chunk = ChunkKey::at_x_y_z(3, 0, 0);
        let new_camera = WorldCoordinate::new(plugin_state.world(), far_chunk).centered();
        *plugin_state.camera_position_mut() = new_camera.clone();
        let offset = new_camera.distance_to(&old_camera);
        ApplicationPlugin::adjust_high_entities(&mut plugin_state, offset);

        assert_eq!(plugin_state.find_high_entity_index(wall_index), None);
        let coordinate = plugin_state.entity(wall_index).unwrap().coordinate();
        assert_eq!(coordinate.chunk_key(), wall_coordinate.chunk_key());
        assert!(coordinate.is_same_tile(&wall_coordinate));
    }
}
