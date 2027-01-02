//! Hand-built steelwork for the outdoor line. A bright split bar identifies
//! each climbable lip. The same cut is riveted into the station approaches.
use super::*;

pub(super) fn exposed(i: usize, a: Vec2, b: Vec2) -> bool {
    let x = a.x == b.x;
    let y = a.y == b.y;
    match i {
        4 => {
            y && matches!(
                a.y,
                0. | 240. | 296. | 244. | 20. | 164. | 200. | 84. | 124.
            ) || x && matches!(a.x, 216. | 248. | 424. | 456. | 640.)
        }
        5 => {
            x && matches!(
                a.x,
                24. | 304. | 408. | 472. | 236. | 288. | 160. | 208. | 80. | 104. | 158. | 185.
            ) || y && matches!(a.y, 168. | 204. | 356. | 392. | 584.)
        }
        6 => y || x && matches!(a.x, 196. | 288. | 456. | 564. | 740.),
        _ => false,
    }
}

// Both passes walk the convex court's own edges. A cut corner must never
// leave an unsupported rail outside the map.
pub(super) fn cuts(v: &[Vec2], u: Vec2, across: f32) -> Option<(Vec2, Vec2)> {
    let axis = u.perp();
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for (&a, &b) in v.iter().zip(v.iter().cycle().skip(1)) {
        let (s, t) = (a.dot(axis), b.dot(axis));
        if (s <= across) == (t <= across) {
            continue;
        }
        let hit = a.lerp(b, (across - s) / (t - s)).dot(u);
        lo = lo.min(hit);
        hi = hi.max(hit);
    }
    (hi - lo > 1.).then_some((
        u * (lo + 0.2) + axis * across,
        u * (hi - 0.2) + axis * across,
    ))
}
fn paint(g: &mut Geo, a: Vec2, b: Vec2, width: f32, z: f32, c: Ink) {
    let d = (b - a).normalize().perp() * width * 0.5;
    g.face(
        &[
            (a - d).extend(z),
            (b - d).extend(z),
            (b + d).extend(z),
            (a + d).extend(z),
        ],
        c,
    )
}
fn lining(g: &mut Geo, v: &[Vec2], u: Vec2, z: f32, spacing: f32) {
    let low = v
        .iter()
        .map(|p| p.dot(u.perp()))
        .fold(f32::INFINITY, f32::min);
    let high = v
        .iter()
        .map(|p| p.dot(u.perp()))
        .fold(f32::NEG_INFINITY, f32::max);
    let mut s = low + spacing * 0.5;
    while s < high - 0.2 {
        if let Some((a, b)) = cuts(v, u, s) {
            paint(g, a, b, 0.065, z, DUSK);
        }
        s += spacing;
    }
}
fn rails(g: &mut Geo, v: &[Vec2], u: Vec2, at: f32, z: f32) {
    for s in [-1., 1.] {
        if let Some((p, q)) = cuts(v, u, at + s * 1.14) {
            paint(g, p, q, 0.36, z + 0.015, BLACK);
            paint(g, p, q, 0.105, z + 0.023, EDGE);
        }
    }
    if let Some((a, b)) = cuts(v, u, at) {
        // Stops short of clipped edges, no floating sleepers.
        let mut d = 2.;
        while d < a.distance(b) - 2. {
            let p = a + u * d;
            paint(
                g,
                p - u.perp() * 1.62,
                p + u.perp() * 1.62,
                0.24,
                z + 0.01,
                SHADE,
            );
            d += 3.65;
        }
    }
}
fn stairs(g: &mut Geo, map: &Map, s: &crate::map::Sector, e: &LineDef) {
    let Some(to) = crate::collision::passage(map, s, e) else {
        return;
    };
    let lo = s.floor_height;
    let rise = map.sectors[to].floor_height - lo;
    if rise <= 0. {
        return;
    }
    let a = *e.start(&map.vertices);
    let b = *e.end(&map.vertices);
    let u = (b - a).normalize();
    let n = u.perp();
    let run = (3. * rise).clamp(3., 12.);
    let steps = (rise * 5.) as i32;
    // Sample the very same eased stair profile used for the camera.
    let mut last = lo;
    for j in 0..steps {
        let d = 0.25 + run * (1. - j as f32 / steps as f32);
        let h = crate::map::combat_eye((a + b) * 0.5 + n * (d - run * 0.5 / steps as f32), map)
            .unwrap()
            - crate::EYE_OFFSET;
        let end = if j == steps - 1 {
            0.
        } else {
            d - run / steps as f32
        };
        let top = h.max(lo + 0.008);
        let (p, q) = (a + n * d, b + n * d);
        wall(g, p, q, last, top, BLACK);
        g.face(
            &[
                p.extend(top),
                q.extend(top),
                (b + n * end).extend(top),
                (a + n * end).extend(top),
            ],
            SHADE,
        );
        for sign in [0., 1.] {
            let l = p.lerp(q, sign);
            let r = l + u * (1. - 2. * sign);
            paint(
                g,
                l + n * (-0.09),
                r + n * (-0.09),
                0.14,
                top + 0.009,
                if j % 3 == 0 { HONEY } else { EDGE },
            );
            wall(g, l, l - n * (d - end), lo, top, DUSK);
        }
        last = top;
    }
}
// Suspended loading decks hang from the same overhead lines as the grapnel.
// Only thread-thin stays cross open space. Everything heavy stays inside the
// collision slab. Two cuts of brass mark a lip from above and from below.
pub(super) fn gallery(
    g: &mut Geo,
    v: &[Vec2],
    bottom: f32,
    top: f32,
    room: &crate::map::Sector,
    style: usize,
) {
    let (lo, hi) = v
        .iter()
        .fold((Vec2::MAX, Vec2::MIN), |(a, b), &p| (a.min(p), b.max(p)));
    let size = hi - lo;
    let axis = if size.x > size.y { Vec2::X } else { Vec2::Y };
    let (steel, edge, signal, pitch) = match style {
        4 => (DECK, BRONZE, HONEY, 3.6),
        5 => (MIST, SHADE, LIGHT, 2.4),
        _ => (SHADE, DECK, HONEY, 4.8),
    };
    // The footprint stays on the owning floor. Keep the grooves, rails and
    // sleepers over the shadow so the track can still be followed at speed.
    let floor = room.floor_height;
    cap(g, v, floor + 0.003, SHADE);
    cap(g, v, bottom, BLACK);
    cap(g, v, top, steel);
    // Split the walking surface into a ribbed centre and two steel flanges.
    let middle = (lo + hi) * 0.5;
    let half = (size.dot(axis.perp()).abs() * 0.5 - 0.72).max(0.);
    for side in [-1., 1.] {
        let across = middle.dot(axis.perp()) + side * half;
        if let Some((a, b)) = cuts(v, axis, across) {
            paint(g, a, b, 0.22, top + 0.020, BLACK);
        }
    }
    lining(g, v, axis.perp(), top + 0.016, pitch);
    // Shadowed battens keep the long underside readable while running through.
    let low = lo.dot(axis);
    let mut at = low + pitch;
    while at < hi.dot(axis) - 0.6 {
        if let Some((a, b)) = cuts(v, -axis.perp(), at) {
            paint(g, a, b, 0.31, bottom - 0.018, SHADE);
        }
        at += pitch * 2.;
    }
    for (&a, &b) in v.iter().zip(v.iter().cycle().skip(1)) {
        let w = a.distance(b);
        let u = (b - a) / w;
        let n = u.perp();
        let mid = (a + b) * 0.5;
        wall(g, a, b, bottom, top, BLACK);
        if w < 2.1 {
            continue;
        }
        let d = n * 0.022;
        wall(g, a + d, b + d, bottom + 0.12, top - 0.20, edge);
        wall(
            g,
            a + d,
            b + d,
            top - 0.13,
            top - 0.05,
            if n.x < -0.5 || n.y > 0.5 { MIST } else { EDGE },
        );
        // A deep diagonal web is still legible from a floor below. Keep the
        // signal stripe distinct from rail joints on the top surface.
        let braces = if w >= 6. { 2 } else { 0 };
        for i in 0..braces {
            let at = a.lerp(b, (i as f32 + 0.5) / braces as f32) + d * 1.52;
            let run = u * 0.36 * if i % 2 == 0 { 1. } else { -1. };
            let foot = at - run;
            let head = at + run;
            g.face(
                &[
                    (foot - u * 0.16).extend(bottom + 0.06),
                    (foot + u * 0.16).extend(bottom + 0.06),
                    (head + u * 0.16).extend(top - 0.17),
                    (head - u * 0.16).extend(top - 0.17),
                ],
                BLACK,
            );
        }
        let bays = (w / 12.).ceil().max(1.) as usize;
        for i in 0..bays {
            let p = a.lerp(b, (i as f32 + 0.5) / bays as f32);
            let len = (w / bays as f32 * 0.28).min(1.62);
            for s in [-1., 1.] {
                let x = p + u * s * 0.14;
                let y = p + u * s * len;
                wall(g, x + d * 2., y + d * 2., top - 0.38, top - 0.035, signal);
                paint(g, x - n * 0.25, y - n * 0.25, 0.24, top + 0.034, signal);
            }
        }
        if n.dot(axis).abs() < 0.99 {
            continue;
        }
        for s in [-1., 1.] {
            let eye = mid + u * s * (w * 0.5 - 0.40);
            let end = contact_wire::suspension(eye).extend(room.ceiling_height + 0.2);
            let start = eye.extend(top);
            let along = (end - start).normalize();
            cord(g, start.to_array(), end.to_array(), 0.085, BLACK);
            // The brass ferrule is part of the cable, not a second rail
            // above the playable deck. The landing stays unobstructed.
            let collar = along.cross(u.extend(0.)).cross(along).normalize() * 0.165;
            let base = start + along * 0.16;
            let tip = start + along * 0.85;
            g.face(
                &[base - collar, base + collar, tip + collar, tip - collar],
                signal,
            );
            wall(
                g,
                eye - u * 0.30 + d * 2.5,
                eye + u * 0.30 + d * 2.5,
                bottom + 0.05,
                top,
                DUSK,
            );
        }
    }
}

