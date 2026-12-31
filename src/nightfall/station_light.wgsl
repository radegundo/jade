#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings as view_bindings

struct Exposure {
    bounds: vec4<f32>,
    eye: vec4<f32>,
    muzzle: vec4<f32>,
    bolt: vec4<f32>,
    reply: vec4<f32>,
    steam: vec4<f32>,
    moon: vec4<f32>,
    wind: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> light: Exposure;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var ink: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var field: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var field_sampler: sampler;
struct Stock {
    ramp: array<vec4<f32>, 8>,
    coarse: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> stock: Stock;

// Use the very same square as the last pass. Subsampling a two-pixel
// dither at strides of four or eight would lose rows from the pattern.
fn screen_rank(frag: vec2<f32>) -> f32 {
    let height = u32(view_bindings::view.viewport.w);
    let stride=select(2u,max(1u,(height+90u)/180u),stock.coarse.x>0.0);
    let b = vec2<u32>(frag)/stride;
    let u = (b.x ^ b.y) & 3u;
    let v = b.y & 3u;
    let r = ((u & 1u) << 3u) | ((v & 1u) << 2u) | (u & 2u) | (v >> 1u);
    return (f32(r)+0.5) * 0.0625;
}

// Screen the combined lights once, after contact shadows and distance fog.
// A second plate carries red enamel and broken reflections on the wet stone.
fn overprint(rgb: vec3<f32>, pixel: vec2<f32>, heat: f32, tooth: f32) -> vec3<f32> {
    let rank = screen_rank(pixel);
    let luma = dot(rgb,vec3<f32>(0.213,0.715,0.072));
    let value = log2(1.0+max(0.0,luma)*103.0);
    let weight=select(0.82,0.28,stock.coarse.x>0.0);
    let cold = i32(clamp(floor(value+0.5+(rank-0.5)*weight),0.0,4.0));
    let spill = max(0.0,rgb.r-rgb.b*1.14);
    let warmth = heat + spill*select(2.7,1.15,stock.coarse.x>0.0) + (tooth-0.5)*0.49;
    let hot = i32(clamp(floor(0.13+value*0.20+1.66*heat+rank),1.0,3.0));
    let index = select(cold, 4+hot, warmth > 0.27+0.46*rank);
    return stock.ramp[index].rgb;
}

fn colour(i: i32) -> vec3<f32> {
    return textureLoad(ink, vec2<i32>(i,0), 0).rgb;
}

// A deterministic tile stamp. All marks use world coordinates so a camera
// turn reveals a new part of the same slab, never a new noise pattern.
fn grit(cell: vec2<f32>) -> f32 {
    var p = fract(vec3<f32>(cell.xyx)*vec3<f32>(0.1031,0.1030,0.0973));
    p += dot(p,p.yzx+33.33);
    return fract((p.x+p.y)*p.z);
}
fn pool(p: vec3<f32>, lamp: vec4<f32>, radius: f32) -> f32 {
    let v = (p-lamp.xyz)/radius;
    let t = max(0.0,1.0-dot(v,v));
    return t*t*lamp.w;
}

// Use one sky direction on the disc and the sky behind it. The two
// smoke banks move at different heights, with a much finer, broken edge.
// Quantize the brush coordinates so a camera turn reveals the same marks.
fn wash_at(q: vec2<f32>) -> f32 {
    let c = floor(q);
    let s = fract(q);
    let t = s*s*(3.0-2.0*s);
    let lo = mix(grit(c),grit(c+vec2<f32>(1.0,0.0)),t.x);
    let hi = mix(grit(c+vec2<f32>(0.0,1.0)),grit(c+vec2<f32>(1.0)),t.x);
    return mix(lo,hi,t.y);
}
fn smoke(ray: vec3<f32>, clock: f32) -> vec2<f32> {
    let east = dot(ray.xy,vec2<f32>(0.39,-1.0));
    let brush = floor(vec2<f32>(east*352.0, ray.z*313.0));
    let drift = clock * 0.011;
    let a = vec2<f32>(brush.x/352.0 - drift, brush.y/313.0);
    let b = vec2<f32>(a.x-drift*0.52, a.y);
    let crown = wash_at(a*vec2<f32>(4.5,23.0)+vec2<f32>(23.7,7.3));
    let ribbon = wash_at(b*vec2<f32>(9.0,74.0)+vec2<f32>(4.7,13.7));
    let dry = grit(floor(vec2<f32>(b.x*47.0,b.y*313.0)));
    let cloud = 0.53*crown + 0.36*ribbon + 0.11*dry;
    let under = floor(3.0*smoothstep(0.42,0.74,cloud)+0.3)*0.33333;
    let edge = select(0.0,1.0,cloud > 0.475 && cloud < 0.53 && ribbon > 0.58);
    return vec2<f32>(under, edge);
}
fn skyline(p: vec3<f32>, i: i32, base: vec3<f32>) -> vec3<f32> {
    let v = normalize(p-light.eye.xyz);
    let lamp = light.moon.xyz-light.eye.xyz;
    let u = normalize(lamp);
    let distance = length(v-u)*length(lamp)/light.moon.w;
    let halo = max(0.0,1.0-distance*0.405);
    let fog = 1.0-smoothstep(0.015,0.43,v.z);
    let sky = colour(4);
    let dusk = colour(1);
    let ruby = colour(6);
    let wash = vec3<f32>(0.62,0.75,1.06);
    let bank = smoke(v,light.wind.x);
    let scuff = grit(floor(vec2<f32>((v.x-v.y)*43.0, v.z*306.0)));
    // Wide, cold banks behind the silhouette, with a warmer rim at the disc.
    if stock.coarse.x>0.0 {
        if i==4 {
            let f=clamp(1.0-smoothstep(-0.02,0.54,v.z+0.076*bank.x),0.0,1.0);
            let band=floor(5.0*f+0.01*scuff)*0.20;
            return mix(dusk*wash,sky*vec3<f32>(0.62,0.83,1.27),band)
                  +ruby*(0.076*halo*halo+0.008*bank.y);
        }
        if i==6 {return base*(1.09-0.17*step(0.36,bank.x));}
        let veil=smoothstep(82.0,236.0,length(p-light.eye.xyz));
        return mix(base*wash,sky*vec3<f32>(0.48,0.63,0.94),veil*(0.35+0.47*fog));
    }
    if i == 4 {
        let grad = floor(fog*20.0+scuff*0.6)/20.0;
        var cloud = mix(dusk*wash,sky*vec3<f32>(0.74,0.71,0.83),grad);
        cloud += ruby*(halo*halo*0.42+0.016*fog);
        cloud *= 0.96-0.46*bank.x-0.036*scuff;
        cloud += (0.009+0.046*halo)*ruby*bank.y;
        return cloud;
    }
    if i == 6 {
        let flecks = grit(floor(p.yz*0.86));
        return base*(1.13-0.17*distance-0.046*flecks-0.46*bank.x+0.063*bank.y);
    }
    if i == 0 {return base;}
    let far = smoothstep(80.0,265.0,length(p-light.eye.xyz));
    return base*wash*(0.78+0.16*far)+far*fog*(dusk*0.47+halo*ruby*0.034);
}

// One stencil cut across seven rows, read from the approach to the train.
// Each bit is a chip of white paint. The bevel never covers a platform edge.
fn board(g: vec2<f32>) -> bool {
    if any(g < vec2<f32>(0.0)) || g.x >= 29.0 || g.y >= 7.0 { return false; }
    let rows = array<u32,7>(0x0f3ce38fu,0x11451451u,0x11451451u,0x113df44fu,
                            0x11151451u,0x11251451u,0x0f45138fu);
    return ((rows[u32(g.y)] >> u32(g.x)) & 1u) != 0u;
}

fn platform(p: vec3<f32>, c: vec3<f32>, fleck: f32, joint: f32) -> vec3<f32> {
    let at = light.wind.yz - p.xy;
    let offset = abs(at.y);
    // Keep the crossing disc and its painted boundary entirely unobstructed.
    if at.x < 4.12 || at.x > 22.0 || offset > 3.2 || abs(p.z)>0.08 { return c; }
    let paper = colour(9);
    let red = colour(12);
    let t = light.wind.w - 1.0;
    let shade = (0.66 + 0.31*fleck)*(1.0 - 0.49*joint);
    let grain = smoothstep(0.03,0.11,fleck);
    let slot = floor((at.x-4.12) / 2.45);
    let inner = fract((at.x-4.12) / 2.45);
    let pulse = 1.0 - smoothstep(0.0,1.35,abs(fract((slot+t*5.0)/8.0)*8.0-4.0));
    // The pair of lamps walks toward the door. A still pair remains in calm mode.
    if offset > 2.76 && offset < 3.03 && inner < 0.78 {
        return mix(c,mix(red*0.52,paper,pulse)*shade,grain);
    }
    let cell = vec2<f32>(14.5+at.y/0.165, (at.x-5.48)/0.88);
    if board(cell) { return mix(c,paper*shade,grain*0.78); }
    if board(cell-vec2<f32>(0.31,0.18)) { return c*0.37; }
    if at.x > 12.3 && offset < 2.5 {
        let cut = fract((at.x - 0.68*offset)/3.18);
        let edge = smoothstep(12.3,14.4,at.x)*(1.0-smoothstep(19.2,22.0,at.x));
        if cut < 0.18 {return mix(c,mix(red,paper,0.31+0.69*pulse)*shade,edge*grain);}
    }
    return c;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let i = i32(in.uv.x * f32(textureDimensions(ink).x));
    let base = colour(i);
    if light.eye.w < 0.5 {
        return vec4<f32>(base,1.0);
    }
    let p = in.world_position.xyz;
    if light.moon.w > 0.0 {
        return vec4<f32>(skyline(p,i,base),1.0);
    }
    let n = abs(in.world_normal);
    let horizontal = n.z > 0.77;
    let ground = horizontal && p.z < light.eye.z - 0.6;
    let delta = p-light.eye.xyz;
    let range = max(0.1,length(delta));
    let direction = delta / range;
    let uv = (p.xy-light.bounds.xy)*light.bounds.zw;
    let baked = textureSampleLevel(field,field_sampler,uv,0.0);
    let night = colour(1);
    let pigment = colour(12);
    let paper = colour(7);

    // Glass and the hard silhouette ink never receive mortar or grime.
    if i == 7 || i == 8 || i == 9 {
        let glass=i==7 && stock.coarse.x>0.0;
        let dim = smoothstep(25.0,86.0,range);
        let lamp = mix(base,vec3<f32>(0.50,0.41,0.28),dim*0.68);
        return vec4<f32>(select(base,lamp,glass),1.0);
    }

    // Broad staggered paving and narrower courses on the piers. The bevel
    // stays on the moon-facing edge and tapers away before it can shimmer.
    let vertical = vec2<f32>(select(p.x,p.y,n.x > n.y), p.z);
    let st = select(vertical,p.xy,horizontal);
    let unit = select(vec2<f32>(3.2,1.5),vec2<f32>(4.5,2.25),horizontal);
    var tile = st / unit;
    tile.x += 0.5*fract(floor(tile.y)*0.5)*2.0;
    let cell = floor(tile);
    let salt = grit(cell);
    let ab = fract(tile)*unit;
    let cd = unit-ab;
    let joint = min(min(ab.x,ab.y),min(cd.x,cd.y));
    let px = floor(st*9.0);
    let fleck = grit(px);
    let rough = grit(floor(st*2.7));
    let fade = (1.0-smoothstep(10.0,32.0,range))*smoothstep(0.06,0.23,abs(dot(in.world_normal,direction)));
    let stone = i == 1 || i == 2 || i == 3 || i == 10;
    let coarse=stock.coarse.x>0.0;
    let relief = select(0.0,fade,stone);
    let lip = select(0.0,1.0,min(cd.x,cd.y) < 0.105 && joint > 0.046);
    let groove = 1.0-smoothstep(0.018,0.066,joint);
    let grain = (fleck-0.5)*0.29+(rough-0.5)*0.15;
    let block = (salt-0.5)*0.32;
    let tooth = select(grain,grain*0.16,coarse);
    let surface = 1.0 + (block + tooth + 0.28*lip - groove*0.68)*relief;
    let step = floor((0.42 + 0.28*n.y + 0.14*n.z)*12.0)/12.0;
    let outside = 1.0-smoothstep(2.0,10.0,max(0.0,p.z));
    let contact = 1.0-baked.r*select(0.34*outside,0.76,ground);
    let shade = select(1.0,1.0-0.71*baked.a,ground);
    let lamp = baked.g*outside;
    // A lamp marks the patch under its fixture. Outside that patch let
    // the puddle reflect the moon without tinting the whole concourse.
    let fill=select(0.0,smoothstep(0.55,0.89,lamp),coarse && ground);
    let enamel = baked.b*outside;
    let cool = vec3<f32>(0.69,0.83,1.14);
    let lightness = step*contact*shade;
    var c = base*cool*lightness*surface;
    c += (lamp*paper*base*1.04 + fill*vec3<f32>(0.013,0.011,0.009))*surface*contact;
    c += enamel*pigment*(base+vec3<f32>(0.019))*1.28;
    if i == 11 || i == 6 || i == 12 {
        c = base * (0.66 + 0.25*lamp + 0.09*fleck*fade);
    }

    // Broken moon and lamp reflections run across the wet stone. Gaps in
    // the enamel, below the glass and clear of the white platform stripe.
    var reflection = 0.0;
    if ground && stone {
        let glint = grit(floor(st*vec2<f32>(3.0,12.0)));
        let wet = smoothstep(0.25,0.79,rough*0.48+salt*0.52);
        let toward_moon = light.moon.xy-light.eye.xy;
        let streak = smoothstep(0.86,0.999,dot(direction.xy,toward_moon/max(0.001,length(toward_moon))));
        let shine = wet*glint*shade*contact*(1.0-groove)*fade;
        c += shine*(streak*pigment*0.155+lamp*paper*0.044);
        // Long, intermittent reflection, never a solid red path to a door.
        let skip = grit(floor(st*vec2<f32>(0.98,7.0)));
        let pool_edge = grit(floor(st*vec2<f32>(0.43,1.12)+vec2<f32>(rough,glint)*0.31));
        reflection = streak*streak*shade*contact*(1.0-groove)*fade*
            smoothstep(0.39,0.81,skip*0.41+glint*0.21+rough*0.16+pool_edge*0.22);
    }

    let flash = pool(p,light.muzzle,9.0);
    let red = pool(p,light.bolt,5.6);
    let white = pool(p,light.reply,6.8);
    let heat = pool(p,light.steam,7.8);
    let reflectance = (base+vec3<f32>(0.013))*surface;
    c += reflectance*((flash*2.25+white*2.9)*paper+(red*4.6+heat*2.8)*pigment);
    if i == 0 { c = mix(base,c,0.34); }
    let fog = smoothstep(31.0,100.0,range);
    c = mix(c,night*vec3<f32>(0.94,1.03,1.24),fog*0.55);
    if stone {
        let chip = grit(floor(st*vec2<f32>(2.0, 3.25)));
        let flakes = clamp(0.36*fleck+0.27*rough+0.37*chip,0.0,1.0);
        let wear = mix(0.5, flakes, relief*select(1.0,0.15,coarse));
        let patina = 1.0+1.05*(wear-0.5)+0.64*(lip-groove)*relief;
        let radiance = clamp(reflection*select(0.65,0.52,coarse)+enamel*select(0.41,0.22,coarse)+lamp*select(0.27,0.085,coarse)+
                             flash*0.74+red+heat*0.9+white*0.31,0.0,1.0);
        c = overprint(max(0.0,patina)*c, in.position.xy, radiance, wear);
        if fill>0.08 && flash+red+heat+white<0.24 {
            let spill = smoothstep(0.14,0.74,fill);
            let under = vec3<f32>(0.172,0.087,0.048)*contact*shade*(1.0-groove);
            c = mix(c,under,spill*0.72);
        }
        if ground && light.wind.w > 0.0 {
            c = platform(p, c, fleck, groove);
        }
    }
    if coarse && i!=0 && i!=6 && i!=12 {
        let veil=smoothstep(29.0,86.0,range);
        c=mix(c,vec3<f32>(0.143,0.186,0.277),veil*0.72);
    }
    return vec4<f32>(max(c,vec3<f32>(0.0)),1.0);
}
