use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec4};
use bevy_reflect::prelude::*;
use bevy_transform::components::Transform;

/// The closed shell of a room: where its inside is, and the openings in it.
///
/// A light without a shadow map shines through every wall. One that has
/// [`Enclosed`] stays inside its shell, apart from what it sends out through the
/// openings, at the cost of a few comparisons per fragment. Likewise, a light
/// probe that has it lights only what is inside, whatever the shape of the plan,
/// where its own cuboid would reach through walls and round corners.
///
/// Everything is in the space of this entity's [`Transform`], which must not
/// scale. Shells need storage buffers. Without them, lights and light probes
/// behave as if they weren't enclosed.
#[derive(Component, Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Component, Default, Debug, Clone, PartialEq)]
#[require(Transform)]
pub struct LightEnclosure {
    /// What is in any of these is inside. Neighbors should overlap by more than
    /// [`Self::fade`], or light probes fade where they meet.
    pub cells: Vec<EnclosureCell>,
    /// Where light gets out.
    pub openings: Vec<EnclosureOpening>,
    /// How far in from the edge of the cells a light probe reaches its full
    /// weight, in meters. Lights have a hard edge.
    pub fade: f32,
    /// How far along its normal a surface is looked up, in meters.
    ///
    /// The edge of the cells runs inside the walls. With half the thickness of
    /// the walls here, a surface that faces out counts as outside however deep
    /// it is set into the wall, and one that faces in counts as inside.
    pub normal_offset: f32,
}

/// An upright box, whose vertical edges may be rounded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Default, Debug, Clone, PartialEq)]
pub struct EnclosureCell {
    /// The lowest corner.
    pub min: Vec3,
    /// The highest corner.
    pub max: Vec3,
    /// The radii of the vertical edges at (-X, -Z), (+X, -Z), (-X, +Z) and
    /// (+X, +Z).
    pub radii: Vec4,
}

/// A rectangular hole in the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Default, Debug, Clone, PartialEq)]
pub struct EnclosureOpening {
    /// The middle of the hole.
    pub center: Vec3,
    /// From the middle to the middle of two adjoining edges. Their cross product
    /// points out of the shell. Surfaces right beside an upright hole count as
    /// outside if they are beyond it, even where the edge of the cells runs a
    /// little further out.
    pub half_extents: [Vec3; 2],
    /// The share of the light that gets through.
    pub transmission: f32,
    /// The [`LightEnclosure`] behind the hole. Its walls stop the light again.
    /// Without one, the hole leads outside.
    pub into: Option<Entity>,
}

/// Keeps a [`PointLight`](crate::PointLight), a
/// [`SpotLight`](crate::SpotLight) or a [`LightProbe`](crate::LightProbe) in the
/// [`LightEnclosure`] of this entity.
///
/// A light whose shadow map is on is left to that, which also knows the shape
/// of what stands in the way.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Clone, PartialEq)]
pub struct Enclosed(#[entities] pub Entity);
