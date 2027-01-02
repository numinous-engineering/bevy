// Keeps lights and light probes inside the shell of a room. See
// `light_enclosure.rs` for how the shells are laid out.

@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
import package::render::mesh_view_bindings::{clustered_lights, light_enclosures};
@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
import package::render::mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;

@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3) {
/// The first row of the shell that is named in the flags of a light or a light
/// probe. Only for flags with something in their upper half.
fn place_of(flags: u32) -> u32 {
    return (flags >> 16u) - 1u;
}

fn to_enclosure(place: u32, world_position: vec3<f32>) -> vec3<f32> {
    let p = vec4<f32>(world_position, 1.0);
    return vec3<f32>(
        dot(light_enclosures[place], p),
        dot(light_enclosures[place + 1u], p),
        dot(light_enclosures[place + 2u], p),
    );
}

/// How far inside the shell a surface is, in meters along the ground to the
/// nearest wall. Negative outside.
fn depth_in_enclosure(place: u32, world_position: vec3<f32>, N: vec3<f32>) -> f32 {
    let header = light_enclosures[place + 3u];
    let p = to_enclosure(place, world_position + N * header.w);
    let first_opening = place + 4u + 3u * u32(header.x);
    var depth = -1.0;
    for (var cell = place + 4u; cell < first_opening; cell += 3u) {
        let at = p - light_enclosures[cell].xyz;
        let half_size = light_enclosures[cell + 1u].xyz;
        if (abs(at.y) > half_size.y) {
            continue;
        }
        // An upright box, seen from above. Beyond the middle of an arc at one of
        // its corners, the arc is nearer than the sides.
        let radii = light_enclosures[cell + 2u];
        let x = vec4(-at.x, at.x, -at.x, at.x) - half_size.x + radii;
        let z = vec4(-at.z, -at.z, at.z, at.z) - half_size.z + radii;
        let sides = half_size.xz - abs(at.xz);
        let arcs = select(vec4(min(sides.x, sides.y)), radii - sqrt(x * x + z * z),
            (x > vec4(0.0)) & (z > vec4(0.0)));
        depth = max(depth, min(min(arcs.x, arcs.y), min(arcs.z, arcs.w)));
    }

    // A pane may sit a little to either side of the edge of the cells. Beside it,
    // as on the bars of a window, it says what is outside. An opening that lies
    // flat says nothing about the walls.
    if (abs(depth) < 0.25 * header.w) {
        let surface = to_enclosure(place, world_position);
        let end = first_opening + 4u * u32(header.y);
        for (var opening = first_opening; opening < end; opening += 4u) {
            let at = surface - light_enclosures[opening].xyz;
            let u = light_enclosures[opening + 1u];
            let v = light_enclosures[opening + 2u];
            let beyond = abs(vec2(dot(at, u.xyz), dot(at, v.xyz))) - vec2(u.w, v.w);
            let normal = cross(u.xyz, v.xyz);
            let out = dot(at, normal);
            if (abs(normal.y) < 0.5
                    && max(max(beyond.x, beyond.y), abs(out)) < 0.5 * header.w) {
                return -out;
            }
        }
    }
    return depth;
}

/// The share of a light probe's weight that a surface gets, by the light
/// probe's flags.
fn enclosed_probe_weight(flags: u32, world_position: vec3<f32>, N: vec3<f32>) -> f32 {
    if ((flags >> 16u) == 0u) {
        return 1.0;
    }
    let place = place_of(flags);
    return saturate(
        depth_in_enclosure(place, world_position, N) / light_enclosures[place + 3u].z);
}

/// The share of a light's rays that the shell round it lets through to a
/// surface. A light with a shadow map is left to that.
fn enclosed_light_visibility(light_id: u32, world_position: vec3<f32>, N: vec3<f32>) -> f32 {
    let light = &clustered_lights.data[light_id];
    let flags = (*light).flags;
    if ((flags >> 16u) == 0u || (flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
        return 1.0;
    }
    // Most surfaces in a cluster are out of reach of most of its lights.
    let to_light = (*light).position_radius.xyz - world_position;
    if (dot(to_light, to_light) * (*light).color_inverse_square_range.w >= 1.0) {
        return 0.0;
    }
    let place = place_of(flags);
    if (depth_in_enclosure(place, world_position, N) > 0.0) {
        return 1.0;
    }

    // From outside, the light is seen through the openings only.
    let header = light_enclosures[place + 3u];
    let start = to_enclosure(place, (*light).position_radius.xyz);
    let ray = to_enclosure(place, world_position) - start;
    let first = place + 4u + 3u * u32(header.x);
    let end = first + 4u * u32(header.y);
    var visible = 0.0;
    for (var opening = first; opening < end; opening += 4u) {
        let center = light_enclosures[opening];
        let u = light_enclosures[opening + 1u];
        let v = light_enclosures[opening + 2u];
        let normal = cross(u.xyz, v.xyz);
        let across = dot(ray, normal);
        if (abs(across) < 1e-5) {
            continue;
        }
        let along = dot(center.xyz - start, normal) / across;
        if (along <= 0.0 || along >= 1.0) {
            continue;
        }
        let hit = start + ray * along - center.xyz;
        // How wide the light itself looks from the surface, in the plane of
        // the opening.
        let blur = max((*light).position_radius.w * (1.0 - along), 0.01);
        let inside = (vec2(u.w, v.w) - abs(vec2(dot(hit, u.xyz), dot(hit, v.xyz)))) / (2.0 * blur);
        let share = saturate(inside + 0.5);
        let through = light_enclosures[opening + 3u].x * share.x * share.y;
        // The walls of the room behind the opening stop the light again.
        if (through > 0.0 && (center.w == 0.0
                || depth_in_enclosure(u32(center.w) - 1u, world_position, N) > 0.0)) {
            visible += through;
        }
    }
    return min(visible, 1.0);
}
}

@if(!AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
fn enclosed_light_visibility(light_id: u32, world_position: vec3<f32>, N: vec3<f32>) -> f32 {
    return 1.0;
}
