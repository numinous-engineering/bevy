//! Keeps lights and light probes inside the shell of a room.
//!
//! See [`LightEnclosure`] for what it is for. The shells of a frame share one
//! storage buffer of `vec4`s. Lights and light probes carry the place of their
//! shell in the upper half of their flags: see [`RenderLightEnclosures::flags`].

use bevy_app::{App, Plugin};
use bevy_ecs::{entity::EntityHashMap, prelude::*};
use bevy_light::{Enclosed, LightEnclosure};
use bevy_log::warn_once;
use bevy_math::{Vec3, Vec4};
use bevy_render::{
    render_resource::{BindingResource, BufferUsages, RawBufferVec},
    renderer::{RenderDevice, RenderQueue},
    sync_world::{MainEntity, MainEntityHashMap},
    Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderSystems,
};
use bevy_shader::load_shader_library;
use bevy_transform::components::GlobalTransform;

/// How far the place of a shell is shifted in the flags of a light or a light
/// probe. `light_enclosure.wesl` shifts it back.
const ENCLOSURE_SHIFT: u32 = 16;

/// The most `vec4`s whose place fits into the flags.
const MAX_ENCLOSURE_VECTORS: usize = (1 << (32 - ENCLOSURE_SHIFT)) - 1;

/// Adds support for [`LightEnclosure`].
pub struct LightEnclosurePlugin;

impl Plugin for LightEnclosurePlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "light_enclosure.wesl");

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_gpu_resource::<RenderLightEnclosures>()
            .add_systems(
                ExtractSchedule,
                extract_light_enclosures.in_set(ExtractLightEnclosures),
            )
            .add_systems(
                Render,
                upload_light_enclosures.in_set(RenderSystems::PrepareResources),
            );
    }
}

/// When the shells are extracted. Whatever carries one in its flags comes after.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExtractLightEnclosures;

/// The shells of this frame.
#[derive(Resource)]
pub struct RenderLightEnclosures {
    vectors: RawBufferVec<Vec4>,
    /// Where the shell of each light and light probe starts.
    places: MainEntityHashMap<u32>,
}

impl Default for RenderLightEnclosures {
    fn default() -> Self {
        Self {
            vectors: RawBufferVec::new(BufferUsages::STORAGE),
            places: MainEntityHashMap::default(),
        }
    }
}

impl RenderLightEnclosures {
    /// What to add to the flags of this light or light probe: nothing if it isn't enclosed.
    pub fn flags(&self, entity: MainEntity) -> u32 {
        self.places
            .get(&entity)
            .map_or(0, |place| (place + 1) << ENCLOSURE_SHIFT)
    }

    /// The buffer with all shells.
    pub fn binding(&self) -> Option<BindingResource<'_>> {
        self.vectors.binding()
    }

    /// Appends a shell. `places` says where each shell starts.
    fn push(
        &mut self,
        enclosure: &LightEnclosure,
        transform: &GlobalTransform,
        places: &EntityHashMap<u32>,
    ) {
        let local_from_world = transform.affine().inverse();
        for row in 0..3 {
            self.vectors.push(
                Vec3::from(local_from_world.matrix3.row(row))
                    .extend(local_from_world.translation[row]),
            );
        }
        self.vectors.push(Vec4::new(
            enclosure.cells.len() as f32,
            enclosure.openings.len() as f32,
            enclosure.fade.max(1e-4),
            enclosure.normal_offset,
        ));
        for cell in &enclosure.cells {
            self.vectors.push(((cell.min + cell.max) * 0.5).extend(0.0));
            self.vectors.push(((cell.max - cell.min) * 0.5).extend(0.0));
            self.vectors.push(cell.radii);
        }
        for opening in &enclosure.openings {
            // One past the start of the shell behind it, or zero.
            let into = opening
                .into
                .and_then(|entity| places.get(&entity))
                .map_or(0, |place| place + 1);
            self.vectors.push(opening.center.extend(into as f32));
            for half in opening.half_extents {
                let length = half.length().max(1e-4);
                self.vectors.push((half / length).extend(length));
            }
            self.vectors
                .push(Vec4::new(opening.transmission, 0.0, 0.0, 0.0));
        }
    }
}

/// How many `vec4`s a shell takes up.
fn vectors_in(enclosure: &LightEnclosure) -> usize {
    4 + 3 * enclosure.cells.len() + 4 * enclosure.openings.len()
}

fn extract_light_enclosures(
    mut render_enclosures: ResMut<RenderLightEnclosures>,
    enclosures: Extract<Query<(Entity, &LightEnclosure, &GlobalTransform)>>,
    enclosed: Extract<Query<(Entity, &Enclosed)>>,
) {
    let render_enclosures = &mut *render_enclosures;
    render_enclosures.vectors.clear();
    render_enclosures.places.clear();

    // An opening can lead into a shell that comes later.
    let mut places = EntityHashMap::<u32>::default();
    let mut end = 0;
    for (entity, enclosure, _) in &enclosures {
        let length = vectors_in(enclosure);
        if end + length > MAX_ENCLOSURE_VECTORS {
            warn_once!("Too many light enclosures. Some lights will shine through walls.");
            continue;
        }
        places.insert(entity, end as u32);
        end += length;
    }
    for (entity, enclosure, transform) in &enclosures {
        if places.contains_key(&entity) {
            render_enclosures.push(enclosure, transform, &places);
        }
    }
    for (entity, enclosed) in &enclosed {
        if let Some(&place) = places.get(&enclosed.0) {
            render_enclosures.places.insert(entity.into(), place);
        }
    }
}

fn upload_light_enclosures(
    mut enclosures: ResMut<RenderLightEnclosures>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
) {
    // A binding can't be empty.
    if enclosures.vectors.is_empty() {
        enclosures.vectors.push(Vec4::ZERO);
    }
    enclosures
        .vectors
        .write_buffer(&render_device, &render_queue);
}
