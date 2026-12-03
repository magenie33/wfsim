//! Enemy DamageController shield updates. Source bindings are in MECHANICS §8.
use crate::target::ShieldRecharge;

const HZ: f64 = 60.0;
const DT: f32 = 1.0 / HZ as f32;

#[derive(Clone, Copy, Default)]
pub(super) struct ShieldClock {
    frame: u32,
    delay: f32,
    elapsed: f32,
    fraction: f32,
    stamina: f32,
    blocked_until: f64,
}

#[wfsim_gas_macro::metered]
impl ShieldClock {
    pub(super) fn spawn(at: f64) -> Self {
        Self {
            frame: (at * HZ) as u32,
            stamina: 2.0,
            ..Self::default()
        }
    }

    pub(super) fn damaged(
        &mut self,
        amount: f64,
        maximum: f64,
        empty: bool,
        profile: ShieldRecharge,
    ) {
        self.stamina = (self.stamina - amount as f32 / maximum as f32).max(0.0);
        let delay = if empty {
            profile.max_delay
        } else {
            profile.max_delay + (profile.min_delay - profile.max_delay) * (self.stamina / 2.0)
        };
        self.delay = self.delay.max(delay);
        self.elapsed = 0.0;
    }

    pub(super) fn block(&mut self, until: f64) {
        self.blocked_until = until;
        self.elapsed = 0.0;
    }

    pub(super) fn advance(
        &mut self,
        shield: &mut f64,
        maximum: f64,
        profile: ShieldRecharge,
        at: f64,
    ) {
        let frame = (at * HZ) as u32;
        if self.frame >= frame {
            return;
        }
        if *shield >= maximum {
            self.frame = frame;
            return;
        }
        let base = profile.flat + maximum as f32 * profile.percent;
        if base <= 0.0 {
            self.frame = frame;
            return;
        }
        let acceleration = (maximum as f32 * 0.015) * profile.acceleration_scale;
        // The controller update advances its timer before the recharge virtual
        // call. A positive rate advances it again after the rate query.
        while self.frame < frame {
            self.frame += 1;
            if self.delay > 0.0 {
                self.delay -= DT;
                if self.delay > 0.0 {
                    continue;
                }
            } else {
                self.elapsed += DT;
            }
            if f64::from(self.frame) / HZ < self.blocked_until {
                self.elapsed = 0.0;
                continue;
            }
            let rate = base + acceleration * self.elapsed;
            self.elapsed += DT;
            self.fraction += rate * DT;
            let points = self.fraction as u32;
            self.fraction -= points as f32;
            *shield = (*shield + f64::from(points)).min(maximum);
            if *shield >= maximum {
                self.frame = frame;
                self.elapsed = 0.0;
                break;
            }
        }
    }
}
