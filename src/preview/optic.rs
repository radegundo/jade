//! The Trestle's turned steel eyepiece is cut out of the existing HUD. Inside
//! the bore the native camera stays live, including occlusion and hit effects.
use super::*;

const X: i32 = W / 2;
const Y: i32 = H / 2;

impl Draw<'_> {
    fn focus_ring(&mut self, left: f32, large: bool) {
        // A turned brass annulus with four scribed quarter marks. Pixel
        // centres match the optical axis between the same four sight pixels.
        let radius = if large { 62 } else { 54 };
        let width = if large { 3. } else { 2. };
        for y in -radius - 4..radius + 4 {
            for x in -radius - 4..radius + 4 {
                let v = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let d = (v.length() - radius as f32).abs();
                if d >= width + 1. {
                    continue;
                }
                let angle = v.x.atan2(-v.y).rem_euclid(std::f32::consts::TAU);
                let tick = v.x.abs().min(v.y.abs()) < 1.;
                let live = angle < left * std::f32::consts::TAU;
                let ink = if tick || d >= width {
                    BLACK
                } else if live {
                    if d < width - 1. { BONE } else { press::HONEY }
                } else if d < 0.65 {
                    EDGE
                } else {
                    continue;
                };
                self.rect(X + x, Y + y, 1, 1, ink);
            }
        }
    }

    fn chamber(&mut self, loaded: bool) {
        // Rim, extractor groove, case, shoulder, neck and tapered bullet.
        // Each step is one pixel high, so the same profile traces the empty socket.
        let x = X + 160;
        for (u, w, half, face) in [
            (0, 2, 5, press::HONEY),
            (2, 1, 4, press::PATINA),
            (3, 12, 5, press::HONEY),
            (15, 1, 4, press::HONEY),
            (16, 3, 3, press::HONEY),
            (19, 1, 3, press::PATINA),
            (20, 3, 3, MOON),
            (23, 2, 2, MOON),
            (25, 2, 1, MOON),
        ] {
            if loaded {
                self.rect(x + u, Y - half, w, 2 * half, face);
            } else {
                self.rect(x + u, Y - half, w, 1, EDGE);
                self.rect(x + u, Y + half - 1, w, 1, EDGE);
            }
        }
        if loaded {
            self.rect(x, Y - 4, 2, 1, BONE);
            self.rect(x + 3, Y - 4, 11, 1, BONE);
            self.rect(x + 16, Y - 2, 3, 1, BONE);
            self.rect(x, Y + 3, 2, 2, press::BRONZE);
            self.rect(x + 3, Y + 3, 12, 2, press::BRONZE);
            self.rect(x + 15, Y + 3, 1, 1, press::BRONZE);
            self.rect(x + 15, Y + 2, 4, 1, press::BRONZE);
            self.rect(x + 20, Y + 1, 3, 2, EDGE);
            self.rect(x + 23, Y + 1, 2, 1, EDGE);
        } else {
            self.rect(x, Y - 5, 1, 10, EDGE);
        }
    }

    pub(super) fn optic(&mut self, f: &Fight, opt: &Options) {
        // Sample pixel centres on both sides of the optical axis. Draw only
        // the exposed spans of each ring, leaving the glass transparent.
        for y in 0..H {
            let dy = (y - Y) as f32 + 0.5;
            let mut last = X;
            let face = match y {
                0..=70 => MIST,
                71..=135 => press::DECK,
                136..=216 => SHADE,
                _ => DUSK,
            };
            for (r, ink) in [
                (168, BLACK),
                (166, SHADE),
                (165, BLACK),
                (157, face),
                (155, DUSK),
                (153, BLACK),
                (150, if y < Y { SHADE } else { MIST }),
                (149, if y < Y { MIST } else { EDGE }),
                (146, BLACK),
            ] {
                let dx = ((r * r) as f32 - dy * dy).max(0.).sqrt().round() as i32;
                self.rect(X - last, y, last - dx, 1, ink);
                self.rect(X + dx, y, last - dx, 1, ink);
                last = dx;
                if dx == 0 {
                    break;
                }
            }
        }

        // Chamfered rail clamps with a slotted pin at each diagonal.
        for s in [-1, 1] {
            let x = |d: i32| if s < 0 { X - 1 - d } else { X + d };
            for v in [-1, 1] {
                let y = if v < 0 { Y - 115 } else { Y + 114 };
                let p = x(114);
                self.disk(p, y, 5, BLACK);
                self.disk(p, y, 4, press::BRONZE);
                self.rect(p - 1, y - 3, 3, 1, press::HONEY);
                self.line(IVec2::new(p - 2, y + 2), IVec2::new(p + 2, y - 2), DUSK);
            }
            self.cut(
                &[
                    (x(156), Y - 20),
                    (x(178), Y - 20),
                    (x(195), Y - 10),
                    (x(195), Y + 9),
                    (x(178), Y + 19),
                    (x(156), Y + 19),
                ],
                DUSK,
            );
            let edge = |a, b| x(a).min(x(b));
            self.rect(edge(156, 178), Y - 20, 23, 2, MIST);
            self.rect(edge(157, 189), Y - 9, 33, 18, BLACK);
            self.rect(edge(155, 157), Y - 12, 3, 24, press::LIVERY);
            for k in 0..3 {
                let d = 161 + 6 * k;
                self.rect(edge(d, d + 2), Y + 12, 3, 5, SHADE);
            }
        }
        self.print(X - 181, Y - 4, "3X", 1, MOON);
        self.chamber(f.supply.mag[6] != 0);

        // Fine black wires above bone edges stay visible over soot and lamps.
        // Leave the centre open for hit ticks and the parry signal.
        let focal = H as f32 * 0.5 / (0.5 * vfx::camera_fov(f, opt)).tan();
        let gap = 12 + (focal * f.rifle_spread()).round() as i32;
        for sign in [-1, 1] {
            let at = |d: i32| if sign < 0 { -d - 1 } else { d };
            let start = at(gap).min(at(146));
            self.rect(X + start, Y - 1, 147 - gap, 2, BLACK);
            self.rect(X - 1, Y + start, 2, 147 - gap, BLACK);
            self.rect(X + start, Y, 147 - gap, 1, MOON);
            self.rect(X, Y + start, 1, 147 - gap, MOON);
            // At full power, one interval spans a 1 m target at 100 m.
            let step =
                (H as f32 * 0.5 * 3.) / (0.5 * PerspectiveProjection::default().fov).tan() * 0.01;
            for k in 2..=10 {
                let notch = (k as f32 * step).round() as i32;
                if notch < gap {
                    continue;
                }
                let d = at(notch);
                let h = if k % 5 == 0 { 7 } else { 3 };
                self.rect(X + d - 1, Y - h, 3, 2 * h, BLACK);
                self.rect(X + d, Y - h + 1, 1, 2 * h - 2, MOON);
                self.rect(X - h, Y + d - 1, 2 * h, 3, BLACK);
                self.rect(X - h + 1, Y + d, 2 * h - 2, 1, MOON);
            }
            let shoulder = at(133).min(at(146));
            self.rect(X + shoulder, Y - 2, 14, 4, BLACK);
            self.rect(X + shoulder, Y - 1, 14, 2, press::LIVERY);
        }
        if f.focus_ring() {
            self.focus_ring(f.flight.focus_left(), opt.prefs.large_sight);
        }
        let r = if opt.prefs.large_sight { 2 } else { 1 };
        self.rect(X - r - 1, Y - r - 1, 2 * r + 2, 2 * r + 2, BLACK);
        self.rect(X - r, Y - r, 2 * r, 2 * r, BONE);
        self.hit_ticks(f, opt.calm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_is_centered_drains_clockwise_and_leaves_the_aim_point_untouched() {
        for palette in EDITIONS {
            for large in [false, true] {
                let mut counts = vec![];
                for left in [1., 0.75, 0.5, 0.25, 0.] {
                    let mut pixels = vec![0u8; (W * H * 4) as usize];
                    Draw(&mut pixels, palette, large).focus_ring(left, large);
                    let mut count = 0;
                    for (i, &ink) in pixels.as_chunks::<4>().0.iter().enumerate() {
                        if ink[3] == 0 {
                            continue;
                        }
                        let x = (i as i32 % W - X) as f32 + 0.5;
                        let y = (i as i32 / W - Y) as f32 + 0.5;
                        let r = if large { 62. } else { 54. };
                        assert!((x.hypot(y) - r).abs() < 4.);
                        if ink == palette.rgba(BONE) {
                            count += 1;
                            if left == 0.5 {
                                assert!(x > 0.);
                            }
                        }
                    }
                    counts.push(count);
                }
                let q = counts[0] / 4;
                assert!(q > 40);
                assert_eq!(counts, vec![4 * q, 3 * q, 2 * q, q, 0]);
            }
        }
    }

    #[test]
    fn trestle_shows_one_seated_round_or_its_hollow_outline_in_every_palette() {
        let mut f = Fight::default();
        f.rack.mounted = 6;
        f.rack.draw = 6;
        f.supply.braced = supply::SETTLE;
        f.supply.limited = true;
        f.supply.reserve[6] = 0;
        assert!(f.scoped());
        for palette in EDITIONS {
            let [full, dry] = [supply::CLIP[6], 0].map(|rounds| {
                f.supply.mag[6] = rounds;
                let mut pixels = vec![0; (W * H * 4) as usize];
                Draw(&mut pixels, palette, false).optic(&f, &Options::default());
                pixels
            });
            // Check the rim, groove, glint, case, shoulder and point in both states.
            for (x, y, live, empty) in [
                (160, 0, press::HONEY, EDGE),
                (162, 0, press::PATINA, BLACK),
                (166, -4, BONE, BLACK),
                (170, -5, press::HONEY, EDGE),
                (170, 0, press::HONEY, BLACK),
                (170, 4, press::BRONZE, EDGE),
                (175, -4, press::HONEY, EDGE),
                (177, -3, press::HONEY, EDGE),
                (181, 0, MOON, BLACK),
                (186, 0, MOON, EDGE),
                (186, -2, BLACK, BLACK),
            ] {
                let i = (((Y + y) * W + X + x) * 4) as usize;
                assert_eq!(&full[i..i + 4], palette.rgba(live), "loaded at {x},{y}");
                assert_eq!(&dry[i..i + 4], palette.rgba(empty), "empty at {x},{y}");
            }
            // Changing the ammo must never change the glass or the 3X scale.
            for (i, (a, b)) in full
                .as_chunks::<4>()
                .0
                .iter()
                .zip(dry.as_chunks::<4>().0)
                .enumerate()
            {
                let x = i as i32 % W - X;
                let y = i as i32 / W - Y;
                if !(157..190).contains(&x) || !(-9..9).contains(&y) {
                    assert_eq!(a, b);
                }
            }
        }
    }

    #[test]
    fn optic_leaves_live_glass_and_one_center_mark_in_every_palette() {
        let f = Fight::default();
        for palette in EDITIONS {
            for large in [false, true] {
                let mut opt = Options::default();
                opt.prefs.large_sight = large;
                let mut pixels = vec![0; (W * H * 4) as usize];
                Draw(&mut pixels, palette, large).optic(&f, &opt);
                let pixel = |x, y| {
                    let i = ((y * W + x) * 4) as usize;
                    &pixels[i..i + 4]
                };
                for (x, y) in [(0, 0), (W - 1, H - 1), (X - 148, Y - 3), (X + 2, Y + 147)] {
                    assert_eq!(pixel(x, y), palette.rgba(BLACK));
                }
                for (x, y) in [
                    (X - 8, Y - 1),
                    (X + 6, Y - 1),
                    (X - 100, Y - 100),
                    (X + 100, Y + 100),
                ] {
                    assert_eq!(pixel(x, y)[3], 0);
                }
                let r = if large { 2 } else { 1 };
                for x in X - r..X + r {
                    for y in Y - r..Y + r {
                        assert_eq!(pixel(x, y), palette.rgba(BONE));
                    }
                }
            }
        }
    }
}
