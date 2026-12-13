use super::{CamMode, HIDDEN_POS, Scene, SceneEvents};
use crate::config::Settings;
use crate::config::scores::{GhostReplay, GhostSample, Scores};
use crate::game::physics::{MarbleInput, PhysicsConfig, step_marble_physics};
use glam::Vec3;

impl Scene {
    pub(super) fn step_marble_tick(
        &mut self,
        input: &MarbleInput,
        settings: &Settings,
        scores: &mut Scores,
        events: &mut SceneEvents,
    ) {
        if self.cheats.free_camera {
            self.cam.move_free_camera(input.move_input, self.marble.rad);
            self.marble.thruster_active = false;
        } else {
            let cfg = PhysicsConfig {
                planet: self.level_copy.planet,
                gravity_mode: self.cheats.gravity_mode,
                hyper_speed: self.cheats.hyper_speed,
                marble_type: settings.marble_type,
                custom_mode: settings.custom_marble_mode,
                can_jump: settings.can_jump,
                jump_force: settings.jump_force,
                marble_torque: settings.marble_torque,
                thruster_enabled: settings.thruster_enabled,
                thruster_power: settings.thruster_power,
                thruster_infinite: settings.thruster_infinite,
            };
            let res = step_marble_physics(
                &mut self.marble,
                &self.frac_params_smooth,
                &self.cam.marble_mat,
                self.cam.look_x,
                input,
                &cfg,
            );
            events.shattered = res.shattered;
            events.bounce_intensity = res.bounce_intensity;
        }

        if !self.cheats.disable_motion {
            let s = ((self.timer as f32) * 0.015).sin();
            self.frac_params.angle1 = self.level_copy.params.angle1 + self.level_copy.anim_1 * s;
            self.frac_params.angle2 = self.level_copy.params.angle2 + self.level_copy.anim_2 * s;
            self.frac_params.shift[1] =
                self.level_copy.params.shift[1] + self.level_copy.anim_3 * s;
        }
        self.frac_params_smooth = self.frac_params;

        if self.timer.is_multiple_of(2) {
            self.ghost_recording.push(GhostSample {
                pos: self.marble.pos.to_array(),
                rad: self.marble.rad,
            });
        }
        if settings.enable_ghost && !self.cheats.free_camera {
            if let Some(ghost) = &self.ghost_playback {
                let idx = (self.timer / 2) as usize;
                if let Some(sample) = ghost.samples.get(idx) {
                    self.ghost_pos = Vec3::from_array(sample.pos);
                    self.ghost_rad = sample.rad;
                } else {
                    self.ghost_pos = Vec3::splat(HIDDEN_POS);
                }
            }
        } else {
            self.ghost_pos = Vec3::splat(HIDDEN_POS);
        }

        if !self.cheats.ignore_goal {
            let y_ok = if self.level_copy.planet {
                self.marble.pos.y <= self.flag_pos.y
                    && self.marble.pos.y >= self.flag_pos.y - 7.0 * self.marble.rad
            } else {
                self.marble.pos.y >= self.flag_pos.y
                    && self.marble.pos.y <= self.flag_pos.y + 7.0 * self.marble.rad
            };
            if y_ok {
                let fx = self.marble.pos.x - self.flag_pos.x;
                let fz = self.marble.pos.z - self.flag_pos.z;
                if fx * fx + fz * fz < 6.0 * self.marble.rad * self.marble.rad {
                    self.final_time = self.timer;
                    if !self.cheats.enabled
                        && !settings.custom_marble_mode
                        && scores.update(self.cur_level, self.final_time)
                    {
                        let replay = GhostReplay {
                            level: self.cur_level,
                            total_ticks: self.final_time,
                            samples: std::mem::take(&mut self.ghost_recording),
                        };
                        self.ghost_playback = Some(replay.clone());
                        events.new_ghost = Some(replay);
                    }
                    self.set_mode(CamMode::Goal);
                    events.goal_reached = true;
                }
            }
        }

        let kill_y = if self.cheats.enabled {
            -999.0
        } else {
            self.level_copy.kill_y
        };
        if self.marble.pos.y < kill_y {
            self.reset_level();
        }
    }
}
