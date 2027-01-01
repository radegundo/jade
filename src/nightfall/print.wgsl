#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct Plate {
    settings: vec4<f32>,
    contact: vec4<f32>,
    ink: array<vec4<f32>,256>,
    night: array<vec4<f32>,24>,
    border: vec4<f32>,
#ifdef JADE_CONTOUR
    wreck: array<vec4<f32>,10>,
#endif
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

// A short ramp, with checker transitions only at its cut points. Do this
// after the lamps, motion and muzzle light so the fog stays on the same grid.
fn night_exposure(linear: vec3<f32>, cell: vec2<u32>) -> vec3<f32> {
    let c=clamp(linear,vec3<f32>(0.0),vec3<f32>(1.0));
    let rgb=select(c*12.92,1.055*pow(c,vec3<f32>(1.0/2.4))-0.055,c>vec3<f32>(0.0031308));
    let v=max(rgb.r,max(rgb.g,rgb.b));
    let h=rgb/max(0.001,v);
    let at=v*255.0+(rank(cell)-0.5)*11.0;
    var ink=0u;
    if at<20.0 {return plate.night[0].rgb;}
    if h.g<0.49 && h.b<0.56 && h.r>0.94 {
        ink=16u+u32(at>=66.0)+u32(at>=111.0)+u32(at>=151.0)+u32(at>=192.0)+u32(at>=234.0);
    } else if h.r>0.96 && h.b<0.76 && h.g>h.b+0.07 {
        ink=8u+u32(at>=52.0)+u32(at>=85.0)+u32(at>=127.0)+u32(at>=170.0)+u32(at>=205.0)+u32(at>=233.0);
        if at>=219.0 && h.b<0.45 && h.g>0.62 {ink=22u;}
    } else if at>=201.0 && h.r>=0.95 {
        ink=select(15u,23u,at>249.0 && h.b>0.91);
    } else {
        ink=1u+u32(at>=39.0)+u32(at>=60.0)+u32(at>=84.0)+u32(at>=115.0)+u32(at>=147.0)+u32(at>=180.0);
    }
    return plate.night[ink].rgb;
}

// A broken line follows the incoming edge. The points are all in
// screen heights so the speed marks do not stretch on an ultrawide view.
fn align(q:vec2<f32>,axis:vec2<f32>)->vec2<f32> {
    return vec2<f32>(dot(q,axis),dot(q,vec2<f32>(-axis.y,axis.x)));
}
fn tooth(cell: f32)->f32 {
    return fract((0.145+cell*0.1771)*fract(cell*0.631+0.846)*11.831);
}

