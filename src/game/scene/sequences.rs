use super::{
    CamMode, FRAME_COUNTDOWN, FRAME_DEORBIT, FRAME_ORBIT, FRAME_TRANSITION, NUM_LEVELS_MIDPOINT,
    Scene, SceneEvents,
};
use crate::game::camera::{DEFAULT_ZOOM, mod_pi};
use crate::math::FractalParams;
use glam::Vec3;
use std::f32::consts::PI;

// Sequências de câmera: intro, órbita, aproximação, câmera seguindo a bolinha e gol
impl Scene {
    pub(super) fn step_intro(&mut self, ssaver: bool) {
        self.timer += 1;
        self.cam.update_intro(self.timer - 1, ssaver);

        let t = (self.timer - 1) as f32;
        self.frac_params = FractalParams {
            scale: 1.6,
            angle1: 2.0 + 0.5 * (t * 0.0021).cos(),
            angle2: PI + 0.5 * (t * 0.000287).cos(),
            shift: [
                -4.0 + 0.5 * (t * 0.00161).sin(),
                -1.0 + 0.1 * (t * 0.00123).sin(),
                -1.0 + 0.1 * (t * 0.00137).cos(),
            ],
            color: [-0.2, -0.1, -0.6],
        };
        self.frac_params_smooth = self.frac_params;
        self.hide_objects();

        if self.intro_needs_snap {
            self.cam.snap();
            self.intro_needs_snap = false;
        }
    }

    pub(super) fn step_orbit(&mut self) {
        let mut a = ((self.timer as f32) / (FRAME_TRANSITION as f32)).min(1.0);
        a *= a / (2.0 * a * (a - 1.0) + 1.0);
        self.cam
            .update_orbit(self.timer, self.level_copy.orbit_dist, a);
        self.timer += 1;
        self.sum_time += 1;

        mod_pi(&mut self.frac_params.angle1, self.level_copy.params.angle1);
        mod_pi(&mut self.frac_params.angle2, self.level_copy.params.angle2);
        self.frac_params_smooth = self.frac_params.lerp(self.level_copy.params, a);

        if self.timer >= FRAME_TRANSITION {
            self.marble.pos = self.level_copy.start_vec();
            self.marble.rad = self.level_copy.marble_rad;
            self.flag_pos = self.level_copy.end_vec();
        }
        if self.timer >= FRAME_ORBIT {
            self.frac_params = self.level_copy.params;
            self.cam.look_x = self.cam.look_x_smooth;
            self.cam.pos = self.cam.pos_smooth;
            self.cam.dist = DEFAULT_ZOOM;
            self.cam.dist_smooth = DEFAULT_ZOOM;
            self.cam_mode = CamMode::DeOrbit;
        }
    }

    pub(super) fn step_deorbit(&mut self, cam_delta: Vec3) {
        let raw_b = ((self.timer.saturating_sub(FRAME_ORBIT) as f32)
            / ((FRAME_DEORBIT - FRAME_ORBIT) as f32))
            .min(1.0);
        let b = raw_b * raw_b / (2.0 * raw_b * (raw_b - 1.0) + 1.0);
        self.timer += 1;
        self.sum_time += 1;

        if self.timer > FRAME_DEORBIT + 1 {
            self.step_camera_follow(cam_delta);
        } else {
            self.cam.update_deorbit_blend(
                self.timer - 1,
                self.level_copy.orbit_dist,
                self.level_copy.start_look_x,
                self.marble.pos,
                self.marble.rad,
                b,
            );
        }

        if self.timer > FRAME_COUNTDOWN {
            self.cam_mode = CamMode::Marble;
            self.cam.pos = self.cam.pos_smooth;
            self.timer = 0;
        }
    }

    pub(super) fn step_camera_follow(&mut self, cam_delta: Vec3) {
        let dz = cam_delta.z;
        if let Some(p_idx) = self.cheats.param_mod {
            let new_val = self.level_copy.params.get(p_idx) + dz * 0.01;
            self.level_copy.params.set(p_idx, new_val);
            self.frac_params.set(p_idx, new_val);
            self.frac_params_smooth.set(p_idx, new_val);
        } else if self.cheats.zoom_to_scale {
            self.level_copy.marble_rad =
                (self.level_copy.marble_rad * 2.0_f32.powf(-dz)).clamp(0.0006, 0.6);
            self.marble.rad = self.marble.rad * 0.85 + self.level_copy.marble_rad * 0.15;
        }

        let allow_zoom = self.cheats.param_mod.is_none() && !self.cheats.zoom_to_scale;
        self.cam.update_follow(
            cam_delta,
            self.marble.pos,
            self.marble.rad,
            self.level_copy.planet,
            self.cheats.free_camera,
            allow_zoom,
        );
    }

    pub(super) fn step_goal(&mut self, events: &mut SceneEvents) {
        let t = (self.timer as f32) * 0.01;
        let a = (t / 75.0).min(1.0);
        self.timer += 1;
        if self.cur_level + 1 != NUM_LEVELS_MIDPOINT
            && self.cur_level + 1 != self.levels.campaign_len()
        {
            self.sum_time += 1;
        }

        let flag_dist = self.marble.rad * 6.5;
        let orbit_pt = self.flag_pos + self.cam.marble_mat * Vec3::new(0.0, flag_dist, 0.0);
        let perp = Vec3::new(t.sin(), 0.0, t.cos());
        self.cam.pos = orbit_pt + self.cam.marble_mat * perp * (flag_dist * 3.5);
        self.cam.pos_smooth = self.cam.pos_smooth * (1.0 - a) + self.cam.pos * a;

        self.cam.look_x = perp.x.atan2(perp.z);
        mod_pi(&mut self.cam.look_x_smooth, self.cam.look_x);
        self.cam.look_x_smooth = self.cam.look_x_smooth * (1.0 - a) + self.cam.look_x * a;
        self.cam.look_y = -0.25;
        self.cam.look_y_smooth = self.cam.look_y_smooth * 0.99 + self.cam.look_y * 0.01;
        self.cam.rebuild_matrix();

        self.marble.vel += (orbit_pt - self.marble.pos) * 0.005;
        self.marble.pos += self.marble.vel;
        if self.marble.vel.length() > self.marble.rad * 0.02 {
            self.marble.vel *= 0.95;
        }

        if self.timer > 300 && !matches!(self.cam_mode, CamMode::Final | CamMode::Midpoint) {
            self.start_next_level(events);
        }
    }
}
