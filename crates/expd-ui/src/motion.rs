//! Material 3 Expressive physics-based spring & exit-presence engine (`expd-ui::motion`).
//!
//! - Zero idle CPU: only animate when `is_active()` returns `true`.
//! - Wired live to `MotionScale` (user speed multiplier & reduce-motion toggle).
//! - Dual-spring `MorphSpring`: bouncy `outer` frame + critically damped monotonic `inner` layout.
//! - `Presence<T>` keeps closing surfaces mounted until their exit spring settles, with a
//!   300ms wall-clock DPMS/VT-switch failsafe so surfaces still destroy if frame callbacks pause.

use std::time::{Duration, Instant};

/// Spring stiffness & damping constants for a unit-mass damped harmonic oscillator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringPreset {
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringPreset {
    /// Returns the critically damped companion (`damping = 2 * sqrt(stiffness)`) for monotonic
    /// zero-overshoot motion with matching responsiveness.
    pub fn critically_damped(stiffness: f32) -> Self {
        Self {
            stiffness,
            damping: 2.0 * stiffness.sqrt(),
        }
    }
}

// Material 3 Expressive tokens tuned to match `v2.1.0` `Motion.qml`:
// spatial (expressive bouncy morph/pop) vs effects (critically damped fades).
pub const SPATIAL_FAST: SpringPreset = SpringPreset {
    stiffness: 420.0,
    damping: 26.0,
};
pub const SPATIAL_DEFAULT: SpringPreset = SpringPreset {
    stiffness: 260.0,
    damping: 21.0,
};
pub const SPATIAL_SLOW: SpringPreset = SpringPreset {
    stiffness: 180.0,
    damping: 19.0,
};
pub const EFFECTS_FAST: SpringPreset = SpringPreset {
    stiffness: 450.0,
    damping: 42.4,
};
pub const EFFECTS_DEFAULT: SpringPreset = SpringPreset {
    stiffness: 220.0,
    damping: 29.7,
};

/// Live motion preferences derived from `expd_core::config::MotionConfig`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionScale {
    pub reduce_motion: bool,
    /// Speed multiplier (`1.0` = default, `> 1.0` = faster, `< 1.0` = slower).
    pub speed: f32,
    /// Optional damping override ratio (`1.0` = preset default).
    pub damping_scale: f32,
}

impl Default for MotionScale {
    fn default() -> Self {
        Self {
            reduce_motion: false,
            speed: 1.0,
            damping_scale: 1.0,
        }
    }
}

impl MotionScale {
    pub fn effective_dt(&self, dt: f32) -> f32 {
        (dt * self.speed.clamp(0.25, 4.0)).min(0.05)
    }
}

/// 1D physical spring with sub-stepped symplectic Euler integration (unconditionally stable
/// across 60Hz–240Hz refresh rates).
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
    preset: SpringPreset,
    epsilon: f32,
}

