use crate::config::{CursorRole, MotionConfig};
use std::time::Instant;

#[derive(Debug, Clone, Copy)]
pub struct Ripple {
    pub progress: f32, // 0.0 -> 1.0
    pub active: bool,
}

pub struct MotionEngine {
    pub scale: f32,
    scale_vel: f32,
    pub tilt_deg: f32,
    pub beachball_deg: f32,
    pub left_down: bool,
    pub right_down: bool,
    press_origin: (i32, i32),
    pub is_dragging: bool,
    last_pos: (i32, i32),
    last_tick: Instant,
    pub ripple: Ripple,
}

impl MotionEngine {
    pub fn new(initial_pos: (i32, i32)) -> Self {
        Self {
            scale: 1.0,
            scale_vel: 0.0,
            tilt_deg: 0.0,
            beachball_deg: 0.0,
            left_down: false,
            right_down: false,
            press_origin: initial_pos,
            is_dragging: false,
            last_pos: initial_pos,
            last_tick: Instant::now(),
            ripple: Ripple {
                progress: 0.0,
                active: false,
            },
        }
    }

    pub fn on_button_down(&mut self, is_left: bool, pos: (i32, i32), cfg: &MotionConfig) {
        if is_left {
            self.left_down = true;
            self.press_origin = pos;
            self.is_dragging = false;
        } else {
            self.right_down = true;
        }

        if cfg.enabled && cfg.click_bounce_enabled {
            self.scale_vel -= 2.4;
        }
        if cfg.enabled && cfg.click_ripple_enabled {
            self.ripple = Ripple {
                progress: 0.0,
                active: true,
            };
        }
    }

    pub fn on_button_up(&mut self, is_left: bool, cfg: &MotionConfig) {
        if is_left {
            self.left_down = false;
            self.is_dragging = false;
        } else {
            self.right_down = false;
        }

        if cfg.enabled && cfg.click_bounce_enabled {
            self.scale_vel += 2.8;
        }
    }

    pub fn on_move(&mut self, pos: (i32, i32)) {
        if self.left_down && !self.is_dragging {
            let dx = (pos.0 - self.press_origin.0).abs();
            let dy = (pos.1 - self.press_origin.1).abs();
            if dx * dx + dy * dy >= 16 {
                // > 4px drag threshold
                self.is_dragging = true;
            }
        }
    }

    /// Advances physics by wall-clock delta. Returns `true` if a visual frame should be redrawn.
    pub fn step(&mut self, pos: (i32, i32), role: CursorRole, cfg: &MotionConfig) -> bool {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;

        let dx = (pos.0 - self.last_pos.0) as f32;
        let dy = (pos.1 - self.last_pos.1) as f32;
        let moved = dx != 0.0 || dy != 0.0;
        self.last_pos = pos;

        let mut animating = false;

        // 1. 120fps spinning beachball for Wait & AppStarting
        if matches!(role, CursorRole::Wait | CursorRole::AppStarting) {
            self.beachball_deg = (self.beachball_deg + 360.0 * dt * 1.15) % 360.0;
            animating = true;
        }

        if !cfg.enabled {
            self.scale = 1.0;
            self.scale_vel = 0.0;
            self.tilt_deg = 0.0;
            self.ripple.active = false;
            return moved || animating;
        }

        // 2. Click spring scale bounce
        let target_scale = if cfg.click_bounce_enabled && (self.left_down || self.right_down) {
            cfg.click_scale_min
        } else {
            1.0
        };
        let force = (target_scale - self.scale) * cfg.spring_stiffness;
        let damping = -self.scale_vel * cfg.spring_damping;
        self.scale_vel += (force + damping) * dt;
        self.scale = (self.scale + self.scale_vel * dt).clamp(0.65, 1.25);

        if (self.scale - target_scale).abs() > 0.0015 || self.scale_vel.abs() > 0.004 {
            animating = true;
        } else {
            self.scale = target_scale;
            self.scale_vel = 0.0;
        }

        // 3. Horizontal velocity inertia tilt
        if cfg.velocity_tilt_enabled {
            let vx = dx / dt;
            let max_deg = cfg.velocity_tilt_max_deg.clamp(0.0, 25.0);
            let target_tilt = (vx / 1900.0 * max_deg).clamp(-max_deg, max_deg);
            let lerp_rate = 1.0 - (-18.0 * dt).exp();
            self.tilt_deg += (target_tilt - self.tilt_deg) * lerp_rate;
            if self.tilt_deg.abs() > 0.08 {
                animating = true;
            } else {
                self.tilt_deg = 0.0;
            }
        } else {
            self.tilt_deg = 0.0;
        }

        // 4. Optional click ripple
        if self.ripple.active {
            self.ripple.progress += dt / 0.34;
            if self.ripple.progress >= 1.0 {
                self.ripple.active = false;
                self.ripple.progress = 1.0;
            } else {
                animating = true;
            }
        }

        moved || animating
    }

    pub fn active_hand_press(&self, role: CursorRole, cfg: &MotionConfig) -> bool {
        cfg.enabled && cfg.hand_press_enabled && role == CursorRole::Hand && self.left_down
    }

    pub fn active_drag_fist(&self, role: CursorRole, cfg: &MotionConfig) -> bool {
        cfg.enabled
            && cfg.drag_grab_enabled
            && self.is_dragging
            && !matches!(
                role,
                CursorRole::IBeam
                    | CursorRole::Wait
                    | CursorRole::SizeNs
                    | CursorRole::SizeWe
                    | CursorRole::SizeNwse
                    | CursorRole::SizeNesw
                    | CursorRole::Cross
            )
    }
}
