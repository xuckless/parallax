// Ported from gfx-rs/wgpu examples/features/src/shadow/shader.wgsl (vs_bake, vs_main, fetch_shadow, fs_main) and
// examples/features/src/skybox/shader.wgsl (vs_sky, fs_sky) @ c1581b33f57e9fa48a2fa9dcaa2f7d367abd4951 (v31.0.1).
// Copyright (c) 2025 The gfx-rs developers. MIT OR Apache-2.0, used under Apache-2.0; see NOTICE and
// third_party/wgpu/PORTED.md.
// Modified for parallax-3d: one directional light with one shadow map, read at nine points; base-colour textures, alpha
// and normals under any transform; float vertices; the sky's direction from one matrix; and the shader encodes sRGB where
// the target's format does not.

struct Globals {
    view_proj: mat4x4<f32>,
    // from the world to the light's shadow map
    light_proj: mat4x4<f32>,
    // from the screen to a direction in the world
    sky: mat4x4<f32>,
    // where the light comes from
    light_from: vec4<f32>,
    light_color: vec4<f32>,
    ambient: vec4<f32>,
    // 1 where the shader encodes sRGB, 1 with a shadow map, its pixel's size
    switches: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var t_shadow: texture_depth_2d;
@group(0) @binding(2) var s_shadow: sampler_comparison;
@group(0) @binding(3) var t_sky: texture_cube<f32>;
@group(0) @binding(4) var s_sky: sampler;

struct Entity {
    world: mat4x4<f32>,
    // the inverse of `world`, transposed
    normals: mat4x4<f32>,
    color: vec4<f32>,
    // the least alpha that shows
    cutoff: vec4<f32>,
};

@group(1) @binding(0) var<uniform> entity: Entity;

@group(2) @binding(0) var t_color: texture_2d<f32>;
@group(2) @binding(1) var s_color: sampler;

struct BakeOutput {
    @builtin(position) proj_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_bake(@location(0) position: vec3<f32>, @location(2) uv: vec2<f32>) -> BakeOutput {
    var result: BakeOutput;
    result.proj_position = globals.light_proj * entity.world * vec4<f32>(position, 1.0);
    result.uv = uv;
    return result;
}

// Holes in a masked material let the light through.
@fragment
fn fs_bake(vertex: BakeOutput) {
    if (entity.color.a * textureSample(t_color, s_color, vertex.uv).a < entity.cutoff.x) {
        discard;
    }
}

struct VertexOutput {
    @builtin(position) proj_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_position: vec4<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
) -> VertexOutput {
    let world_pos = entity.world * vec4<f32>(position, 1.0);
    var result: VertexOutput;
    result.world_normal = (entity.normals * vec4<f32>(normal, 0.0)).xyz;
    result.world_position = world_pos;
    result.proj_position = globals.view_proj * world_pos;
    result.uv = uv;
    return result;
}

fn fetch_shadow(homogeneous_coords: vec4<f32>) -> f32 {
    if (globals.switches.y == 0.0) {
        return 1.0;
    }
    // compensate for the Y-flip difference between the NDC and texture coordinates
    let flip_correction = vec2<f32>(0.5, -0.5);
    // compute texture coordinates for shadow lookup
    let light_local = homogeneous_coords.xy * flip_correction + vec2<f32>(0.5, 0.5);
    // do the lookup, using HW PCF and comparison, at nine points for a soft edge
    var lit = 0.0;
    for (var x = -1; x <= 1; x += 1) {
        for (var y = -1; y <= 1; y += 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * globals.switches.z;
            lit += textureSampleCompareLevel(t_shadow, s_shadow, light_local + offset, homogeneous_coords.z);
        }
    }
    return lit / 9.0;
}

fn encoded(color: vec3<f32>) -> vec3<f32> {
    if (globals.switches.x == 0.0) {
        return color;
    }
    let c = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_main(vertex: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = entity.color * textureSample(t_color, s_color, vertex.uv);
    if (color.a < entity.cutoff.x) {
        discard;
    }
    // The back of a double sided triangle faces the other way.
    let normal = normalize(select(-vertex.world_normal, vertex.world_normal, front));
    // project into the light space
    let shadow = fetch_shadow(globals.light_proj * vertex.world_position);
    // compute Lambertian diffuse term
    let diffuse = max(0.0, dot(normal, globals.light_from.xyz));
    // add light contribution
    let light = globals.ambient.xyz + shadow * diffuse * globals.light_color.xyz;
    // multiply the light by material color
    return vec4<f32>(encoded(light * color.rgb), color.a);
}

// Browsers only (scene.rs, `Copy`): the finished picture, pixel for pixel, into the canvas.
@group(0) @binding(5) var t_picture: texture_2d<f32>;

@vertex
fn vs_copy(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(index / 2u) * 4.0 - 1.0, f32(index & 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_copy(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(t_picture, vec2<i32>(at.xy), 0);
}

struct SkyOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec3<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vertex_index: u32) -> SkyOutput {
    // hacky way to draw a large triangle
    let tmp1 = i32(vertex_index) / 2;
    let tmp2 = i32(vertex_index) & 1;
    let pos = vec4<f32>(
        f32(tmp1) * 4.0 - 1.0,
        f32(tmp2) * 4.0 - 1.0,
        1.0,
        1.0
    );
    var result: SkyOutput;
    result.uv = (globals.sky * pos).xyz;
    result.position = pos;
    return result;
}

@fragment
fn fs_sky(vertex: SkyOutput) -> @location(0) vec4<f32> {
    // A cube map is seen from inside, so its x runs the other way (glTF's and wgpu's worlds are right handed).
    let direction = vertex.uv * vec3<f32>(1.0, 1.0, -1.0);
    return vec4<f32>(encoded(textureSample(t_sky, s_sky, direction).rgb), 1.0);
}
