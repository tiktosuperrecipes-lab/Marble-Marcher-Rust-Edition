use super::camera::{CameraRig, DEFAULT_ZOOM, mod_pi};
use super::physics::{MarbleBody, PhysicsConfig, step_marble_physics};
use crate::config::Settings;
use crate::config::scores::{GhostReplay, GhostSample, Scores};
use crate::math::{FractalParams, Level, LevelSet};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

const FRAME_TRANSITION: u32 = 400;
const FRAME_ORBIT: u32 = 600;
const FRAME_DEORBIT: u32 = 800;
const FRAME_COUNTDOWN: u32 = FRAME_DEORBIT + 3 * 60;
const MUS_SWITCHES: [usize; 4] = [9, 15, 21, 24];
const NUM_LEVELS_MIDPOINT: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CamMode {
    Intro,
    ScreenSaver,
    Orbit,
    DeOrbit,
    Marble,
    Goal,
    Final,
    Midpoint,
}

#[derive(Debug, Default)]
pub struct SceneEvents {
    pub bounce_intensity: f32,
    pub shattered: bool,
    pub goal_reached: bool,
    pub countdown_tick: Option<(u32, bool)>,
    pub music_track: Option<usize>,
}

pub struct Scene {
    pub levels: LevelSet,
    pub cur_level: usize,
    pub level_copy: Level,
    pub cam_mode: CamMode,
    pub cam: CameraRig,
    pub marble: MarbleBody,
    pub flag_pos: Vec3,

    pub frac_params: FractalParams,
    pub frac_params_smooth: FractalParams,

    pub timer: u32,
    pub final_time: u32,
    pub sum_time: u32,
    pub exposure: f32,

    pub is_fullrun: bool,
    pub play_single: bool,
    intro_needs_snap: bool,
    last_countdown_second: Option<u32>,

    pub enable_cheats: bool,
    pub free_camera: bool,
    pub gravity_mode: u8,
    pub param_mod: Option<usize>,
    pub ignore_goal: bool,
    pub hyper_speed: bool,
    pub disable_motion: bool,
    pub zoom_to_scale: bool,

    pub ghost_playback: Option<GhostReplay>,
    pub ghost_recording: Vec<GhostSample>,
    pub ghost_pos: Vec3,
    pub ghost_rad: f32,
}

impl Scene {
    pub fn new(levels: LevelSet) -> Self {
        let level_copy = levels.get(0).clone();
        let mut s = Self {
            levels,
            cur_level: 0,
            level_copy,
            cam_mode: CamMode::Intro,
            cam: CameraRig::default(),
            marble: MarbleBody::default(),
            flag_pos: Vec3::ZERO,
            frac_params: FractalParams::default(),
            frac_params_smooth: FractalParams::default(),
            timer: 0,
            final_time: 0,
            sum_time: 0,
            exposure: 1.0,
            is_fullrun: false,
            play_single: false,
            intro_needs_snap: true,
            last_countdown_second: None,
            enable_cheats: false,
            free_camera: false,
            gravity_mode: 0,
            param_mod: None,
            ignore_goal: false,
            hyper_speed: false,
            disable_motion: false,
            zoom_to_scale: false,
            ghost_playback: None,
            ghost_recording: Vec::new(),
            ghost_pos: Vec3::splat(999.0),
            ghost_rad: 0.0,
        };
        s.cam.snap();
        s
    }

    pub fn set_mode(&mut self, mode: CamMode) {
        let keep_intro_timer = matches!(
            (self.cam_mode, mode),
            (CamMode::Intro, CamMode::ScreenSaver) | (CamMode::ScreenSaver, CamMode::Intro)
        );
        if !keep_intro_timer {
            self.timer = 0;
            self.intro_needs_snap = true;
            self.last_countdown_second = None;
        }
        self.cam_mode = mode;
    }

