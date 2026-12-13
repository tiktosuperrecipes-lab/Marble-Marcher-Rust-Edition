mod marble;
mod sequences;

use crate::config::Settings;
use crate::config::scores::{GhostReplay, GhostSample, Scores};
use crate::game::camera::{CameraRig, DEFAULT_ZOOM};
use crate::game::cheats::Cheats;
use crate::game::physics::{MarbleBody, MarbleInput};
use crate::math::{FractalParams, Level, LevelSet};
use glam::{Mat3, Mat4, Quat, Vec3};
use std::f32::consts::PI;

const FRAME_TRANSITION: u32 = 400;
const FRAME_ORBIT: u32 = 600;
const FRAME_DEORBIT: u32 = 800;
const FRAME_COUNTDOWN: u32 = FRAME_DEORBIT + 3 * 60;
const MUS_SWITCHES: [usize; 4] = [9, 15, 21, 24];
const NUM_LEVELS_MIDPOINT: usize = 15;
/// Coordenada usada para esconder objetos (bolinha, bandeira, ghost) fora da cena
pub const HIDDEN_POS: f32 = 999.0;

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
    /// Novo recorde: replay a ser gravado em disco fora do tick de física
    pub new_ghost: Option<GhostReplay>,
}

/// Input do jogador para um tick fixo de 60Hz
#[derive(Debug, Clone, Copy, Default)]
pub struct TickInput {
    pub marble: MarbleInput,
    /// x = giro horizontal, y = giro vertical, z = zoom
    pub cam_delta: Vec3,
    /// Acelera as animações de órbita/gol (botão esquerdo / A)
    pub speedup: bool,
}

/// Estado interpolado entre o tick anterior e o atual, usado só na renderização
pub struct RenderView {
    pub cam_mat: Mat4,
    pub marble_pos: Vec3,
    pub ghost_pos: Vec3,
}

pub struct Scene {
    pub levels: LevelSet,
    pub cur_level: usize,
    pub level_copy: Level,
    pub cam_mode: CamMode,
    pub cam: CameraRig,
    pub marble: MarbleBody,
    pub flag_pos: Vec3,

    frac_params: FractalParams,
    pub frac_params_smooth: FractalParams,

    timer: u32,
    final_time: u32,
    pub sum_time: u32,
    pub exposure: f32,

    pub is_fullrun: bool,
    pub play_single: bool,
    intro_needs_snap: bool,
    last_countdown_second: Option<u32>,

    pub cheats: Cheats,

    ghost_playback: Option<GhostReplay>,
    ghost_recording: Vec<GhostSample>,
    ghost_pos: Vec3,
    pub ghost_rad: f32,

