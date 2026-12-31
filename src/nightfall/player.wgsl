// The camera carries two materials. Coordinates are millimetres on each
// plate, so a mark follows a moving part even on a held impact frame.
#import bevy_pbr::forward_io::VertexOutput

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> pulse: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var ink: texture_2d<f32>;

fn pigment(i: i32) -> vec3<f32> {
    return textureLoad(ink, vec2<i32>(i,0), 0).rgb;
}

// A caught bolt sends out a ring from the moon. A missed guard only lights
// the two rails of the feather. Leave the engraving and black cuts intact.
fn kite(base:vec3<f32>,i:i32,p:vec2<f32>)->vec3<f32> {
    let hit = pulse.x;
    let lift = max(pulse.y, 0.6*pulse.z);
    if i == 6 && hit > 0.52 {return pigment(9);}
    if i == 13 {
        let stitch = abs(p.x) - 0.64*p.y + floor(46.0*lift);
        let notch = fract(stitch/28.0)*28.0;
        var enamel = base;
        if lift>0.04 && (notch<3.7 || (notch>7.5 && notch<10.0)) {
            enamel = mix(base,pigment(12),0.89*lift);
        }
        let d = length(p-vec2<f32>(0.0,52.0));
        let crest = abs(d-(18.0+153.0*(1.0-hit)));
        if hit>0.05 && crest<12.5 {
            return mix(enamel,select(pigment(6),pigment(9),crest<4.2),min(1.0,1.7*hit));
        }
        return enamel;
    }
    if i == 5 || i == 11 {
        return mix(base,pigment(9),max(0.52*lift,hit));
    }
    return base;
}

// Recoil carries a short double reflection from the muzzle to the hammer.
// The fluted cylinder keeps its brass. The sight and dark bore never light.
fn bluing(base:vec3<f32>,i:i32,p:vec2<f32>)->vec3<f32> {
    let shot = pulse.x;
    let dash = pulse.y;
    let bruise = pulse.z;
    let iron = (i>=2 && i<=5) || i==10;
    let brass = i>=14 && i<=16;
    if !iron && !brass {return base;}
    let s = p.x-0.58*p.y;
    var metal = base;
    if dash>0.0 && iron {
        let bar = fract((s+floor(125.0*dash))/86.0);
        if bar<0.105 || (bar>0.21 && bar<0.25) {
            metal=mix(base,pigment(5),dash*0.52);
        }
    }
    if shot>0.0 {
        let front = s+239.0-(1.0-shot)*378.0;
        let width = min(abs(front), 1.8*abs(front+28.0));
        if width<12.0 {
            let shine = select(pigment(16),pigment(9),brass || width<4.5);
            metal=mix(metal,shine,0.82*min(1.0,shot*1.9));
        } else if brass {
            metal=mix(metal,pigment(8),shot*0.23);
        }
    }
    if i==5 || i==10 {metal=mix(metal,pigment(6),bruise*0.72);}
    return metal;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let i=i32(in.uv.x*f32(textureDimensions(ink).x));
    let base=pigment(i);
    if pulse.w>0.5 {
        return vec4<f32>(kite(base,i,in.uv_b),1.0);
    }
    return vec4<f32>(bluing(base,i,in.uv_b),1.0);
}
