#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct Plate {
    settings: vec4<f32>,
    ink: array<vec4<f32>,256>,
}
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> plate: Plate;

// Disperse one bit at a time. Never seed the screen with a frame number.
fn rank(pixel: vec2<u32>) -> f32 {
    let x = pixel.x ^ pixel.y;
    let y = pixel.y;
    let v = ((x & 1u)<<3u)|((y & 1u)<<2u)|(x & 2u)|((y & 2u)>>1u);
    return (f32(v)+0.5) / 16.0;
}

// A value can only step to its neighbour on the same ramp. Near black,
// transition to the common zero rather than lighting the darkest pixels.
fn pick(first: u32, length: u32, exposure: f32, threshold: f32) -> vec3<f32> {
    let code = min(length,u32(floor(exposure * f32(length) + threshold)));
    return plate.ink[select(first+code-1u,0u,code==0u)].rgb;
}
fn develop(linear: vec3<f32>, pixel: vec2<u32>) -> vec3<f32> {
    let c = clamp(linear,vec3<f32>(0.0),vec3<f32>(1.0));
    let rgb = select(c*12.92,1.055*pow(c,vec3<f32>(1.0/2.4))-0.055,c>vec3<f32>(0.0031308));
    let v=max(rgb.r,max(rgb.g,rgb.b));
    let h=rgb/max(0.001,v);
    let r=rank(pixel);
    // Screen chroma at a different phase to value. Smooth fog should
    // change the coverage of the coloured plate, never draw a hard seam.
    let tooth=rank(vec2<u32>(pixel.y+1u,pixel.x+2u))-0.5;
    let tint=1.0-min(h.r,min(h.g,h.b));
    if tint<0.098+0.145*tooth || v<0.042 {return pick(1u,47u,v,r);}
    if rgb.b>=rgb.r || rgb.g>rgb.r {
        if h.g>0.91 && h.r<0.86 {return pick(104u,16u,v,r);}
        if h.r<0.737+tooth*0.094 {return pick(80u,24u,v,r);}
        return pick(48u,32u,v,r);
    }
    if rgb.g<rgb.b {return pick(120u,24u,v,r);}
    if h.g<0.3+tooth*0.12 {return pick(144u,24u,v,r);}
    if h.g<0.50 && h.b<0.32 {return pick(168u,20u,v,r);}
    if h.g<0.69 && h.b>0.35 {return pick(188u,16u,v,r);}
    if h.b<0.45 {return pick(204u,16u,v,r);}
    if h.b<0.756+tooth*0.11 {return pick(220u,16u,v,r);}
    return pick(236u,20u,v,r);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let p=vec2<u32>(in.position.xy);
    let frame=textureLoad(source,vec2<i32>(p),0);
    return vec4<f32>(develop(frame.rgb,p),frame.a);
}