// One of seven swept primary feathers. The rectangular cuts leave the
// vane in two halves, with a thin light shaft and a chipped red tip.
fn vane(q:vec2<f32>,amount:f32)->f32 {
    let sector=clamp(floor(atan2(q.y,q.x)*3.1+0.5),-3.0,3.0);
    let angle=sector*0.32258;
    let v=align(q,vec2<f32>(cos(angle),sin(angle)));
    let reach=(0.385-0.017*sector*sector)*amount;
    let x=(v.x-0.036)/max(0.001,reach);
    let y=v.y+reach*x*x*0.077;
    let width=reach*0.098*min(x*3.1,1.0-x);
    let nick=abs(fract(x*6.5-y*10.0)-0.5);
    if x<=0.0 || x>=1.0 || abs(y)>width {return 0.0;}
    if abs(y)<0.0016 {return 1.0;}
    if x>0.36 && y<0.0 && nick<0.079 {return 0.0;}
    if x>0.82 || (y<0.0 && x>0.42) {return 2.0;}
    return select(1.0,3.0,y<0.0);
}
fn strike(shot:vec3<f32>,q:vec2<f32>,pixel:vec2<u32>)->vec3<f32>{
    let mark=u32(plate.settings.y);
    let elapsed=plate.contact.z;
    let p=q-plate.contact.xy;
    let d=length(p);
    let grey=dot(shot,vec3<f32>(0.24,0.68,0.08));
    let black=select(plate.ink[2u].rgb,plate.night[0u].rgb,plate.settings.z>0.0);
    let white=select(plate.ink[255u].rgb,plate.night[15u].rgb,plate.settings.z>0.0);
    let shadow=select(plate.ink[155u].rgb,plate.night[17u].rgb,plate.settings.z>0.0);
    let red=select(plate.ink[163u].rgb,plate.night[21u].rgb,plate.settings.z>0.0);
    let brass=select(plate.ink[218u].rgb,plate.night[22u].rgb,plate.settings.z>0.0);
    let r=rank(pixel>>vec2<u32>(1u));
    let axis=vec2<f32>(0.862,0.507);
    let blade=align(p,axis);
    // Bolt against the open fan. Snap to black and bone, then drive
    // both wings apart. The outgoing tracer is visible in the gap.
    if mark==5u {
        let age=elapsed/0.212;
        let release=smoothstep(0.13,0.63,age);
        let hole=0.024+release*0.117;
        let ring=0.058+0.54*age;
        let dry=age+r*0.19;
        var col=shot;
        if dry<0.307 {
            col=select(black,white,grey>0.116+0.092*r);
            if shot.r>shot.b*2.15 && shot.r>0.113 {col=red;}
            if abs(blade.y)<0.11-0.07*abs(blade.x) && grey<0.13 {col=shadow;}
        }
        let rake=atan2(p.y,p.x)*10.18592;
        let seed=tooth(floor(rake));
        let spur=(fract(rake)-0.31-0.42*tooth(floor(rake)+7.3));
        let rip=0.19+0.41*seed+age*0.50;
        if d>rip && abs(spur)<(d-rip)*(0.043+0.25*tooth(floor(rake)*1.13)) && dry<0.52 {
            col=select(red,white,seed>0.48);
        }
        if abs(d-ring)<0.0057*(1.0-age) && (seed>0.28 || dry<0.22) {
            col=select(white,red,spur>0.18);
        }
        if d>hole && dry<0.69 {
            let side=select(-1.0,1.0,blade.x>=0.0);
            let arm=vec2<f32>(abs(blade.x)-release*0.091,blade.y*side);
            let leaf=vane(arm,0.83+0.29*release);
            if leaf==1.0 {col=white;}
            if leaf==2.0 {col=red;}
            if leaf==3.0 {col=black;}
        }
        if d>hole && abs(blade.y)<0.012*(1.0-age)*max(0.0,1.0-d*1.05) && dry<0.58 {col=white;}
        if d<hole && dry<0.292 {
            col=select(black,brass,d<hole*0.49 || abs(d-hole*0.88)<0.0025);
        }
        return col;
    }
    // Return fire bites into the machine in the opposite direction.
    // The compressed cross on a gun kill stays local to the hit.
    if mark==6u || mark==1u || mark==2u {
        let reply=mark==6u;
        let t=elapsed/select(0.1,0.181,reply);
        let span=select(select(0.179,0.278,mark==1u),0.385,reply);
        let v=align(p,select(vec2<f32>(0.943,-0.333),vec2<f32>(-0.485,0.874),reply));
        let dist=d/span;
        let wing=abs(v.x+v.y*0.39);
        let thickness=select(0.014,0.026,reply)*(1.0-t);
        var col=shot;
        let feather=abs(v.x+v.y*0.31)*0.58+abs(v.y);
        let edge=feather/span + 0.077*r;
        let exposure=select(0.316,0.217,reply);
        if edge<0.475 && t<exposure {
            // Strike through the enamel. Let the original faces cut the
            // silhouette instead of stamping a solid disc on the target.
            if grey>0.14 { col=black; }
            if grey<0.018 { col=red; }
            if shot.r>shot.b*1.77 && shot.r>0.10 { col=white; }
        }
        if t<0.86 && dist>t*0.88+0.036 && dist<1.01+t*0.47 &&
              (abs(v.y)<thickness*(1.0-dist*0.64) || wing<thickness*(0.68-dist*0.50)) {
            col=select(white,red,dist>0.8);
        }
        let a=atan2(v.y,v.x)*2.54648;
        let seg=tooth(floor(a));
        if dist>0.11+t*1.28 && dist<t+0.217+0.74*seg && abs(fract(a)-0.27-0.47*seg)<(1.0-t)*0.062 {
            col=select(white,brass,seg>0.73);
        }
        if reply && dist<1.1 && abs(dist-(0.24+0.91*t))<0.017 && r>t && seg>0.32 {col=red;}
        return col;
    }
    if mark==4u {
        let t=elapsed/0.117;
        let normal=plate.contact.xy/max(0.001,length(plate.contact.xy));
        let g=align(q,normal);
        let bark=tooth(floor(g.y*59.0));
        let edge=g.x-0.315-0.072*bark+0.091*abs(g.y)-0.20*t;
        if edge>0.0 && r+t<1.24 {
            return select(black,red,(edge<0.014 || grey>0.066));
        }
    }
    if mark==3u {
        let t=elapsed/0.133;
        let line=abs(q.x)-abs(q.y)*0.37-0.14-t*0.62;
        if abs(line)<0.014*(1.0-t) && abs(q.y)<0.29 && r>t {return brass;}
        if abs(line-0.027)<0.004 && abs(q.y)<0.24 && r>t {return white;}
    }
    return shot;
}
// Four engraved station marks. Each row is a nine-bit punch, read left
// to right. The silhouette stays useful in mono and at one logical pixel.
fn stamp(x:u32, y:u32, kind:u32)->bool {
    if x>=9u || y>=7u {return false;}
    let feather=array<u32,7>(7u,31u,62u,120u,112u,224u,256u);
    let broken=array<u32,7>(16u,56u,108u,198u,108u,56u,16u);
    let crossing=array<u32,7>(66u,231u,126u,60u,126u,231u,66u);
    let board=array<u32,7>(204u,102u,51u,409u,51u,102u,204u);
    var row=feather[y];
    if kind==2u {row=crossing[y];}
    if kind==3u {row=board[y];}
    if kind==4u {row=broken[y];}
    return (row&(256u>>x))!=0u;
}