// Plates are laid onto the collision hull, with the same bevels and top.
// A pair of bright cuts runs round a climbable edge onto the roof.
pub(super) fn load(g: &mut Geo, v: &[Vec2], bottom: f32, top: f32, style: usize) {
    let h = top - bottom;
    cap(g, v, bottom, BLACK);
    cap(g, v, top, if style == 4 { DECK } else { MIST });
    let large = h > 6.1;
    let low = h <= 2.1;
    for (&a, &b) in v.iter().zip(v.iter().cycle().skip(1)) {
        let w = a.distance(b);
        let u = (b - a) / w;
        let n = u.perp();
        let bright = n.y > 0.5 || n.x < -0.5;
        let body = if bright { DECK } else { SHADE };
        wall(g, a, b, bottom, top, BLACK);
        // Keep clipped corners black and leave their mitres clear.
        if w < 2.1 {
            wall(
                g,
                a + n * 0.016,
                b + n * 0.016,
                bottom + 0.12,
                top - 0.18,
                body,
            );
            continue;
        }
        let c = (a + b) * 0.5;
        let span = w * 0.5;
        let at = |x: f32, d: f32| c + u * x + n * d;
        let offset = |layer: f32| 0.016 * layer;
        let rect = |g: &mut Geo, x: f32, y: f32, z: f32, t: f32, d: f32, col: Ink| {
            wall(
                g,
                at(x, offset(d)),
                at(y, offset(d)),
                bottom + z,
                bottom + t,
                col,
            )
        };
        let stripe = |g: &mut Geo, x: f32, y: f32, z: f32, t: f32, w: f32, col: Ink| {
            let p = at(x, 0.065).extend(bottom + z);
            let q = at(y, 0.065).extend(bottom + t);
            let side = (u * w).extend(0.);
            g.face(&[p, p + side, q + side, q], col)
        };
        let l = span - 0.18;
        rect(g, -l, l, 0.16, h - 0.26, 1., body);
        rect(
            g,
            -span,
            span,
            h - 0.21,
            h - 0.12,
            1.,
            if bright { EDGE } else { DECK },
        );
        match style {
            4 => {
                // Dark weathered corrugations. The sliding door has a pair
                // of brass locking bars, a waybill and one enamel kick plate.
                let ribs = (w / 2.45).floor() as usize;
                for i in 1..ribs {
                    let k = w * (i as f32 / ribs as f32 - 0.5);
                    rect(g, k - 0.13, k + 0.04, 0.22, h - 0.31, 2., DUSK);
                    rect(
                        g,
                        k + 0.04,
                        k + 0.11,
                        0.22,
                        h - 0.31,
                        2.,
                        if bright { MIST } else { DECK },
                    );
                }
                let door = (l * 0.58).min(2.15);
                rect(g, -door, door, 0.16, h - 0.24, 3., BLACK);
                for sign in [-1., 1.] {
                    let k = door * sign;
                    rect(
                        g,
                        k * 0.05,
                        k * 0.94,
                        0.22,
                        h - 0.32,
                        4.,
                        if low { SHADE } else { PATINA },
                    );
                    rect(
                        g,
                        k * 0.26,
                        k * 0.32,
                        0.26,
                        h - 0.37,
                        5.,
                        if bright { BRONZE } else { MIST },
                    );
                    rect(g, k * 0.19, k * 0.47, 0.63, 0.75, 6., BLACK);
                }
                if w > 5. {
                    rect(g, door * 0.5, door * 0.86, h - 0.88, h - 0.54, 5., HONEY);
                    rect(g, -l + 0.07, -door - 0.12, 0.18, 0.34, 3., WINE);
                }
            }
            5 => {
                // Deep intake slots below the high-water mark. A porcelain
                // staff gauge on each tall pump makes its height readable.
                rect(g, -l, l, h - 0.58, h - 0.36, 2., DUSK);
                let steps = (h - 0.92).floor() as i32;
                for step in 0..steps {
                    let z = 0.36 + step as f32;
                    rect(g, -l + 0.16, l - 0.16, z, z + 0.35, 2., BLACK);
                    rect(g, -l + 0.16, l - 0.16, z + 0.35, z + 0.46, 2., MIST);
                }
                if large {
                    let r = (span * 0.52).min(0.94);
                    rect(g, -r, r, 0.2, h - 0.12, 3., DUSK);
                    for i in 0..(2. * h - 2.) as i32 {
                        let z = 0.49 + i as f32 * 0.5;
                        let major = i % 4 == 0;
                        rect(
                            g,
                            -r * 0.8,
                            r * if major { 0.72 } else { -0.18 },
                            z,
                            z + 0.15,
                            4.,
                            if major { HONEY } else { MIST },
                        );
                    }
                    rect(g, -r * 0.82, r * 0.82, h - 0.57, h - 0.37, 5., LIGHT);
                } else if w > 4. {
                    rect(g, -0.87, 0.87, 0.18, h - 0.26, 3., DUSK);
                    for k in [-0.38, 0., 0.38] {
                        rect(g, k - 0.11, k + 0.11, 0.37, h - 0.46, 4., MIST);
                    }
                }
            }
            _ => {
                // The diagonal of the bridge truss continues down its piers.
                if w > 3.1 {
                    let count = (w / 10.).ceil() as usize;
                    for k in 0..count {
                        let step = (2. * l) / count as f32;
                        let x = k as f32 * step - l;
                        rect(g, x, x + 0.22, 0.16, h - 0.26, 2., DUSK);
                        let (a, b) = (x + 0.24, x + step - 0.36);
                        let (s, t) = if k % 2 == 0 { (a, b) } else { (b, a) };
                        stripe(g, s, t, 0.18, h - 0.27, 0.29, BLACK);
                    }
                }
                if large {
                    rect(g, -l, l, h - 1.42, h - 0.87, 5., BLACK);
                    rect(g, -l + 0.07, l - 0.07, h - 1.28, h - 1.07, 6., HONEY);
                }
            }
        }
        if !large {
            let paint_ink = if low { LIGHT } else { HONEY };
            let mark = (span * 0.58).min(1.65);
            for sign in [-1., 1.] {
                rect(
                    g,
                    0.14 * sign,
                    mark * sign,
                    h - 0.19,
                    h - 0.045,
                    4.,
                    paint_ink,
                );
                paint(
                    g,
                    at(0.14 * sign, -0.23),
                    at(mark * sign, -0.23),
                    0.23,
                    top + 0.021,
                    paint_ink,
                );
            }
        }
    }
}

