// Ported from gfx-rs/wgpu examples/features/src/shadow/shader.wgsl @ 10239959d28d4283d89fd2fb0b04475881ba3f4f (v30.0.0).
// Copyright (c) 2025 The gfx-rs developers. MIT OR Apache-2.0, used under Apache-2.0; see NOTICE and
// third_party/wgpu/PORTED.md.
// Modified for parallax-3d: one uniform block (globals, the entity and two lights) instead of three bindings, and no
// shadow map, so fs_main is the Lambert loop of shadow's fs_main without its fetch_shadow term.

struct Light {
    pos: vec4<f32>,
    color: vec4<f32>,
};

struct Uniforms {
    view_proj: mat4x4<f32>,
    world: mat4x4<f32>,
    color: vec4<f32>,
    lights: array<Light, 2>,
};

@group(0)
@binding(0)
var<uniform> u: Uniforms;

struct VertexOutput {
    @builtin(position) proj_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_position: vec4<f32>
};

@vertex
fn vs_main(
    @location(0) position: vec4<i32>,
    @location(1) normal: vec4<i32>,
) -> VertexOutput {
    let w = u.world;
    let world_pos = u.world * vec4<f32>(position);
    var result: VertexOutput;
    result.world_normal = mat3x3<f32>(w[0].xyz, w[1].xyz, w[2].xyz) * vec3<f32>(normal.xyz);
    result.world_position = world_pos;
    result.proj_position = u.view_proj * world_pos;
    return result;
}

const c_ambient: vec3<f32> = vec3<f32>(0.05, 0.05, 0.05);

@fragment
fn fs_main(vertex: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(vertex.world_normal);
    // accumulate color
    var color: vec3<f32> = c_ambient;
    for(var i = 0u; i < 2u; i += 1u) {
        let light = u.lights[i];
        // compute Lambertian diffuse term
        let light_dir = normalize(light.pos.xyz - vertex.world_position.xyz);
        let diffuse = max(0.0, dot(normal, light_dir));
        // add light contribution
        color += diffuse * light.color.xyz;
    }
    // multiply the light by material color
    return vec4<f32>(color, 1.0) * u.color;
}