fn fibre(p:vec2<f32>)->f32 {
    var a=fract(vec3<f32>(p.xyx)*vec3<f32>(0.1031,0.1099,0.1267));
    a+=dot(a,a.yzx+21.79);
    return fract((a.x+a.z)*a.y);
}

// Value noise at two scales. Move through a fixed field instead of rolling
// new dice every frame. Each rank stays pinned to its own screen square.
fn fray(uv:vec2<f32>)->f32 {
    let a=floor(uv);
    let b=fract(uv);
    let f=b*b*(3.0-2.0*b);
    return mix(mix(fibre(a),fibre(a+vec2<f32>(1,0)),f.x),
        mix(fibre(a+vec2<f32>(0,1)),fibre(a+vec2<f32>(1,1)),f.x),f.y);
}

// A signal travels round the outside of the frame. Use a perimeter in
// station pixels so wide displays add repeats rather than stretch the marks.
fn margin(c:vec3<f32>,cell:vec2<u32>,extent:vec2<u32>)->vec3<f32>{
    let p=(vec2<f32>(cell)+0.5)*(180.0/f32(extent.y));
    let dims=vec2<f32>(extent)*(180.0/f32(extent.y));
    let sides=min(p,dims-p);
    let near=min(sides.x,sides.y);
    if near>32.0 {return c;}
    let time=plate.border.x;
    let peril=plate.border.y;
    let strength=plate.border.z;
    let message=u32(plate.border.w);
    let half_side=step(0.5*dims,p);
    var s=select(p.x,2.0*dims.x+dims.y-p.x,half_side.y>0.0);
    if sides.x<sides.y {s=select(2.0*(dims.x+dims.y)-p.y,dims.x+p.y,half_side.x>0.0);}
    // Wrap travel before converting the perimeter to an unsigned cell.
    // Even the first pixel must keep scrolling after several minutes.
    let travel=f32(u32(floor(time*12.0))%32u);
    let turn=s+32.0-travel;
    let uv=0.063*p+vec2<f32>(-0.42*time,0.27*time);
    let grain=0.67*fray(uv)+0.33*fray(uv*2.18+vec2<f32>(19.7,-0.41*time));
    let tooth=rank(cell);
    let corner=1.0-smoothstep(0.0,41.0,max(sides.x,sides.y));
    let breadth=9.0+9.0*strength+6.0*peril+6.0*corner;
    let coverage=1.0-smoothstep(0.0,breadth,near+(grain-0.5)*7.0);
    let paint=select(0u,select(8u,16u,message==2u),message==2u||message==3u);
    var result=select(c,plate.night[paint].rgb,tooth<coverage*(0.39+strength*0.34));
    let shade=select(4u,select(19u,13u,message==3u),message==2u||message==3u);
    let signal=select(shade,15u,message==4u);
    let row=u32(max(0.0,near-1.0)/9.0);
    let x=u32(turn+f32(row)*13.0)%32u;
    let y=u32(max(0.0,near-1.0))%9u;
    let mark=stamp(x,y,message) || (x>=15u && x<25u && y==3u && x!=19u);
    let opacity=select(0.73,0.24+0.38*strength,row>0u)+strength*0.31+grain*0.17;
    if near>=1.0 && mark && tooth<opacity &&
        (row==0u || (row==1u && coverage>0.20 && (strength>0.44||peril>0.35))) {
        result=plate.night[signal].rgb;
    }
    return result;
}