    prev_cam_mat: Mat4,
    prev_marble_pos: Vec3,
    prev_ghost_pos: Vec3,
    interp_snap: bool,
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
            cheats: Cheats::default(),
            ghost_playback: None,
            ghost_recording: Vec::new(),
            ghost_pos: Vec3::splat(HIDDEN_POS),
            ghost_rad: 0.0,
            prev_cam_mat: Mat4::IDENTITY,
            prev_marble_pos: Vec3::splat(HIDDEN_POS),
            prev_ghost_pos: Vec3::splat(HIDDEN_POS),
            interp_snap: true,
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
        self.interp_snap = true;
    }

    /// Guarda o estado atual como "anterior" antes de um tick de física
    pub fn store_prev(&mut self) {
        self.prev_cam_mat = self.cam.mat;
        self.prev_marble_pos = self.marble.pos;
        self.prev_ghost_pos = self.ghost_pos;
        self.interp_snap = false;
    }

    /// Interpola entre o tick anterior e o atual (alpha em 0..=1)
    pub fn render_view(&self, alpha: f32) -> RenderView {
        if self.interp_snap {
            return RenderView {
                cam_mat: self.cam.mat,
                marble_pos: self.marble.pos,
                ghost_pos: self.ghost_pos,
            };
        }
        let a = alpha.clamp(0.0, 1.0);
        let r0 = Quat::from_mat3(&Mat3::from_mat4(self.prev_cam_mat));
        let r1 = Quat::from_mat3(&Mat3::from_mat4(self.cam.mat));
        let t0 = self.prev_cam_mat.w_axis.truncate();
        let t1 = self.cam.mat.w_axis.truncate();
        RenderView {
            cam_mat: Mat4::from_rotation_translation(r0.slerp(r1, a).normalize(), t0.lerp(t1, a)),
            marble_pos: lerp_visible(self.prev_marble_pos, self.marble.pos, a),
            ghost_pos: lerp_visible(self.prev_ghost_pos, self.ghost_pos, a),
        }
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
        let total = self.levels.campaign_len();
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
        } else if self.cur_level + 1 >= self.levels.campaign_len() {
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
            self.ghost_pos = Vec3::splat(HIDDEN_POS);
            self.interp_snap = true;
        }
    }

    pub fn reset_cheats(&mut self) {
        self.cheats = Cheats::default();
    }

    /// Troca a cor do fractal na fase atual (cheat C)
    pub fn set_fractal_color(&mut self, color: [f32; 3]) {
        self.level_copy.params.color = color;
        self.frac_params.color = color;
        self.frac_params_smooth.color = color;
    }

    /// Aplica imediatamente os parâmetros editados de `level_copy` ao fractal visível
    pub fn apply_level_params(&mut self) {
        self.frac_params = self.level_copy.params;
        self.frac_params_smooth = self.level_copy.params;
    }

    pub fn set_level(&mut self, level: usize) {
        self.cur_level = level.min(self.levels.len().saturating_sub(1));
        self.level_copy = self.levels.get(self.cur_level).clone();
        self.ghost_playback = Scores::load_ghost(self.cur_level);
        self.ghost_recording.clear();
        self.ghost_pos = Vec3::splat(HIDDEN_POS);
        self.marble.thruster_fuel = 1.0;
        self.marble.thruster_active = false;
    }

    pub fn hide_objects(&mut self) {
        self.marble.pos = Vec3::splat(HIDDEN_POS);
        self.marble.vel = Vec3::ZERO;
        self.marble.thruster_active = false;
        self.flag_pos = Vec3::splat(HIDDEN_POS);
        self.ghost_pos = Vec3::splat(HIDDEN_POS);
    }

    pub fn step_tick(
        &mut self,
        input: &TickInput,
        settings: &Settings,
        scores: &mut Scores,
    ) -> SceneEvents {
        let mut events = SceneEvents::default();

        if self.cam_mode == CamMode::Marble {
            self.step_marble_tick(&input.marble, settings, scores, &mut events);
        } else {
            self.marble.thruster_active = false;
        }

        let iters = if input.speedup { 5 } else { 1 };
        match self.cam_mode {
            CamMode::Intro => self.step_intro(false),
            CamMode::ScreenSaver => self.step_intro(true),
            CamMode::Orbit => {
                for _ in 0..iters {
                    self.step_orbit();
                    if self.cam_mode != CamMode::Orbit {
                        break;
                    }
                }
            }
            CamMode::DeOrbit => {
                for _ in 0..iters {
                    self.step_deorbit(input.cam_delta);
                    if self.cam_mode != CamMode::DeOrbit {
                        break;
                    }
                }
            }
            CamMode::Marble => {
                self.step_camera_follow(input.cam_delta);
                self.timer += 1;
                self.sum_time += 1;
            }
            CamMode::Goal | CamMode::Final | CamMode::Midpoint => {
                for _ in 0..iters {
                    self.step_goal(&mut events);
                    if self.cam_mode != CamMode::Goal {
                        break;
                    }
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
}

/// Interpola posições, sem interpolar quando um dos lados está escondido (HIDDEN_POS)
fn lerp_visible(prev: Vec3, cur: Vec3, t: f32) -> Vec3 {
    let hidden = |v: Vec3| v.abs().max_element() >= HIDDEN_POS - 1.0;
    if hidden(prev) || hidden(cur) {
        cur
    } else {
        prev.lerp(cur, t)
    }
}
