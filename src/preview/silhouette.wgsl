#import bevy_pbr::mesh_view_bindings::view

struct Impression {
    edge: vec4<f32>,
    tear: vec4<f32>,
    owner: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> mark: Impression;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var ink: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var plate: texture_2d<f32>;

fn salt(cell: vec3<f32>) -> f32 {
    var p = fract(cell * vec3<f32>(0.1031, 0.0973, 0.1099));
    p += dot(p, p.zxy + 33.33);
    return fract((p.x + p.z) * p.y);
}

// A small broken band advances through the metal. The torn cells are fixed to
// this station, including on wings that tumble through the front of the tear.
// Colour, velocity and depth must all open exactly the same holes.
fn chipped(p: vec3<f32>, pixel: vec2<f32>) -> f32 {
    // At sprint speed a beak can cross the eye in a single frame. Open the
    // closest facets on the same ordered grid in the depth and colour passes.
    let reach = distance(view.world_position.xyz, p);
    if reach < 3.4 {
        let scale = max(view.viewport.z / 320.0, 1.0);
        let cell = vec2<u32>(pixel / scale) & vec2<u32>(3u);
        let order = array<u32,16>(0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5);
        let rank = f32(order[cell.y * 4u + cell.x]) + 0.5;
        if 16.0 * smoothstep(1.35, 3.4, reach) < rank { discard; }
    }
    if mark.tear.w == 0.0 { return 0.0; }
    let delta = p - mark.tear.xyz;
    if mark.tear.w < 0.0 {
        if length(delta) < -mark.tear.w { discard; }
        return 0.0;
    }
    let d = length(delta * vec3<f32>(1.0, 0.94, 1.13)) - mark.tear.w;
    if d < -0.44 { discard; }
    if d > 0.51 { return 0.0; }
    let cut = vec3<f32>(delta.x + 0.38 * delta.z, delta.y - 0.31 * delta.x, delta.z + 0.23 * delta.y);
    let coarse = salt(floor(cut * vec3<f32>(3.7, 4.5, 5.2)));
    let fine = salt(floor(cut * 14.0));
    let lip = d + (coarse - 0.5) * 0.64 + (fine - 0.5) * 0.15;
    if lip < 0.0 { discard; }
    return (1.0 - smoothstep(0.0, 0.09, lip)) * (0.25 + 0.75 * coarse);
}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io
#ifdef MOTION_VECTOR_PREPASS
#import bevy_pbr::pbr_prepass_functions::calculate_motion_vector
#endif

#ifdef PREPASS_FRAGMENT
@fragment
fn fragment(in: prepass_io::VertexOutput) -> prepass_io::FragmentOutput {
    _ = chipped(in.world_position.xyz, in.position.xy);
    var out: prepass_io::FragmentOutput;
#ifdef MOTION_VECTOR_PREPASS
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
#endif
#ifdef NORMAL_PREPASS
    out.normal = vec4<f32>(in.world_normal * 0.5 + vec3<f32>(0.5), 1.0);
#endif
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif
    return out;
}
#else
@fragment
fn fragment(in: prepass_io::VertexOutput) {
    _ = chipped(in.world_position.xyz, in.position.xy);
}
#endif
#else
#import bevy_pbr::forward_io::VertexOutput

fn pigment(i: i32) -> vec3<f32> {
    return textureLoad(ink, vec2<i32>(i, 0), 0).rgb;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let edge_zoom = fwidth(in.uv_b.x);
    let index = i32(in.uv.x * f32(textureDimensions(plate).x));
    let base = textureLoad(plate, vec2<i32>(index, 0), 0).rgb;
    let lip = chipped(in.world_position.xyz, in.position.xy);
    // A held shell can be chipped by a point-blank pass before it bursts.
    // Keep only its surviving, depth-tested fragments in the cut. Unowned
    // scrap still resolves to 1 after the casting actually breaks.
    let owner = max(mark.owner.x, 1.0);
    if mark.tear.w > 0.0 {
        // Expose worn iron and a sliver of paper along the surviving edge.
        let fibre = mix(pigment(5), pigment(11), 0.32);
        return vec4<f32>(mix(base, fibre, 0.78 * lip), owner);
    }
    // This opaque pass runs after depth testing. Scraps, sleeping actors,
    // scenery and discarded pixels never carry the live marker.
    if mark.edge.x <= 0.0 || in.uv_b.y <= 0.0 || index > 5 {
        return vec4<f32>(base, owner);
    }

    // Work in the existing face, inside the actual contour. The adjacent face
    // turns away at a silhouette. Internal, camera-facing folds lose the line.
    let toward = normalize(view.world_position.xyz - in.world_position.xyz);
    let front = smoothstep(-0.02, 0.30, dot(toward, in.world_normal));
    let back = 1.0 - smoothstep(0.08, 0.48, dot(toward, in.world_tangent.xyz));
    let tell = mark.edge.y;
    let hurt = mark.edge.z;
    // Keep the edge readable at middle range; cap its physical width so the
    // whole side of a distant primary can never turn cream.
    let width = clamp(edge_zoom * (1.35 + 0.58 * tell), 0.037, 0.094);
    let feather = clamp(edge_zoom * 0.54, 0.003, 0.045);
    let line = (1.0 - smoothstep(width - feather, width + feather, in.uv_b.x))
        * front * back * in.uv_b.y * mark.edge.x;
    let iron = mix(pigment(5), pigment(11), 0.20 + 0.25 * mark.edge.w);
    let hot = mix(pigment(6), pigment(11), 0.34);
    let edge_ink = mix(mix(iron, hot, tell), pigment(9), hurt * 0.72);
    return vec4<f32>(mix(base, edge_ink, line), owner);
}
#endif
