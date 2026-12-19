//! Occlusion culling utility functions.

fn get_aabb_size_in_pixels(aabb: vec4<f32>, depth_pyramid: texture_2d<f32>) -> vec2<f32> {
    let depth_pyramid_size_mip_0 = vec2<f32>(textureDimensions(depth_pyramid, 0));
    let aabb_width_pixels = (aabb.z - aabb.x) * depth_pyramid_size_mip_0.x;
    let aabb_height_pixels = (aabb.w - aabb.y) * depth_pyramid_size_mip_0.y;
    return vec2(aabb_width_pixels, aabb_height_pixels);
}

fn get_occluder_depth(
    aabb: vec4<f32>,
    aabb_pixel_size: vec2<f32>,
    depth_pyramid: texture_2d<f32>
) -> f32 {
    let aabb_width_pixels = aabb_pixel_size.x;
    let aabb_height_pixels = aabb_pixel_size.y;

    let max_level = i32(textureNumLevels(depth_pyramid)) - 1;
    let depth_level = clamp(
        i32(ceil(log2(max(aabb_width_pixels, aabb_height_pixels)))), 0, max_level); // TODO: Naga doesn't like this being a u32
    let depth_pyramid_size = vec2<f32>(textureDimensions(depth_pyramid, depth_level));
    let max_texel = vec2<u32>(depth_pyramid_size) - vec2(1u);
    // The box spans at most two texels on each axis at this level. Stop at the
    // texel its far corner is in, so no tap leaves the box or the pyramid.
    let top_left = min(vec2<u32>(aabb.xy * depth_pyramid_size), max_texel);
    let bottom_right = clamp(
        vec2<u32>(aabb.zw * depth_pyramid_size), top_left, min(top_left + vec2(1u), max_texel));

    let depth_quad_a = textureLoad(depth_pyramid, top_left, depth_level).x;
    let depth_quad_b = textureLoad(depth_pyramid, vec2(bottom_right.x, top_left.y), depth_level).x;
    let depth_quad_c = textureLoad(depth_pyramid, vec2(top_left.x, bottom_right.y), depth_level).x;
    let depth_quad_d = textureLoad(depth_pyramid, bottom_right, depth_level).x;
    return min(min(depth_quad_a, depth_quad_b), min(depth_quad_c, depth_quad_d));
}