impl Spring {
    pub fn new(initial: f32, preset: SpringPreset) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            preset,
            epsilon: 0.25,
        }
    }

    /// Use tighter epsilon for `[0.0, 1.0]` normalized progress/opacity springs.
    pub fn new_normalized(initial: f32, preset: SpringPreset) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            preset,
            epsilon: 0.001,
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() <= self.epsilon && self.velocity.abs() <= self.epsilon * 2.0
    }

    /// Advance the spring by `dt` seconds. Returns `true` while still moving.
    pub fn step(&mut self, dt: f32, scale: MotionScale) -> bool {
        if scale.reduce_motion {
            self.snap(self.target);
            return false;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let total_dt = scale.effective_dt(dt);
        if total_dt <= 0.0 {
            return true;
        }
        // Sub-step at <= 4ms for crisp high-stiffness accuracy.
        let steps = ((total_dt / 0.004).ceil() as usize).clamp(1, 16);
        let h = total_dt / steps as f32;
        let k = self.preset.stiffness;
        let c = self.preset.damping * scale.damping_scale.clamp(0.5, 2.0);

        for _ in 0..steps {
            let force = -k * (self.value - self.target) - c * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Dual-spring controller for morphing cards (`MorphBox`):
/// - `outer`: bouncy M3 spatial spring driving card frame & clip bounds.
/// - `inner`: strictly monotonic critically damped spring (`damping = 2 * sqrt(k)`) driving child
///   layout width/height so shrink-undershoot never triggers text-wrap flicker!
#[derive(Debug, Clone, Copy)]
pub struct MorphSpring {
    pub outer: Spring,
    pub inner: Spring,
}

impl MorphSpring {
    pub fn new(initial: f32, outer_preset: SpringPreset) -> Self {
        Self {
            outer: Spring::new(initial, outer_preset),
            inner: Spring::new(initial, SpringPreset::critically_damped(outer_preset.stiffness)),
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.outer.set_target(target);
        self.inner.set_target(target);
    }

    pub fn snap(&mut self, value: f32) {
        self.outer.snap(value);
        self.inner.snap(value);
    }

    pub fn outer_value(&self) -> f32 {
        self.outer.value()
    }

    pub fn inner_value(&self) -> f32 {
        self.inner.value()
    }

    pub fn target(&self) -> f32 {
        self.outer.target()
    }

    pub fn is_settled(&self) -> bool {
        self.outer.is_settled() && self.inner.is_settled()
    }

    pub fn step(&mut self, dt: f32, scale: MotionScale) -> bool {
        let a = self.outer.step(dt, scale);
        // Never allow damping_scale < 1.0 to introduce overshoot on the monotonic inner spring.
        let inner_scale = MotionScale {
            damping_scale: scale.damping_scale.max(1.0),
            ..scale
        };
        let b = self.inner.step(dt, inner_scale);
        a || b
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceState {
    Entering,
    Mounted,
    Exiting,
}

/// Lifecycle wrapper that keeps closing overlays/toasts mounted until their exit spring
/// settles, with a wall-clock failsafe (`300ms`) for DPMS/VT-switch paused frame callbacks.
#[derive(Debug, Clone)]
pub struct Presence<T> {
    pub item: T,
    pub state: PresenceState,
    pub progress: Spring,
    exited_at: Option<Instant>,
    exit_failsafe: Duration,
}

impl<T> Presence<T> {
    pub fn enter(item: T, preset: SpringPreset) -> Self {
        let mut progress = Spring::new_normalized(0.0, preset);
        progress.set_target(1.0);
        Self {
            item,
            state: PresenceState::Entering,
            progress,
            exited_at: None,
            exit_failsafe: Duration::from_millis(320),
        }
    }

    pub fn begin_exit(&mut self) {
        if self.state != PresenceState::Exiting {
            self.state = PresenceState::Exiting;
            self.progress.set_target(0.0);
            self.exited_at = Some(Instant::now());
        }
    }

    pub fn reenter(&mut self) {
        self.state = PresenceState::Entering;
        self.progress.set_target(1.0);
        self.exited_at = None;
    }

    pub fn is_animating(&self) -> bool {
        !self.progress.is_settled() || self.state == PresenceState::Exiting
    }

    /// Returns `true` once the item has fully exited (or hit the DPMS failsafe) and should be removed.
    pub fn tick(&mut self, now: Instant, dt: f32, scale: MotionScale) -> bool {
        self.progress.step(dt, scale);
        match self.state {
            PresenceState::Entering => {
                if self.progress.is_settled() {
                    self.state = PresenceState::Mounted;
                }
                false
            }
            PresenceState::Mounted => false,
            PresenceState::Exiting => {
                let failsafe_hit = self
                    .exited_at
                    .is_some_and(|t0| now.saturating_duration_since(t0) >= self.exit_failsafe);
                self.progress.is_settled() || failsafe_hit
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_to_target() {
        let mut s = Spring::new(0.0, SPATIAL_FAST);
        s.set_target(300.0);
        for _ in 0..200 {
            if !s.step(1.0 / 60.0, MotionScale::default()) {
                break;
            }
        }
        assert!(s.is_settled());
        assert!((s.value() - 300.0).abs() < 0.5);
    }

    #[test]
    fn morph_spring_inner_never_undershoots_on_shrink() {
        let mut m = MorphSpring::new(500.0, SPATIAL_DEFAULT);
        m.set_target(356.0);
        for _ in 0..240 {
            m.step(1.0 / 60.0, MotionScale::default());
            assert!(
                m.inner_value() >= 355.9,
                "inner spring undershot target: {}",
                m.inner_value()
            );
        }
        assert!(m.is_settled());
    }

    #[test]
    fn presence_exit_failsafe_triggers_without_frames() {
        let mut p = Presence::enter("shade", EFFECTS_FAST);
        p.begin_exit();
        let future = Instant::now() + Duration::from_millis(400);
        assert!(p.tick(future, 0.0, MotionScale::default()));
    }
}