pub(super) fn paving(g: &mut Geo, map: &Map, s: &crate::map::Sector, i: usize) {
    let v = plan(map, &s.walls);
    let lo = s.floor_height;
    let cross = if i == 5 { Vec2::Y } else { Vec2::X };
    lining(g, &v, cross, lo + 0.005, 9.);
    lining(g, &v, cross.perp(), lo + 0.006, 12.);
    for e in &s.walls {
        stairs(g, map, s, e);
    }
    if v.len() == 4 {
        let mid = (v[0] + v[2]) * 0.5;
        rails(g, &v, cross, mid.dot(cross.perp()), lo);
        let len = (v[2] - v[0]).dot(cross);
        for side in [-1., 1.] {
            let half = (v[2] - v[0]).dot(cross.perp()).abs() * 0.5;
            let start = mid + cross.perp() * side * (half - 0.9);
            paint(
                g,
                start - cross * (len * 0.5 - 0.35),
                start + cross * (len * 0.5 - 0.35),
                0.20,
                lo + 0.022,
                HONEY,
            );
        }
    } else {
        let lines: &[f32] = match (i, s.id) {
            (4, 0) => &[19., 50., 72.],
            (4, 3) => &[64., 96.],
            (4, 6) => &[58., 101.],
            (5, 0) => &[-57., -97.],
            (5, 3) => &[-73., -164.],
            (5, 6) => &[-149., -195.],
            (6, 0) => &[51., 106.],
            (6, 3) => &[68., 114.],
            _ => &[51., 95.],
        };
        for &d in lines {
            rails(g, &v, cross, d * 2., lo);
        }
    }
}

