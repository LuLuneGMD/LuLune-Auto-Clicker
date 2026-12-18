//! Small, allocation-free random source for timing jitter.
//!
//! xoshiro256** seeded through SplitMix64, with Marsaglia's polar method for
//! normal draws (the second value of each pair is kept for the next call).
//! Statistical quality is far beyond what click jitter needs, and every call is
//! a handful of integer operations.

#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
    spare_normal: Option<f64>,
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Rng {
    /// Deterministic generator: the same seed always gives the same stream.
    pub fn seeded(seed: u64) -> Self {
        let mut sm = seed;
        let mut s = [0u64; 4];
        for word in &mut s {
            *word = splitmix64(&mut sm);
        }
        // An all-zero state is the one fixed point of xoshiro; SplitMix64 cannot
        // produce four zeros in a row, but keep the guarantee explicit.
        if s == [0; 4] {
            s[0] = 1;
        }
        Self { s, spare_normal: None }
    }

    /// Generator seeded from the clock, the process id and a stack address.
    pub fn from_entropy() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678);
        let marker = 0u8;
        let addr = &marker as *const u8 as u64;
        Self::seeded(nanos ^ (u64::from(std::process::id()) << 32) ^ addr.rotate_left(17))
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// Uniform value in `[0, 1)` with 53 bits of precision.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Standard normal draw (mean 0, standard deviation 1).
    pub fn standard_normal(&mut self) -> f64 {
        if let Some(spare) = self.spare_normal.take() {
            return spare;
        }
        loop {
            let u = 2.0 * self.unit() - 1.0;
            let v = 2.0 * self.unit() - 1.0;
            let s = u * u + v * v;
            if s > 0.0 && s < 1.0 {
                let factor = (-2.0 * s.ln() / s).sqrt();
                self.spare_normal = Some(v * factor);
                return u * factor;
            }
        }
    }

    /// Uniform point inside a disk of `radius`, as an `(dx, dy)` offset.
    pub fn in_disk(&mut self, radius: f64) -> (f64, f64) {
        if radius <= 0.0 {
            return (0.0, 0.0);
        }
        let r = radius * self.unit().sqrt();
        let angle = self.unit() * std::f64::consts::TAU;
        (r * angle.cos(), r * angle.sin())
    }
}

#[cfg(test)]
mod tests {
    use super::Rng;

    const N: usize = 400_000;

    #[test]
    fn seeded_streams_are_reproducible() {
        let mut a = Rng::seeded(42);
        let mut b = Rng::seeded(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = Rng::seeded(43);
        assert_ne!(Rng::seeded(42).next_u64(), c.next_u64());
    }

    #[test]
    fn xoshiro_matches_the_reference_output() {
        // Reference values for xoshiro256** with state {1, 2, 3, 4}.
        let mut rng = Rng { s: [1, 2, 3, 4], spare_normal: None };
        let expected = [11520u64, 0, 1509978240, 1215971899390074240];
        for value in expected {
            assert_eq!(rng.next_u64(), value);
        }
    }

    #[test]
    fn unit_is_uniform_on_zero_one() {
        let mut rng = Rng::seeded(7);
        let mut buckets = [0usize; 20];
        let mut sum = 0.0;
        for _ in 0..N {
            let x = rng.unit();
            assert!((0.0..1.0).contains(&x));
            buckets[(x * 20.0) as usize] += 1;
            sum += x;
        }
        assert!((sum / N as f64 - 0.5).abs() < 0.003);
        for count in buckets {
            let expected = N / 20;
            assert!((count as f64 - expected as f64).abs() / (expected as f64) < 0.03);
        }
    }

    #[test]
    fn normal_draws_have_unit_variance_and_the_right_shape() {
        let mut rng = Rng::seeded(11);
        let draws: Vec<f64> = (0..N).map(|_| rng.standard_normal()).collect();
        let mean = draws.iter().sum::<f64>() / N as f64;
        let var = draws.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / N as f64;
        assert!(mean.abs() < 0.01, "mean {mean}");
        assert!((var - 1.0).abs() < 0.01, "variance {var}");
        let within_one = draws.iter().filter(|x| x.abs() <= 1.0).count() as f64 / N as f64;
        let within_two = draws.iter().filter(|x| x.abs() <= 2.0).count() as f64 / N as f64;
        assert!((within_one - 0.6827).abs() < 0.005, "{within_one}");
        assert!((within_two - 0.9545).abs() < 0.004, "{within_two}");
    }

    #[test]
    fn polar_method_keeps_the_spare_for_the_next_call() {
        let mut rng = Rng::seeded(5);
        rng.standard_normal();
        assert!(rng.spare_normal.is_some());
        rng.standard_normal();
        assert!(rng.spare_normal.is_none());
    }

    #[test]
    fn disk_offsets_stay_inside_the_radius_and_cover_it_evenly() {
        let mut rng = Rng::seeded(9);
        let mut inner = 0usize;
        for _ in 0..N {
            let (x, y) = rng.in_disk(10.0);
            let d = (x * x + y * y).sqrt();
            assert!(d <= 10.0 + 1e-9);
            if d <= 10.0 / std::f64::consts::SQRT_2 {
                inner += 1;
            }
        }
        // Half the area of a disk lies within radius r/sqrt(2).
        let share = inner as f64 / N as f64;
        assert!((share - 0.5).abs() < 0.005, "{share}");
        assert_eq!(rng.in_disk(0.0), (0.0, 0.0));
    }
}
