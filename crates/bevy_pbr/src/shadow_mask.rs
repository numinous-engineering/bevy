//! Directional shadow masks: what a pass of the application's own, such as one that traces rays from the depth prepass,
//! found out about one directional light's shadows for each pixel of a view.
//!
//! Bevy only reads the mask. A camera with [`DirectionalShadowMask`] binds the texture that the pass inserts on the
//! render-world view as [`ViewDirectionalShadowMask`], and the light named by [`DirectionalShadowMaskLight`] combines it
//! with its shadow maps on the view's opaque surfaces. Blended surfaces, the volumetric fog and views without a mask keep
//! the maps alone.
//!
//! A mask's texture covers the part of the view that its main pass draws, `main_pass_viewport`, and starts at that part's
//! top left corner. Its two first channels say, for each pixel:
//!
//! - red: the share of the light that is blocked, 0 to 1. The light takes the darker of this and its shadow maps, never
//!   both, so a caster that is in both casts one shadow.
//! - green: what the shadow maps still have to say. At 0 they count as they do without a mask. Above 0 they count only for
//!   what is more than that many metres towards the light: the pixel is in the penumbra of something nearer, which the
//!   mask knows better. Below 0 the pixel is just outside such an edge, where the maps' blur would darken it, and they
//!   count only where they are almost fully dark, which is another caster's shadow.
//!
//! A texture of zeros is the same as no mask. It is what is bound until there is one, so a pass can come and go without
//! another shader for any surface.

use bevy_app::{App, Plugin};
use bevy_ecs::{component::Component, reflect::ReflectComponent, resource::Resource};
use bevy_reflect::{std_traits::ReflectDefault, Reflect};
use bevy_render::{
    extract_component::{ExtractComponent, ExtractComponentPlugin},
    render_resource::TextureView,
    sync_world::MainEntity,
    RenderApp,
};

/// Registers [`DirectionalShadowMask`] and extracts it.
pub struct DirectionalShadowMaskPlugin;

impl Plugin for DirectionalShadowMaskPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<DirectionalShadowMask>::default());
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.init_resource::<DirectionalShadowMaskLight>();
        }
    }
}

/// Add to a camera whose opaque surfaces are to read a directional shadow mask.
#[derive(Component, Clone, Copy, Debug, Default, Reflect, ExtractComponent)]
#[reflect(Component, Default, Clone)]
#[require(bevy_core_pipeline::prepass::DepthPrepass)]
#[extract_app(RenderApp)]
pub struct DirectionalShadowMask;

/// The mask of a render-world view, which the pass that writes it inserts before the view's bind groups are made.
#[derive(Component, Clone)]
pub struct ViewDirectionalShadowMask(pub TextureView);

/// The directional light the masks are about, in the render world.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirectionalShadowMaskLight(pub Option<MainEntity>);