    pub fn current_music_index(&self) -> usize {
        for (i, &switch_lvl) in MUS_SWITCHES.iter().enumerate() {
            if self.cur_level < switch_lvl {
                return i;
            }
        }
        0
    }

    pub fn countdown_ticks(&self) -> Option<u32> {
        match self.cam_mode {
            CamMode::DeOrbit if self.timer >= FRAME_DEORBIT => Some(self.timer - FRAME_DEORBIT),
            CamMode::Marble => Some(self.timer + 3 * 60),
            CamMode::Goal => Some(self.final_time + 3 * 60),
            _ => None,
        }
    }

    pub fn goal_direction(&self) -> Vec3 {
        let mut delta = self.cam.marble_mat.transpose() * (self.flag_pos - self.marble.pos);
        delta.y = 0.0;
        let goal_dir = (-delta.z).atan2(delta.x);
        let a = self.cam.look_x - goal_dir;
        let b = (self.cam.look_y * 2.0 / PI).abs();
        let d = delta.length() / self.marble.rad.max(1e-6);
        Vec3::new(a, b, d)
    }

    pub fn start_new_game(&mut self, scores: &Scores) {
        self.sum_time = 0;
        self.play_single = false;
        self.reset_cheats();
        let total = self.levels.len();
        self.set_level(scores.start_level(total));
        self.is_fullrun = total > 0 && scores.has_completed(total - 1);
        self.hide_objects();
        self.set_mode(CamMode::Orbit);
    }

    pub fn start_single(&mut self, level: usize) {
        self.play_single = true;
        self.is_fullrun = false;
        self.reset_cheats();
        self.set_level(level);
        self.hide_objects();
        self.set_mode(CamMode::Orbit);
    }

    pub fn start_next_level(&mut self, events: &mut SceneEvents) {
        if self.play_single {
            self.cam_mode = CamMode::Marble;
            self.reset_level();
        } else if self.cur_level + 1 == NUM_LEVELS_MIDPOINT && self.cam_mode != CamMode::Midpoint {
            self.cam_mode = CamMode::Midpoint;
        } else if self.cur_level + 1 >= self.levels.len() {
            self.cam_mode = CamMode::Final;
        } else {
            self.set_level(self.cur_level + 1);
            self.hide_objects();
            self.set_mode(CamMode::Orbit);
            if MUS_SWITCHES.contains(&self.cur_level) {
                events.music_track = Some(self.current_music_index());
            }
        }
    }

    pub fn reset_level(&mut self) {
        if self.cam_mode == CamMode::Marble || self.play_single {
            self.set_mode(CamMode::DeOrbit);
            self.timer = FRAME_DEORBIT;
            self.frac_params = self.level_copy.params;
            self.frac_params_smooth = self.frac_params;
            self.marble.pos = self.level_copy.start_vec();
            self.marble.vel = Vec3::ZERO;
            self.marble.rad = self.level_copy.marble_rad;
            self.marble.coyote_ticks = 0;
            self.marble.jump_cooldown = 0;
            self.marble.thruster_fuel = 1.0;
            self.marble.thruster_active = false;
            self.flag_pos = self.level_copy.end_vec();
            self.cam.marble_mat = glam::Mat3::IDENTITY;
            self.cam.look_x = self.level_copy.start_look_x;
            self.cam.look_x_smooth = self.cam.look_x;
            self.cam.pos = self.cam.pos_smooth;
            self.cam.dist = DEFAULT_ZOOM;
            self.cam.dist_smooth = DEFAULT_ZOOM;
            self.cam.look_y = -0.3;
            self.cam.look_y_smooth = -0.3;
            self.ghost_recording.clear();
            self.ghost_pos = Vec3::splat(999.0);
        }
    }

    pub fn reset_cheats(&mut self) {
        self.enable_cheats = false;
        self.free_camera = false;
        self.gravity_mode = 0;
        self.param_mod = None;
        self.ignore_goal = false;
        self.hyper_speed = false;
        self.disable_motion = false;
        self.zoom_to_scale = false;
    }

