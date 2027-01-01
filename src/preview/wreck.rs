//! Only a fatal blow with force left over makes a hold. The hit, score,
//! healing and collision changes are immediate. The picture never owns input.
use super::*;

const TICKS: u8 = 20;
#[derive(Clone, Copy)]
pub(super) struct Exposure {
    pub ticks: u8,
    pub count: usize,
    pub sites: [Vec3; tool::PELLETS],
}

#[derive(Default)]
pub(super) struct Reel {
    pub stills: [Option<Exposure>; 3],
    pub lead: Option<usize>,
    pub elapsed: f32,
    pub serial: u16,
    pub released: u32,
}

impl Reel {
    pub fn held(&self, i: usize) -> bool {
        self.stills[i].is_some()
    }
    pub fn expose(&mut self, i: usize, sites: &[Vec3]) {
        let mut impact = Exposure {
            ticks: 0,
            count: sites.len(),
            sites: [Vec3::ZERO; tool::PELLETS],
        };
        impact.sites[..sites.len()].copy_from_slice(sites);
        self.stills[i] = Some(impact);
        // Several kills in the same fan break independently but get only
        // one screen cut. Never prolong a hold with another explosion.
        if self.serial == 0 || self.elapsed >= 0.46 {
            self.lead = Some(i);
            self.elapsed = 0.;
            self.serial = self.serial.wrapping_add(1).max(1);
        }
    }
    pub fn advance(&mut self, real: f32) {
        self.elapsed = (self.elapsed + real).min(1.);
    }
}

impl Fight {
    pub(super) fn blows(&mut self, i: usize, d: f32, count: usize) {
        for left in (0..count).rev() {
            if left == 0 {
                self.strike(i, d);
            } else {
                self.damage_at(i, d, &[self.contact[i]]);
            }
            if self.hp[i] == 0 {
                break;
            }
        }
    }
    pub(super) fn shatter(&mut self, i: usize) {
        if let Some(slot) = self.emitter.get_mut(self.cues.len()) {
            *slot = i as u8;
        }
        self.cues.push(Cue::Break);
        self.fx.burst(
            self.centers[i],
            self.serial.wrapping_add(17),
            fx::Kind::Shatter,
        );
    }
    pub(super) fn break_apart(&mut self) {
        for i in 0..3 {
            let Some(still) = &mut self.wreck.stills[i] else {
                continue;
            };
            still.ticks += 1;
            if still.ticks < TICKS {
                continue;
            }
            // Lift the stored contact points off the shell as the main
            // casting breaks. Leave space in the shared spark pool.
            for (j, &point) in still.sites[..still.count].iter().step_by(4).enumerate() {
                self.fx.burst(
                    point,
                    self.serial.wrapping_add(j as u32 + 29),
                    fx::Kind::Hit,
                );
            }
            self.wreck.stills[i] = None;
            self.wreck.released = self.wreck.released.saturating_add(1);
            self.shatter(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn volley(hp: u8, n: usize) -> Fight {
        let mut f = Fight {
            hp: [hp, 3, 3],
            ..default()
        };
        f.pellet_hits(std::array::from_fn(|j| {
            (j < n).then_some((0, 10., Vec3::X * j as f32, j as u32))
        }));
        f
    }
    #[test]
    fn only_a_spare_damage_group_can_expose_a_machine() {
        for hp in 1..=4 {
            for n in 0..=9 {
                let f = volley(hp, n);
                assert_eq!(f.hp[0], hp.saturating_sub(n.div_ceil(3) as u8));
                assert_eq!(f.wreck.held(0), n > 3 * hp as usize);
                if let Some(s) = f.wreck.stills[0] {
                    assert_eq!(s.count, n);
                    for (j, &p) in s.sites[..n].iter().enumerate() {
                        assert_eq!(p, Vec3::X * j as f32);
                    }
                }
            }
        }
    }
    #[test]
    fn the_crossfire_stays_separate_and_only_one_cut_plays() {
        let mut f = Fight {
            hp: [1, 1, 1],
            ..default()
        };
        f.pellet_hits(std::array::from_fn(|j| {
            Some((j % 2, 20., Vec3::Y * j as f32, j as u32))
        }));
        assert_eq!(f.wreck.lead, Some(0));
        assert_eq!(f.wreck.serial, 1);
        for (i, pending) in f.wreck.stills[..2].iter().enumerate() {
            let s = pending.unwrap();
            assert_eq!(s.count, 5 - i);
            for (j, &p) in s.sites[..s.count].iter().enumerate() {
                assert_eq!(p, Vec3::Y * (2 * j + i) as f32);
            }
        }
        f.strike(2, 20.);
        assert!(f.ended());
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Break).count(), 1);
        for _ in 0..TICKS {
            f.feedback(Vec3::ZERO);
        }
        assert_eq!(f.wreck.released, 2);
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Break).count(), 3);
    }
    #[test]
    fn holds_do_not_delay_kills_healing_or_lock_a_second_hit() {
        let mut f = Fight {
            hull: 55,
            ..default()
        };
        f.contact[0] = Vec3::X;
        f.blows(0, 6., 4);
        assert!(!f.active(0));
        assert_eq!(f.hull, 75);
        assert_eq!(f.wreck.stills[0].unwrap().count, 1);
        f.blows(0, 6., 5);
        for _ in 1..TICKS {
            f.feedback(Vec3::ZERO);
            assert!(f.wreck.held(0));
            assert_eq!(f.busted[0], 0.);
            assert!(!f.cues.contains(&Cue::Break));
        }
        f.feedback(Vec3::ZERO);
        assert_eq!(f.wreck.released, 1);
        assert!(!f.wreck.held(0));
        assert_eq!(f.busted[0], DT);
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Break).count(), 1);
        f.wreck.advance(0.5);
        f.blows(1, 16., 4);
        assert_eq!(f.wreck.lead, Some(1));
        assert_eq!(f.hull, 75);
    }
}