#ifdef JADE_CONTOUR
// A hot plate and its holes. The mesh ID comes from the depth-tested scene.
// Project the actual contacts once and register each strike on its own beat.
fn overprint(frame:vec4<f32>, p:vec2<i32>, step:i32, size:vec2<i32>, cell:vec2<u32>) -> vec3<f32> {
    let v=plate.wreck[0];
    let film=(vec2<f32>(p)-vec2<f32>(size)*0.5)*vec2<f32>(1.0,-1.0)/f32(size.y);
    let centre=plate.wreck[1].xy;
    let r=rank(cell);
    let dist=length((film-centre)*vec2<f32>(0.84,1.14));
    let tone=u32(clamp(20.3-3.1*dist+0.67*(r-0.5),16.0,20.0));
    var ink=plate.night[tone].rgb;
    if abs(frame.a-v.x)<1.25 {
        let off=vec2<i32>(step,0);
        let edge=array<vec2<i32>,4>(off,-off,off.yx,-off.yx);
        var rim=false;
        for(var i=0u;i<4u;i++) {
            let neighbor=textureLoad(source,clamp(p+edge[i],vec2<i32>(0),size-1),0);
            rim=rim || abs(neighbor.a-v.x)>1.5;
        }
        let hot=max(frame.r,frame.g);
        // Keep facets of the machine in near-black with a bone outline.
        ink=plate.night[select(0u,16u,hot>0.22+0.22*r)].rgb;
        if hot>1.3 {ink=plate.night[13u].rgb;}
        if rim {ink=plate.night[15u].rgb;}
    }
    let cut=plate.wreck[1].z;
    if cut!=0.0 {
        // Carry the cut through the frozen outline in its actual direction.
        let axis=normalize(vec2<f32>(1.0,0.72))*cut;
        let delta=(film-centre)*180.0;
        let along=dot(delta,axis);
        let across=dot(delta,vec2<f32>(-axis.y,axis.x));
        let reach=125.0*smoothstep(0.0,0.65,v.y)-22.0;
        let width=(1.0-smoothstep(35.0,110.0,abs(along)))*(2.2-1.6*v.y);
        if along<reach && abs(across)<width {
            ink=plate.night[select(0u,23u,along>reach-34.0 || v.y<0.44)].rgb;
        } else if along<reach && abs(across+2.7)<width*0.39 {
            ink=plate.night[22u].rgb;
        } else if abs(along-reach)<0.72 && abs(across)<7.0*width {
            ink=plate.night[15u].rgb;
        }
        return ink;
    }
    let from_core=plate.wreck[1].w>0.0;
    if from_core {
        let origin=plate.wreck[2].xy;
        let here=(film-origin)*180.0;
        let age=v.y;
        for(var lane=0u;lane<12u;lane++) {
            let pair=plate.wreck[3u+lane/2u];
            let end=select(pair.xy,pair.zw,(lane&1u)!=0u)*180.0;
            let run=length(end);
            let dir=end/max(run,0.001);
            let along=dot(here,dir);
            let crosshair=abs(dot(here,vec2<f32>(dir.y,-dir.x)));
            let head=min(run,age*260.0);
            let width=select(0.65,1.34,lane==0u);
            if along>=0.0 && along<head && crosshair<width*(1.0-along/(run+12.0)) {
                ink=plate.night[select(17u,14u,along>head-27.0 && age<0.7)].rgb;
            }
        }
        let radius=length(here);
        if abs(radius-(3.0+age*18.0))<0.85 && age<0.75 {ink=plate.night[22u].rgb;}
        if radius<4.0*(1.0-age) {ink=plate.night[23u].rgb;}
    }
    let count=u32(v.z);
    for(var j=0u; j<count; j++) {
        // Nine pellets fit nine separate 60 Hz beats after the first frame.
        let direct=select(0.055,0.29,from_core);
        let start=select((1.0+f32(j))/(1.0+v.z),direct,count==1u);
        let t=v.y-start;
        if t<0.0 {break;}
        let hit=plate.wreck[1u+j].xy;
        let delta=(film-hit)*180.0;
        // Narrow streak from the muzzle side, then a short split and rivet.
        let origin=select(vec2<f32>(0.40,-0.57),plate.wreck[2].xy,from_core);
        let ray=(origin-hit)/max(length(origin-hit),0.001);
        let along=dot(delta,ray);
        let across=abs(dot(delta,vec2<f32>(-ray.y,ray.x)));
        let heat=1.0-smoothstep(0.0,0.28,t);
        let reach=select((23.0+94.0*heat)*(1.0+0.12*f32(j%3u)),max(1.0,length(origin-hit)*180.0),from_core);
        if along > -5.0*heat && along<reach && across<(1.0-along/reach)*(0.47+0.86*heat) {
            ink=plate.night[select(17u,14u,heat>0.42)].rgb;
        }
        let size1=select(1.0,1.76,count==1u);
        let q=delta/size1;
        let d=length(q);
        let arm=min(abs(q.x*0.66-q.y),abs(q.y*0.66+q.x));
        if d<2.1+heat || (arm<0.57 && d<2.0+6.0*heat) {
            ink=plate.night[select(0u,22u,heat>0.23)].rgb;
        }
        if d<1.26 || (heat>0.4 && arm<0.48 && d<3.6) {ink=plate.night[23u].rgb;}
    }
    return ink;
}