    pub fn set_level(&mut self, level: usize) {
        self.cur_level = level.min(self.levels.len().saturating_sub(1));
        self.level_copy = self.levels.get(self.cur_level).clone();
        self.ghost_playback = Scores::load_ghost(self.cur_level);
        self.ghost_recording.clear();
        self.ghost_pos = Vec3::splat(999.0);
        self.marble.thruster_fuel = 1.0;
        self.marble.thruster_active = false;
    }

    pub fn hide_objects(&mut self) {
        self.marble.pos = Vec3::splat(999.0);
        self.marble.vel = Vec3::ZERO;
        self.marble.thruster_active = false;
        self.flag_pos = Vec3::splat(999.0);
        self.ghost_pos = Vec3::splat(999.0);
    }

    pub fn step_tick(
        &mut self,
        move_input: Vec2,
        cam_dx: f32,
        cam_dy: f32,
        cam_dz: f32,
        jump_pressed: bool,
        jump_held: bool,
        thruster_held: bool,
        speedup: bool,
        settings: &Settings,
        scores: &mut Scores,
    ) -> SceneEvents {
        let mut events = SceneEvents::default();

        if self.cam_mode == CamMode::Marble {
            self.step_marble_tick(
                move_input,
                jump_pressed,
                jump_held,
                thruster_held,
                settings,
                scores,
                &mut events,
            );
        } else {
            self.marble.thruster_active = false;
        }

        let iters = if speedup { 5 } else { 1 };
        match self.cam_mode {
            CamMode::Intro => self.step_intro(false),
            CamMode::ScreenSaver => self.step_intro(true),
            CamMode::Orbit => {
                for _ in 0..iters {
                    self.step_orbit();
                    if self.cam_mode != CamMode::Orbit { break; }
                }
            }
            CamMode::DeOrbit => {
                for _ in 0..iters {
                    self.step_deorbit(cam_dx, cam_dy, cam_dz);
                    if self.cam_mode != CamMode::DeOrbit { break; }
                }
            }
            CamMode::Marble => {
                self.step_camera_follow(cam_dx, cam_dy, cam_dz);
                self.timer += 1;
                self.sum_time += 1;
            }
            CamMode::Goal | CamMode::Final | CamMode::Midpoint => {
                for _ in 0..iters {
                    self.step_goal(&mut events);
                    if self.cam_mode != CamMode::Goal { break; }
                }
            }
        }

        if let Some(t) = self.countdown_ticks() {
            if t < 3 * 60 && t % 60 == 0 && self.last_countdown_second != Some(t) {
                self.last_countdown_second = Some(t);
                events.countdown_tick = Some((t, false));
            } else if t == 3 * 60 && self.last_countdown_second != Some(t) {
                self.last_countdown_second = Some(t);
                events.countdown_tick = Some((t, true));
            }
        }

        events
    }

