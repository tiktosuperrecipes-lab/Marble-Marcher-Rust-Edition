use crate::config::Settings;
use crate::config::settings::{GiQuality, MarbleType};
use crate::game::Scene;
use crate::game::scene::HIDDEN_POS;
use bytemuck::{Pod, Zeroable};

/// Uniforms principais enviados aos Compute Shaders (288 bytes, alinhados em vec4)
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct RaymarchUniforms {
    pub cam_mat: [[f32; 4]; 4],
    pub marble_pos_rad: [f32; 4],    // xyz = iMarblePos, w = iMarbleRad
    pub flag_pos_scale: [f32; 4],    // xyz = iFlagPos,   w = iFlagScale
    pub frac_shift_scale: [f32; 4],  // xyz = iFracShift, w = iFracScale
    pub frac_col_exp: [f32; 4],      // xyz = iFracCol,   w = iExposure
    pub frac_trig: [f32; 4],         // x = sin1, y = cos1, z = sin2, w = cos2
    pub ghost_pos_rad: [f32; 4],     // xyz = ghostPos,   w = ghostRad
    pub quality_flags: [u32; 4], // x = aa, y = max_marches, z = free_cam, w = bit0 thruster | bit1 rubber
    pub render_ctrl: [u32; 4],   // x = checkerboard (0/1), y = frame_parity, z = full_w, w = full_h
    pub prev_cam_mat: [[f32; 4]; 4], // câmera do frame anterior (preenchida no pipeline)
    pub gi_ctrl: [u32; 4], // x = nível RTGI, y = frame_index, z = passos do raio, w = passos da sombra
    pub gi_params: [f32; 4], // x = histórico máx., y = reset, z = cone, w = intensidade
}

impl RaymarchUniforms {
    /// `alpha`: fração (0..=1) entre o tick de física anterior e o atual, para interpolação
    pub fn from_scene(scene: &Scene, settings: &Settings, alpha: f32) -> Self {
        let view = scene.render_view(alpha);
        let m_pos = if scene.cheats.free_camera {
            [HIDDEN_POS; 3]
        } else {
            view.marble_pos.to_array()
        };
        let f_pos = if scene.cheats.free_camera {
            [-HIDDEN_POS; 3]
        } else {
            scene.flag_pos.to_array()
        };
        let f_scale = if scene.level_copy.planet {
            -scene.marble.rad
        } else {
            scene.marble.rad
        };

        let p = &scene.frac_params_smooth;
        let (s1, c1) = p.angle1.sin_cos();
        let (s2, c2) = p.angle2.sin_cos();
        let flags_w = u32::from(scene.marble.thruster_active)
            | (u32::from(settings.marble_type == MarbleType::Rubber) << 1);

        // (passos do raio, passos da sombra, cone de precisão, frames máx. no histórico)
        let (steps, shadow_steps, cone, max_history) = match settings.gi_quality {
            GiQuality::Off => (0, 0, 0.0, 1.0),
            GiQuality::Low => (40, 0, 0.012, 24.0),
            GiQuality::Medium => (64, 24, 0.006, 32.0),
            GiQuality::High => (96, 48, 0.003, 48.0),
        };

        Self {
            cam_mat: view.cam_mat.to_cols_array_2d(),
            marble_pos_rad: [m_pos[0], m_pos[1], m_pos[2], scene.marble.rad],
            flag_pos_scale: [f_pos[0], f_pos[1], f_pos[2], f_scale],
            frac_shift_scale: [p.shift[0], p.shift[1], p.shift[2], p.scale],
            frac_col_exp: [p.color[0], p.color[1], p.color[2], scene.exposure],
            frac_trig: [s1, c1, s2, c2],
            ghost_pos_rad: [
                view.ghost_pos.x,
                view.ghost_pos.y,
                view.ghost_pos.z,
                scene.ghost_rad,
            ],
            quality_flags: [
                settings.aa_samples.clamp(1, 4),
                settings.max_marches.clamp(200, 2000),
                u32::from(scene.cheats.free_camera),
                flags_w,
            ],
            render_ctrl: [u32::from(settings.checkerboard_mode), 0, 0, 0],
            prev_cam_mat: view.cam_mat.to_cols_array_2d(),
            gi_ctrl: [settings.gi_quality.level(), 0, steps, shadow_steps],
            gi_params: [max_history, 0.0, cone, settings.gi_strength],
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct BlitUniforms {
    pub checkerboard: u32,
    pub frame_parity: u32,
    pub gi_enabled: u32,
    pub _pad: u32,
    pub gi_scale: [f32; 4], // x = intensidade do GI * exposição
}
