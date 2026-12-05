//! Deterministic RNG used by the recovered battle engine. Zero seeds are rejected
//! because the original switches to nondeterministic system randomness for zero.
#[derive(Clone)]
pub struct BattleRng {
    state: [u32; 624],
    position: usize,
}
impl BattleRng {
    pub fn new(seed: u32) -> Option<Self> {
        if seed == 0 {
            return None;
        }
        let mut state = [0; 624];
        state[0] = seed;
        for i in 1..624 {
            let v = state[i - 1] ^ (state[i - 1] >> 30);
            state[i] = 1812433253u32.wrapping_mul(v).wrapping_add(i as u32);
        }
        let mut this = Self {
            state,
            position: 624,
        };
        this.twist();
        Some(this)
    }
    fn twist(&mut self) {
        for i in 0..624 {
            let y = (self.state[i] & 0x80000000) | (self.state[(i + 1) % 624] & 0x7fffffff);
            self.state[i] = self.state[(i + 397) % 624]
                ^ (y >> 1)
                ^ if self.state[i] & 1 != 0 {
                    0x9908b0df
                } else {
                    0
                };
        }
        self.position = 0;
    }
    pub fn rand31(&mut self) -> u32 {
        if self.position >= 624 {
            self.twist()
        }
        let mut y = self.state[self.position];
        self.position += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680;
        y ^= (y << 15) & 0xefc60000;
        y ^= y >> 18;
        y >> 1
    }
    pub fn random(&mut self) -> f64 {
        self.rand31() as f64 / 2147483647.0
    }
    /// Mirrors JS inclusive range, including its rare upper+1 when random()==1.
    pub fn random_range(&mut self, low: i32, high: i32) -> Option<i64> {
        if low > high {
            return None;
        }
        let span = (high as i64 - low as i64 + 1) as f64;
        Some(low as i64 + (self.random() * span).floor() as i64)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_seed_required() {
        assert!(BattleRng::new(0).is_none());
        assert_eq!(BattleRng::new(1).unwrap().rand31(), 1244335972);
        let mut a = BattleRng::new(1).unwrap();
        let mut b = BattleRng::new(1).unwrap();
        for _ in 0..2000 {
            assert_eq!(a.rand31(), b.rand31());
        }
    }
}