    fn step_marble_tick(
        &mut self,
        move_input: Vec2,
        jump_pressed: bool,
        jump_held: bool,
        thruster_held: bool,
        settings: &Settings,
        scores: &mut Scores,
        events: &mut SceneEvents,
    ) {
        if self.free_camera {
            self.cam.move_free_camera(move_input, self.marble.rad);
            self.marble.thruster_active = false;
        } else {
            let cfg = PhysicsConfig {
                planet: self.level_copy.planet,
                gravity_mode: self.gravity_mode,
                hyper_speed: self.hyper_speed,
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
                move_input,
                jump_pressed,
                jump_held,
                thruster_held,
                &cfg,
            );
            events.shattered = res.shattered;
            events.bounce_intensity = res.bounce_intensity;
        }

        if !self.disable_motion {
            let s = ((self.timer as f32) * 0.015).sin();
            self.frac_params.angle1 = self.level_copy.params.angle1 + self.level_copy.anim_1 * s;
            self.frac_params.angle2 = self.level_copy.params.angle2 + self.level_copy.anim_2 * s;
            self.frac_params.shift[1] = self.level_copy.params.shift[1] + self.level_copy.anim_3 * s;
        }
        self.frac_params_smooth = self.frac_params;

        if self.timer % 2 == 0 {
            self.ghost_recording.push(GhostSample {
                pos: self.marble.pos.to_array(),
                rad: self.marble.rad,
            });
        }
        if settings.enable_ghost && !self.free_camera {
            if let Some(ghost) = &self.ghost_playback {
                let idx = (self.timer / 2) as usize;
                if let Some(sample) = ghost.samples.get(idx) {
                    self.ghost_pos = Vec3::from_array(sample.pos);
                    self.ghost_rad = sample.rad;
                } else {
                    self.ghost_pos = Vec3::splat(999.0);
                }
            }
        } else {
            self.ghost_pos = Vec3::splat(999.0);
        }

        if !self.ignore_goal {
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
                    if !self.enable_cheats && !settings.custom_marble_mode {
                        if scores.update(self.cur_level, self.final_time) {
                            let replay = GhostReplay {
                                level: self.cur_level,
                                total_ticks: self.final_time,
                                samples: self.ghost_recording.clone(),
                            };
                            Scores::save_ghost(&replay);
                            self.ghost_playback = Some(replay);
                        }
                    }
                    self.set_mode(CamMode::Goal);
                    events.goal_reached = true;
                }
            }
        }

        let kill_y = if self.enable_cheats { -999.0 } else { self.level_copy.kill_y };
        if self.marble.pos.y < kill_y {
            self.reset_level();
        }
    }

    fn step_intro(&mut self, ssaver: bool) {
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

    fn step_orbit(&mut self) {
        let mut a = ((self.timer as f32) / (FRAME_TRANSITION as f32)).min(1.0);
        a *= a / (2.0 * a * (a - 1.0) + 1.0);
        self.cam.update_orbit(self.timer, self.level_copy.orbit_dist, a);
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

    fn step_deorbit(&mut self, dx: f32, dy: f32, dz: f32) {
        let raw_b = ((self.timer.saturating_sub(FRAME_ORBIT) as f32)
            / ((FRAME_DEORBIT - FRAME_ORBIT) as f32))
            .min(1.0);
        let b = raw_b * raw_b / (2.0 * raw_b * (raw_b - 1.0) + 1.0);
        self.timer += 1;
        self.sum_time += 1;

        if self.timer > FRAME_DEORBIT + 1 {
            self.step_camera_follow(dx, dy, dz);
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

    fn step_camera_follow(&mut self, dx: f32, dy: f32, dz: f32) {
        if let Some(p_idx) = self.param_mod {
            let new_val = self.level_copy.params.get(p_idx) + dz * 0.01;
            self.level_copy.params.set(p_idx, new_val);
            self.frac_params.set(p_idx, new_val);
            self.frac_params_smooth.set(p_idx, new_val);
        } else if self.zoom_to_scale {
            self.level_copy.marble_rad =
                (self.level_copy.marble_rad * 2.0_f32.powf(-dz)).clamp(0.0006, 0.6);
            self.marble.rad =
                self.marble.rad * 0.85 + self.level_copy.marble_rad * 0.15;
        }

        let allow_zoom = self.param_mod.is_none() && !self.zoom_to_scale;
        self.cam.update_follow(
            dx,
            dy,
            dz,
            self.marble.pos,
            self.marble.rad,
            self.level_copy.planet,
            self.free_camera,
            allow_zoom,
        );
    }

    fn step_goal(&mut self, events: &mut SceneEvents) {
        let t = (self.timer as f32) * 0.01;
        let a = (t / 75.0).min(1.0);
        self.timer += 1;
        if self.cur_level + 1 != NUM_LEVELS_MIDPOINT && self.cur_level + 1 != self.levels.len() {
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