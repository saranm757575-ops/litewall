use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ParticleGpu {
    /// Normalized screen position [0..1, 0..1]
    pub pos: [f32; 2],
    /// Visual radius in pixels & soft alpha [0..1]
    pub radius_alpha: [f32; 2],
    /// Tint color RGB + phase pad
    pub color: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
struct ParticleState {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    base_alpha: f32,
    radius: f32,
    phase: f32,
    twinkle_speed: f32,
    color: [f32; 3],
}

/// Minimal fixed-capacity floating particle field (zero per-frame heap allocations).
pub struct ParticleSystem {
    states: Vec<ParticleState>,
    gpu_instances: Vec<ParticleGpu>,
}

impl ParticleSystem {
    pub fn new(count: usize, seed: u64) -> Self {
        let mut rng = Rng(seed.max(1));
        let mut states = Vec::with_capacity(count);
        let mut gpu_instances = Vec::with_capacity(count);

        for _ in 0..count {
            let depth = rng.next_f32(); // 0 = far/small/slow, 1 = near/larger/faster
            let x = rng.next_f32();
            let y = rng.next_f32();
            let vx = (rng.next_f32() - 0.42) * (0.004 + depth * 0.012);
            let vy = -(0.005 + depth * 0.014); // gentle upward drift
            let radius = 1.6 + depth * 3.4;
            let base_alpha = 0.14 + depth * 0.34;
            let phase = rng.next_f32() * std::f32::consts::TAU;
            let twinkle_speed = 0.4 + rng.next_f32() * 1.1;

            let tint_sel = rng.next_f32();
            let color = if tint_sel < 0.55 {
                [0.86, 0.94, 1.0] // cool starlight white
            } else if tint_sel < 0.82 {
                [0.45, 0.90, 0.88] // soft aurora teal
            } else {
                [0.72, 0.64, 1.0] // soft lavender
            };

            states.push(ParticleState {
                x,
                y,
                vx,
                vy,
                base_alpha,
                radius,
                phase,
                twinkle_speed,
                color,
            });
            gpu_instances.push(ParticleGpu {
                pos: [x, y],
                radius_alpha: [radius, base_alpha],
                color: [color[0], color[1], color[2], 1.0],
            });
        }

        Self {
            states,
            gpu_instances,
        }
    }

    pub fn update(&mut self, dt: f32, time: f32) {
        let dt = dt.clamp(0.0, 0.25);
        for (st, gpu) in self.states.iter_mut().zip(self.gpu_instances.iter_mut()) {
            let sway = (time * 0.35 + st.phase).sin() * 0.004;
            st.x += (st.vx + sway) * dt;
            st.y += st.vy * dt;

            // Wrap seamlessly with slight margin so particles never pop visibly at edges.
            if st.x < -0.04 {
                st.x += 1.08;
            } else if st.x > 1.04 {
                st.x -= 1.08;
            }
            if st.y < -0.04 {
                st.y += 1.08;
            } else if st.y > 1.04 {
                st.y -= 1.08;
            }

            let twinkle = 0.55 + 0.45 * (time * st.twinkle_speed + st.phase).sin();
            gpu.pos = [st.x, st.y];
            gpu.radius_alpha = [st.radius, st.base_alpha * twinkle];
            gpu.color = [st.color[0], st.color[1], st.color[2], 1.0];
        }
    }

    pub fn gpu_slice(&self) -> &[ParticleGpu] {
        &self.gpu_instances
    }

    pub fn len(&self) -> usize {
        self.gpu_instances.len()
    }

    pub fn is_empty(&self) -> bool {
        self.gpu_instances.is_empty()
    }
}

/// Tiny deterministic SplitMix64 PRNG (zero extra crate dependency).
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_wrap_inside_bounds() {
        let mut ps = ParticleSystem::new(32, 42);
        for i in 0..500 {
            ps.update(0.05, i as f32 * 0.05);
        }
        for p in ps.gpu_slice() {
            assert!((-0.05..=1.05).contains(&p.pos[0]));
            assert!((-0.05..=1.05).contains(&p.pos[1]));
            assert!(p.radius_alpha[1] >= 0.0 && p.radius_alpha[1] <= 1.0);
        }
    }
}
