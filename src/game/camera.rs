use glam::{Mat3, Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const DEFAULT_ZOOM: f32 = 15.0;
pub const ORBIT_SMOOTH: f32 = 0.995;
pub const ZOOM_SMOOTH: f32 = 0.85;
pub const LOOK_SMOOTH: f32 = 0.75;
pub const LOOK_SMOOTH_FREE_CAM: f32 = 0.9;

#[inline]
pub fn mod_pi(a: &mut f32, b: f32) {
    if *a - b > PI {
        *a -= TAU;
    } else if *a - b < -PI {
        *a += TAU;
    }
}

#[derive(Debug, Clone)]
pub struct CameraRig {
    pub mat: Mat4,
    pub look_x: f32,
    pub look_y: f32,
    pub dist: f32,
    pub pos: Vec3,

    pub look_x_smooth: f32,
    pub look_y_smooth: f32,
    pub dist_smooth: f32,
    pub pos_smooth: Vec3,

    /// Base ortonormal local da bolinha (identidade em fases normais, normal da esfera em planetas)
    pub marble_mat: Mat3,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            mat: Mat4::IDENTITY,
            look_x: 0.0,
            look_y: 0.0,
            dist: DEFAULT_ZOOM,
            pos: Vec3::ZERO,
            look_x_smooth: 0.0,
            look_y_smooth: 0.0,
            dist_smooth: DEFAULT_ZOOM,
            pos_smooth: Vec3::ZERO,
            marble_mat: Mat3::IDENTITY,
        }
    }
}

impl CameraRig {
    pub fn snap(&mut self) {
        self.look_x_smooth = self.look_x;
        self.look_y_smooth = self.look_y;
        self.dist_smooth = self.dist;
        self.pos_smooth = self.pos;
        self.rebuild_matrix();
    }

    pub fn rebuild_matrix(&mut self) {
        let rot_y = Mat3::from_rotation_y(self.look_x_smooth);
        let rot_x = Mat3::from_rotation_x(self.look_y_smooth);
        let rot = self.marble_mat * (rot_y * rot_x);

        let mut m = Mat4::from_mat3(rot);
        m.w_axis = self.pos_smooth.extend(1.0);
        self.mat = m;
    }

    pub fn align_planet_basis(&mut self, planet: bool, marble_pos: Vec3) {
        if planet {
            let y = marble_pos.try_normalize().unwrap_or(Vec3::Y);
            let z = -y
                .cross(self.marble_mat.x_axis)
                .try_normalize()
                .unwrap_or(Vec3::Z);
            let x = -z.cross(y).try_normalize().unwrap_or(Vec3::X);
            self.marble_mat = Mat3::from_cols(x, y, z);
        } else {
            self.marble_mat = Mat3::IDENTITY;
        }
    }

    pub fn update_intro(&mut self, timer: u32, screensaver: bool) {
        let t = -2.0 + (timer as f32) * 0.002;
        let dist = if screensaver { 10.0 } else { 8.0 };
        let orbit_pt = Vec3::new(0.0, 3.0, 0.0);
        let perp = Vec3::new(t.sin(), 0.0, t.cos());

        self.pos = orbit_pt + perp * dist;
        self.pos_smooth = self.pos_smooth * 0.9 + self.pos * 0.1;

        self.look_x = perp.x.atan2(perp.z) + if screensaver { 0.0 } else { 0.5 };
        mod_pi(&mut self.look_x_smooth, self.look_x);
        self.look_x_smooth = self.look_x_smooth * 0.9 + self.look_x * 0.1;

        self.look_y = if screensaver { -0.25 } else { -0.41 };
        self.look_y_smooth = self.look_y_smooth * 0.9 + self.look_y * 0.1;

        self.marble_mat = Mat3::IDENTITY;
        self.rebuild_matrix();
    }

    pub fn update_orbit(&mut self, timer: u32, orbit_dist: f32, a: f32) {
        let t = (timer as f32) * 0.005;
        let orbit_pt = Vec3::new(0.0, orbit_dist, 0.0);
        let perp = Vec3::new(t.sin(), 0.0, t.cos());

        self.pos = orbit_pt + perp * (orbit_dist * 2.5);
        self.pos_smooth = self.pos_smooth * ORBIT_SMOOTH + self.pos * (1.0 - ORBIT_SMOOTH);

        self.look_x = self.pos_smooth.x.atan2(self.pos_smooth.z);
        mod_pi(&mut self.look_x_smooth, self.look_x);
        self.look_x_smooth = self.look_x_smooth * (1.0 - a) + self.look_x * a;

        self.look_y = -0.3;
        self.look_y_smooth = self.look_y_smooth * ORBIT_SMOOTH + self.look_y * (1.0 - ORBIT_SMOOTH);

        self.marble_mat = Mat3::IDENTITY;
        self.rebuild_matrix();
    }