// Read one logical pixel to either side. Trace inside the depth-tested mask,
// so a hidden plate can never tint the cover in front of it. Ignore mixed
// motion-blur samples near the boundary instead of outlining their trails.
fn contour(c:vec3<f32>, frame:vec4<f32>, p:vec2<i32>, step:i32, size:vec2<i32>) -> vec3<f32> {
    let owner = round(frame.a * 0.25) * 4.0;
    if owner < 4.0 || abs(frame.a - owner) > 0.65 {return c;}
    // Retain the yellow eye, hot muzzle and the white windup marks.
    if c.r > 0.48 && c.g > 0.26 {return c;}
    let across = vec2<i32>(step,0);
    let offsets = array<vec2<i32>,4>(across,-across,across.yx,-across.yx);
    var edge = false;
    var bright_red = false;
    for (var i=0u;i<4u;i++) {
        let q = clamp(p+offsets[i],vec2<i32>(0),size-1);
        let adjacent = textureLoad(source,q,0);
        if abs(adjacent.a-owner)>1.5 {
            edge = true;
            bright_red = bright_red || (adjacent.r > 0.22 && adjacent.r > adjacent.g * 2.0);
        }
    }
    if !edge {return c;}
    return select(plate.night[20u].rgb,plate.night[17u].rgb,bright_red);
}
#endif

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size=textureDimensions(source);
    let night=plate.settings.z>0.0;
    // One point sample per square. At 720p each square is 4x4, at 1080p
    // it is 6x6. Clamp the last partial square on non-standard windows.
    let stride=select(1u,max(1u,(size.y+90u)/180u),night);
    let cell=vec2<u32>(in.position.xy)/stride;
    let centre=min(cell*stride+stride/2u,size-1u);
    let frame=textureLoad(source,vec2<i32>(centre),0);
#ifdef JADE_CONTOUR
    if plate.wreck[0].w>0.0 {
        return vec4<f32>(overprint(frame,vec2<i32>(centre),i32(stride),vec2<i32>(size),cell), min(1.0,frame.a));
    }
#endif
    var c=frame.rgb;
    if plate.settings.x>0.0 {
        if night {c=night_exposure(c,cell);}
        else {c=develop(c,cell);}
    }
#ifdef JADE_CONTOUR
    c=contour(c,frame,vec2<i32>(centre),i32(stride),vec2<i32>(size));
#endif
    if night && plate.border.w>0.0 {
        c=margin(c,cell,(size+stride-1u)/stride);
    }
    if plate.settings.y>0.0 {
        let q=select(floor(in.position.xy/2.0)*2.0+1.0,vec2<f32>(centre),night);
        let screen=(q-0.5*vec2<f32>(size))*vec2<f32>(1.0,-1.0)/f32(size.y);
        c=strike(c,screen,cell<<vec2<u32>(u32(night)));
    }
#ifdef JADE_CONTOUR
    return vec4<f32>(c,min(1.0,frame.a));
#else
    return vec4<f32>(c,frame.a);
#endif
}