fn gantry(g: &mut Geo, x: f32, a: f32, b: f32, z: f32) {
    let mid = (a + b) * 0.5;
    for y in [a, b] {
        g.slab([x, y, z * 0.5 - 6.], [3.3, 3.8, z + 12.], 0.3, DUSK);
        for sign in [-1., 1.] {
            let d = sign * 1.22;
            g.slab([x + d, y, z * 0.5], [1.04, 4.2, z + 0.3], 0.08, BLACK);
            g.slab([x + d, y, z - 4.], [1.2, 4.4, 1.], 0.04, BRONZE);
        }
        g.slab([x, y, z + 1.6], [5., 5., 4.], 0.32, SHADE);
        g.slab([x, y, z + 2.3], [5.2, 5.2, 0.44], 0.05, LIVERY);
    }
    for h in [0., 3.2] {
        g.slab([x, mid, z + h], [3.7, b - a, 0.68], 0.12, BLACK);
    }
    for sign in [-1., 1.] {
        let edge = x + sign * 1.68;
        let n = ((b - a) / 5.).ceil() as i32;
        let point = |i: i32| {
            [
                edge,
                a + (b - a) * i as f32 / n as f32,
                z + 3.2 * (i % 2) as f32,
            ]
        };
        for j in 0..n {
            cord(
                g,
                point(j),
                point(j + 1),
                0.46,
                if j % 4 == 0 { BRONZE } else { SHADE },
            );
        }
    }
    let y = a + (b - a) * 0.34;
    g.slab([x, y, z + 0.5], [6.5, 9., 5.6], 0.38, BLACK);
    g.slab([x, y, z + 1.1], [6.75, 8., 1.48], 0.16, HONEY);
    for k in -2..=2 {
        g.slab(
            [x, y + 1.5 * k as f32, z + 1.1],
            [6.86, 0.24, 2.1],
            0.,
            BLACK,
        );
    }
    for j in [-1., 1.] {
        cord(
            g,
            [x, y + 1.7 * j, z - 2.],
            [x, y + 1.7 * j, z - 6.],
            0.14,
            BLACK,
        );
    }
    g.slab([x, y, z - 6.], [2., 5., 1.], 0.15, BRONZE);
}

