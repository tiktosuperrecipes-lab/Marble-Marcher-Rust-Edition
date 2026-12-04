use crate::config::Settings;
use crate::config::settings::MarbleType;
use crate::game::Scene;
use bytemuck::{Pod, Zeroable};

/// Uniforms principais enviados aos Compute Shaders (192 bytes, alinhados em vec4)
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct RaymarchUniforms {
    pub cam_mat: [[f32; 4]; 4],
    pub marble_pos_rad: [f32; 4],   // xyz = iMarblePos, w = iMarbleRad
    pub flag_pos_scale: [f32; 4],   // xyz = iFlagPos,   w = iFlagScale
    pub frac_shift_scale: [f32; 4], // xyz = iFracShift, w = iFracScale
    pub frac_col_exp: [f32; 4],     // xyz = iFracCol,   w = iExposure
    pub frac_trig: [f32; 4],        // x = sin1, y = cos1, z = sin2, w = cos2
    pub ghost_pos_rad: [f32; 4],    // xyz = ghostPos,   w = ghostRad
    pub quality_flags: [u32; 4],    // x = aa, y = max_marches, z = free_cam, w = bit0 thruster | bit1 rubber
    pub render_ctrl: [u32; 4],      // x = checkerboard (0/1), y = frame_parity, z = full_w, w = full_h
}

impl RaymarchUniforms {
    pub fn from_scene(scene: &Scene, settings: &Settings, _render_w: u32, _render_h: u32) -> Self {
        let m_pos = if scene.free_camera {
            [999.0, 999.0, 999.0]
        } else {
            scene.marble.pos.to_array()
        };
        let f_pos = if scene.free_camera {
            [-999.0, -999.0, -999.0]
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

        Self {
            cam_mat: scene.cam.mat.to_cols_array_2d(),
            marble_pos_rad: [m_pos[0], m_pos[1], m_pos[2], scene.marble.rad],
            flag_pos_scale: [f_pos[0], f_pos[1], f_pos[2], f_scale],
            frac_shift_scale: [p.shift[0], p.shift[1], p.shift[2], p.scale],
            frac_col_exp: [p.color[0], p.color[1], p.color[2], scene.exposure],
            frac_trig: [s1, c1, s2, c2],
            ghost_pos_rad: [
                scene.ghost_pos.x,
                scene.ghost_pos.y,
                scene.ghost_pos.z,
                scene.ghost_rad,
            ],
            quality_flags: [
                settings.aa_samples.clamp(1, 4),
                settings.max_marches.clamp(200, 2000),
                u32::from(scene.free_camera),
                flags_w,
            ],
            render_ctrl: [u32::from(settings.checkerboard_mode), 0, 1, 1],
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct BlitUniforms {
    pub checkerboard: u32,
    pub frame_parity: u32,
    pub _pad: [u32; 2],
}