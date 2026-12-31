//! Two signal inks for real gains. The world inks remain untouched.
use super::*;

const GREEN: [u8; 3] = [77, 226, 130];
const YELLOW: [u8; 3] = [255, 215, 54];
const CUT: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

impl Draw<'_> {
    pub(super) fn gain_rim(&mut self, f: &Fight, opt: &Options) {
        if f.paused || f.ended() || opt.calm || !opt.prefs.flashes {
            return;
        }
        let life = tail(f.repair_age / 0.48, 1.);
        let rounds = tail(f.supply.ammo_age / 0.42, 1.);
        if life.max(rounds) <= 0. {
            return;
        }
        // Split the two rewards on a diagonal when both land on one tick.
        // The life side follows the hull meter, the brass side the magazine.
        let both = life > 0. && rounds > 0.;
        for y in 0..H {
            let v = y.min(H - 1 - y);
            let strip = if v < 26 { W / 2 } else { 47 };
            for x in 0..strip {
                let d = (x * 9 / 16).min(v).min((x + v - 12) / 2).max(0);
                if d >= 26 {
                    continue;
                }
                let fade = (26 - d) as f32 / 26.;
                let level = (fade * fade * 16.).ceil() as i32;
                if CUT[(y & 3) as usize][(x & 3) as usize] >= level {
                    continue;
                }
                for u in [x, W - 1 - x] {
                    let heal = if both {
                        u - W / 2 < (y - H / 2) / 2
                    } else {
                        life > 0.
                    };
                    let gain = if heal { life } else { rounds };
                    let rgb = if heal { GREEN } else { YELLOW };
                    let alpha = ((if d < 2 { 192. } else { 125. }) * gain) as u8;
                    if alpha == 0 {
                        continue;
                    }
                    let n = ((y * W + u) * 4) as usize;
                    let px = &mut self.0[n..n + 4];
                    // Preserve the opaque socket behind the sight.
                    if px[3] == 255 {
                        for i in 0..3 {
                            px[i] = ((u32::from(px[i]) * u32::from(255 - alpha)
                                + u32::from(rgb[i]) * u32::from(alpha))
                                / 255) as u8;
                        }
                    } else {
                        px.copy_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
                    }
                }
            }
        }
        // Cross and paired cartridges also distinguish the edges without hue.
        for (lit, heal) in [(life, true), (rounds, false)] {
            if lit < 0.24 {
                continue;
            }
            let rgb = if heal { GREEN } else { YELLOW };
            let x = if heal { 16 } else { W - 17 };
            let shape = if heal {
                [0x38, 0x38, 0x38, 0x1ff, 0x1ff, 0x1ff, 0x38, 0x38, 0x38]
            } else {
                [0x44, 0xee, 0xee, 0xee, 0xee, 0xee, 0xee, 0, 0xee]
            };
            self.rect(x - 7, H / 2 - 7, 15, 15, BLACK);
            for (r, mask) in shape.into_iter().enumerate() {
                for c in 0..9 {
                    if mask & (1 << c) != 0 {
                        let n = (((H / 2 - 4 + r as i32) * W + x - 4 + c) * 4) as usize;
                        self.0[n..n + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn painted(f: &Fight, o: &Options) -> [usize; 2] {
        let mut px = vec![0; (W * H * 4) as usize];
        Draw(&mut px, EDITIONS[0], false).gain_rim(f, o);
        let mut count = [0; 2];
        for (n, p) in px.as_chunks::<4>().0.iter().enumerate() {
            if p[3] == 0 {
                continue;
            }
            let (x, y) = (n as i32 % W, n as i32 / W);
            assert!(!(47..W - 47).contains(&x) || !(26..H - 26).contains(&y));
            if p[..3] == GREEN {
                count[0] += 1;
            }
            if p[..3] == YELLOW {
                count[1] += 1;
            }
        }
        count
    }
    #[test]
    fn gains_use_separate_inks_even_when_a_second_message_arrives() {
        let mut f = Fight::default();
        let mut o = Options::default();
        f.repair(20, Vec3::ZERO);
        f.supply.flash(supply::Flash::Dodge, 0);
        assert_eq!(painted(&f, &o), [0, 0]);
        f.hull = 65;
        f.repair(20, Vec3::ZERO);
        let [a, b] = painted(&f, &o);
        assert!(a > 1000 && b == 0);
        f.pay_dodge(Vec3::ZERO);
        f.supply.flash(supply::Flash::Latch, 0);
        assert!(painted(&f, &o).iter().all(|n| *n > 1000));
        f.repair_age = 1.;
        let [a, b] = painted(&f, &o);
        assert!(b > 1000 && a == 0);
        o.prefs.flashes = false;
        assert_eq!(painted(&f, &o), [0, 0]);
        o.prefs.flashes = true;
        o.calm = true;
        assert_eq!(painted(&f, &o), [0, 0]);
        o.calm = false;
        f.supply.ammo_age = 1.;
        assert_eq!(painted(&f, &o), [0, 0]);
    }
}
