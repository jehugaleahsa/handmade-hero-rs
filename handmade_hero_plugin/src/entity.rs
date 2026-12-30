use handmade_hero_interface::{
    units::si::{length::Length, velocity::Velocity},
    vector_2d::Vector2d,
};
use serde::{Deserialize, Serialize};

use crate::{collision_deltas::CollisionDeltas, world_coordinate::WorldCoordinate};

#[derive(Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Clone, Copy)]
pub struct StorageEntityIndex(pub usize);

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    None,
    Player,
    Wall,
    Stairs,
}

impl EntityKind {
    #[inline]
    #[must_use]
    pub fn collides(self) -> bool {
        match self {
            EntityKind::Player | EntityKind::Wall => true,
            EntityKind::Stairs | EntityKind::None => false,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub(crate) struct EntityAttributes {
    kind: EntityKind,
    velocity: Vector2d<Velocity>,
    collision: Option<CollisionDeltas>,
    height: Length,
    width: Length,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StorageEntity {
    attributes: EntityAttributes,
    coordinate: WorldCoordinate,
}

impl StorageEntity {
    #[inline]
    #[must_use]
    pub fn new(
        kind: EntityKind,
        coordinate: WorldCoordinate,
        height: Length,
        width: Length,
    ) -> Self {
        let attributes = EntityAttributes {
            kind,
            velocity: Vector2d::default(),
            collision: None,
            height,
            width,
        };
        Self {
            attributes,
            coordinate,
        }
    }

    #[inline]
    #[must_use]
    pub fn kind(&self) -> EntityKind {
        self.attributes.kind
    }

    #[inline]
    #[must_use]
    pub fn coordinate(&self) -> &WorldCoordinate {
        &self.coordinate
    }

    #[inline]
    #[must_use]
    pub fn coordinate_mut(&mut self) -> &mut WorldCoordinate {
        &mut self.coordinate
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn velocity(&self) -> Vector2d<Velocity> {
        self.attributes.velocity
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn velocity_mut(&mut self) -> &mut Vector2d<Velocity> {
        &mut self.attributes.velocity
    }

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub fn collision(&self) -> Option<CollisionDeltas> {
        self.attributes.collision
    }

    #[inline]
    pub fn set_collision(&mut self, deltas: CollisionDeltas) {
        self.attributes.collision = Some(deltas);
    }

    #[inline]
    #[must_use]
    #[allow(unused)]
    pub fn height(&self) -> Length {
        self.attributes.height
    }

    #[inline]
    #[must_use]
    #[allow(unused)]
    pub fn width(&self) -> Length {
        self.attributes.width
    }

    #[inline]
    pub fn update_attributes(&mut self, attributes: EntityAttributes) {
        self.attributes = attributes;
    }
}

#[derive(Debug)]
pub struct SimulationEntity {
    attributes: EntityAttributes,
    storage_index: StorageEntityIndex,
    position: Vector2d<Length>,
    delta_z: i16,
}

impl SimulationEntity {
    #[inline]
    #[must_use]
    pub fn from_storage(
        index: StorageEntityIndex,
        entity: &StorageEntity,
        position: Vector2d<Length>,
    ) -> Self {
        let attributes = entity.attributes.clone();
        Self {
            attributes,
            storage_index: index,
            position,
            delta_z: 0,
        }
    }

    #[inline]
    #[must_use]
    pub fn kind(&self) -> EntityKind {
        self.attributes.kind
    }

    #[inline]
    #[must_use]
    pub fn position(&self) -> Vector2d<Length> {
        self.position
    }

    #[inline]
    #[must_use]
    pub fn position_mut(&mut self) -> &mut Vector2d<Length> {
        &mut self.position
    }

    #[inline]
    #[must_use]
    pub fn delta_z(&self) -> i16 {
        self.delta_z
    }

    #[inline]
    #[must_use]
    pub fn delta_z_mut(&mut self) -> &mut i16 {
        &mut self.delta_z
    }

    #[inline]
    #[must_use]
    pub fn velocity(&self) -> Vector2d<Velocity> {
        self.attributes.velocity
    }

    #[inline]
    #[must_use]
    pub fn velocity_mut(&mut self) -> &mut Vector2d<Velocity> {
        &mut self.attributes.velocity
    }

    #[inline]
    #[must_use]
    pub fn collision(&self) -> Option<CollisionDeltas> {
        self.attributes.collision
    }

    #[inline]
    #[allow(dead_code)]
    pub fn set_collision(&mut self, deltas: CollisionDeltas) {
        self.attributes.collision = Some(deltas);
    }

    #[inline]
    #[must_use]
    #[allow(unused)]
    pub fn height(&self) -> Length {
        self.attributes.height
    }

    #[inline]
    #[must_use]
    #[allow(unused)]
    pub fn width(&self) -> Length {
        self.attributes.width
    }

    #[inline]
    #[must_use]
    pub fn storage_index(&self) -> StorageEntityIndex {
        self.storage_index
    }

    #[inline]
    #[must_use]
    pub fn attributes(self) -> EntityAttributes {
        self.attributes
    }
}