    pub fn update_deorbit_blend(
        &mut self,
        timer: u32,
        orbit_dist: f32,
        start_look_x: f32,
        marble_pos: Vec3,
        marble_rad: f32,
        b: f32,
    ) {
        let t = (timer as f32) * 0.005;
        let orbit_pt = Vec3::new(0.0, orbit_dist, 0.0);
        let perp = Vec3::new(t.sin(), 0.0, t.cos());
        let orbit_cam_pos = orbit_pt + perp * (orbit_dist * 2.5);

        self.pos = self.pos * ORBIT_SMOOTH + orbit_cam_pos * (1.0 - ORBIT_SMOOTH);

        self.look_x = self.pos.x.atan2(self.pos.z);
        mod_pi(&mut self.look_x, start_look_x);
        self.look_x_smooth = self.look_x * (1.0 - b) + start_look_x * b;

        self.look_y = -0.3;
        self.look_y_smooth = self.look_y_smooth * ORBIT_SMOOTH + self.look_y * (1.0 - ORBIT_SMOOTH);

        self.rebuild_matrix();

        let rot_cols = Mat3::from_mat4(self.mat);
        let mut marble_cam_pos =
            marble_pos + rot_cols * Vec3::new(0.0, 0.0, marble_rad * self.dist_smooth);
        marble_cam_pos += Vec3::new(0.0, marble_rad * self.dist_smooth * 0.1, 0.0);

        self.pos_smooth = self.pos * (1.0 - b) + marble_cam_pos * b;
        self.mat.w_axis = self.pos_smooth.extend(1.0);

        self.look_x = self.look_x_smooth;
        self.look_y = self.look_y_smooth;
    }

    /// `delta`: x = giro horizontal, y = giro vertical, z = zoom
    pub fn update_follow(
        &mut self,
        delta: Vec3,
        marble_pos: Vec3,
        marble_rad: f32,
        planet: bool,
        free_camera: bool,
        allow_zoom: bool,
    ) {
        let (dx, dy, dz) = (delta.x, delta.y, delta.z);
        if allow_zoom {
            self.dist = (self.dist * 2.0_f32.powf(-dz)).clamp(5.0, 30.0);
        }
        self.dist_smooth = self.dist_smooth * ZOOM_SMOOTH + self.dist * (1.0 - ZOOM_SMOOTH);

        self.look_x += dx;
        self.look_y = (self.look_y + dy).clamp(-FRAC_PI_2, FRAC_PI_2);
        while self.look_x > PI {
            self.look_x -= TAU;
        }
        while self.look_x < -PI {
            self.look_x += TAU;
        }

        let a = if free_camera {
            LOOK_SMOOTH_FREE_CAM
        } else {
            LOOK_SMOOTH
        };
        mod_pi(&mut self.look_x_smooth, self.look_x);
        self.look_x_smooth = self.look_x_smooth * a + self.look_x * (1.0 - a);
        self.look_y_smooth = self.look_y_smooth * a + self.look_y * (1.0 - a);

        self.align_planet_basis(planet, marble_pos);
        self.rebuild_matrix();

        if !free_camera {
            let rot_cols = Mat3::from_mat4(self.mat);
            self.pos = marble_pos + rot_cols * Vec3::new(0.0, 0.0, marble_rad * self.dist_smooth);
            self.pos += self.marble_mat.y_axis * (marble_rad * self.dist_smooth * 0.1);
            self.pos_smooth = self.pos;
        }
        self.mat.w_axis = self.pos_smooth.extend(1.0);
    }

    pub fn move_free_camera(&mut self, move_input: Vec2, marble_rad: f32) {
        let mut dir = move_input;
        let mag2 = dir.length_squared();
        if mag2 > 1.0 {
            dir /= mag2.sqrt();
        }
        let right = self.mat.x_axis.truncate();
        let back = self.mat.z_axis.truncate();
        self.pos += back * (-marble_rad * dir.y * 0.5);
        self.pos += right * (marble_rad * dir.x * 0.5);
        self.pos_smooth = self.pos_smooth * 0.8 + self.pos * 0.2;
    }
}