fn turbine(g: &mut Geo, x: f32, y: f32, h: f32) {
    g.slab([x, y, h * 0.5 - 7.], [15., 15., h + 15.], 3., SHADE);
    for (z, w, r, c) in [
        (0., 1.4, 9., BLACK),
        (-3., 3., 8.1, DUSK),
        (-6., 1., 8.6, PATINA),
        (-9., 0.46, 8.35, LIVERY),
    ] {
        g.wheel([x, y, h + z], r, 6., w, 12, c);
    }
    for j in 0..12 {
        let u = Vec2::from_angle(TAU * j as f32 / 12.);
        let p = Vec2::new(x, y) + u * 8.;
        g.slab([p.x, p.y, h - 3.], [0.48, 0.48, 5.], 0., BLACK);
        let q = Vec2::new(x, y) + u * 8.15;
        wall(
            g,
            q - u.perp(),
            q + u.perp(),
            h - 3.5,
            h - 2.5,
            if j % 3 == 0 { LIGHT } else { EDGE },
        );
    }
}
fn suspension(g: &mut Geo, a: f32, b: f32, y: f32, h: f32) {
    for x in [a, b] {
        g.slab([x, y, h * 0.5 - 11.], [2.5, 3.8, h + 22.], 0.27, BLACK);
        g.slab([x, y, h], [3., 4.1, 2.], 0.22, SHADE);
        g.slab([x, y, h + 1.25], [0.48, 0.7, 0.53], 0., LIVERY);
        g.slab([x, y, h - 4.], [2.55, 3.85, 0.45], 0., HONEY);
    }
    let pos = |n: i32| {
        let v = n as f32 / 16.;
        [a + (b - a) * v, y, h - 40. * v * (1. - v)]
    };
    for j in 0..16 {
        let p = pos(j);
        cord(g, p, pos(j + 1), 0.30, BLACK);
        if j % 2 == 1 {
            cord(g, [p[0], y, -2.], p, 0.10, DUSK);
        }
    }
}
fn crown(g: &mut Geo, base: Vec3) {
    // Cantilevered station clock with a broken outer ring.
    let mut dial = Geo::default();
    dial.wheel([0., 0., 0.], 6.1, 4.75, 0.67, 16, BLACK);
    dial.wheel([0., 0., 0.], 4.7, 4.40, 0.22, 16, HONEY);
    for j in 0..12 {
        let u = Vec2::from_angle(TAU * j as f32 / 12.);
        dial.bar(
            (u * 3.90).extend(0.).to_array(),
            (u * 4.68).extend(0.).to_array(),
            0.20,
            0.28,
            MOON,
        );
    }
    dial.bar([0., 0., 0.], [2.6, 2.5, 0.], 0.31, 0.4, LIVERY);
    dial.bar([0., 0., 0.], [-2.2, 1.1, 0.], 0.33, 0.4, LIVERY);
    dial.wheel([0., 0., 0.], 0.56, 0.16, 0.6, 8, BLACK);
    g.mount(
        dial,
        base,
        Quat::from_rotation_z(-FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2),
        1.,
    );
}
pub(super) fn build(g: &mut Geo, style: usize) {
    let mut art = Geo::default();
    match style {
        4 => {
            for (x, a, b, h) in [
                (86., -5., 126., 21.),
                (167., 8., 159., 26.),
                (278., -8., 132., 22.),
            ] {
                gantry(&mut art, x, a, b, h);
            }
            for (x, y, h) in [(149., 163., 32.), (241., -16., 26.), (262., -22., 15.)] {
                turbine(&mut art, x, y, h);
            }
            crown(&mut art, Vec3::new(322., 64., 11.));
        }
        5 => {
            for (x, y, h) in [
                (5., 14., 21.),
                (169., 42., 34.),
                (213., 109., 32.),
                (225., 152., 42.),
                (59., 260., 31.),
                (141., 305., 39.),
                (198., 309., 22.),
                (247., 226., 28.),
            ] {
                turbine(&mut art, x, y, h);
            }
            // Four sluices between the upper and lower basins, each behind a rail.
            for x in [75., 86., 97., 108.] {
                art.slab([x, 93., 5.], [10., 10., 32.], 0.35, DUSK);
                art.slab([x, 93., 19.], [10.5, 11., 1.35], 0.08, BLACK);
                for j in -2..=2 {
                    let p = x + j as f32 * 1.65;
                    art.slab([p, 93., 3.], [0.42, 10.6, 24.], 0., MIST);
                }
                art.slab([x, 93., 16.8], [5.8, 10.6, 0.36], 0., SIGNAL);
            }
            for (x, y, h) in [(158., 85., 25.), (237., 262., 31.), (64., 182., 26.)] {
                for j in [-1., 1.] {
                    let at = y + j * 1.3;
                    cord(&mut art, [x, at, h], [x + 17., at, h + 9.], 1.2, BLACK);
                    cord(&mut art, [x, at, 0.], [x, at, h + 0.6], 1.4, SHADE);
                }
            }
        }
        _ => {
            for (a, b, y, h) in [
                (94., 148., 9., 31.),
                (106., 138., 69., 25.),
                (106., 138., 87., 25.),
                (91., 149., 141., 32.),
                (219., 293., 20., 43.),
                (238., 271., 74., 34.),
                (238., 271., 99., 34.),
                (224., 290., 154., 41.),
            ] {
                suspension(&mut art, a, b, y, h);
            }
            for (x, y0, y1, z) in [
                (105., 69., 87., 26.),
                (139., 69., 87., 26.),
                (238., 74., 99., 35.),
                (271., 74., 99., 35.),
            ] {
                art.slab(
                    [x, (y0 + y1) * 0.5, z],
                    [3.6, y1 - y0 + 6., 1.6],
                    0.15,
                    BLACK,
                );
            }
            gantry(&mut art, 373., 20., 141., 31.);
            crown(&mut art, Vec3::new(371., 79., 23.));
        }
    }
    art.scale_xy(2.0);
    g.mount(art, Vec3::ZERO, Quat::IDENTITY, 1.0);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_entire_backdrop_clears_every_crew_and_edited_yard() {
        for name in ["nf_freight", "nf_spillway", "nf_viaduct"] {
            let (mut map, _) = episode::level(name, 0.).unwrap();
            for translation in [Vec2::ZERO, Vec2::new(-804., 263.)] {
                for v in &mut map.vertices {
                    *v += translation;
                }
                let room = dressing(&map);
                assert_eq!(room.is_some(), translation == Vec2::ZERO);
                let frame = horizon(&map, room);
                let sky = frame.landscape();
                let lo = map.vertices.iter().copied().reduce(Vec2::min).unwrap();
                let hi = map.vertices.iter().copied().reduce(Vec2::max).unwrap();
                let foot = map
                    .sectors
                    .iter()
                    .map(|s| s.floor_height)
                    .reduce(f32::min)
                    .unwrap();
                let roof = map
                    .sectors
                    .iter()
                    .map(|s| s.ceiling_height)
                    .reduce(f32::max)
                    .unwrap();
                let floor = lo.extend(foot) - Vec3::splat(1.);
                let ceiling = hi.extend(roof) + Vec3::splat(1.);
                // Checking vertices alone misses long faces that cut a whole
                // court. Every triangle must lie beyond a separating plane.
                for [a, b, c] in sky.triangles() {
                    let min = a.min(b).min(c);
                    let max = a.max(b).max(c);
                    assert!(
                        min.cmpgt(ceiling).any() || max.cmplt(floor).any(),
                        "{name} {room:?}: {min}…{max}"
                    );
                }
                let mid = (floor + ceiling) * 0.5;
                let half = (ceiling - floor).length() * 0.5;
                assert!(
                    sky.pos
                        .iter()
                        .all(|v| Vec3::from_array(*v).distance(mid) + half < SKY_LIMIT)
                );
                let light = frame.moon();
                assert!(light.xyz().distance(mid) - light.w > half);
                assert!(
                    sky.pos
                        .iter()
                        .any(
                            |v| (Vec3::from_array(*v).distance(light.xyz()) - light.w).abs()
                                < 0.005
                        )
                );
            }
        }
    }

    #[test]
    fn every_outdoor_assembly_has_finite_meshes_and_the_correct_light_cache() {
        for (i, name) in ["nf_freight", "nf_spillway", "nf_viaduct"]
            .into_iter()
            .enumerate()
        {
            let (map, f) = episode::level(name, 0.).unwrap();
            let room = Some(i + 4);
            assert_eq!(f.route.platform, Some(i));
            assert_eq!(f.route.boarding_height, [0., 5., 9.][i]);
            assert_eq!(dressing(&map), room);
            let g = architecture(&map, room);
            g.verify();
            horizon(&map, room).landscape().verify();
            assert!(g.pos.len() < 165_000, "{name}: {}", g.pos.len());
            let field = planned_field(i + 4);
            assert!(field.1.is_finite());
            let actual = ground_light::bake(&map, &g, horizon(&map, room).moon().xy());
            assert_eq!(field.1, actual.1);
            assert_eq!(field.0.data, actual.0.data, "{name}");
        }
    }
}
