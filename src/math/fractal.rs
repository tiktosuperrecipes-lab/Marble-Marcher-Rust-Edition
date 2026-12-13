use glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};

pub const FRACTAL_ITERS: usize = 16;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct FractalParams {
    pub scale: f32,
    pub angle1: f32,
    pub angle2: f32,
    pub shift: [f32; 3],
    pub color: [f32; 3],
}

impl Default for FractalParams {
    fn default() -> Self {
        Self {
            scale: 1.0,
            angle1: 1.0,
            angle2: 1.0,
            shift: [1.0, 1.0, 1.0],
            color: [1.0, 1.0, 1.0],
        }
    }
}

impl FractalParams {
    #[inline]
    pub fn shift_vec(self) -> Vec3 {
        Vec3::from_array(self.shift)
    }

    #[inline]
    pub fn color_vec(self) -> Vec3 {
        Vec3::from_array(self.color)
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let s = self.shift_vec().lerp(other.shift_vec(), t);
        let c = self.color_vec().lerp(other.color_vec(), t);
        Self {
            scale: self.scale + (other.scale - self.scale) * t,
            angle1: self.angle1 + (other.angle1 - self.angle1) * t,
            angle2: self.angle2 + (other.angle2 - self.angle2) * t,
            shift: s.to_array(),
            color: c.to_array(),
        }
    }

    /// Acesso indexado (0..=8) para compatibilidade com os cheats originais
    pub fn get(&self, idx: usize) -> f32 {
        match idx {
            0 => self.scale,
            1 => self.angle1,
            2 => self.angle2,
            3 => self.shift[0],
            4 => self.shift[1],
            5 => self.shift[2],
            6 => self.color[0],
            7 => self.color[1],
            8 => self.color[2],
            _ => 0.0,
        }
    }

    pub fn set(&mut self, idx: usize, val: f32) {
        match idx {
            0 => self.scale = val,
            1 => self.angle1 = val,
            2 => self.angle2 = val,
            3 => self.shift[0] = val,
            4 => self.shift[1] = val,
            5 => self.shift[2] = val,
            6 => self.color[0] = val,
            7 => self.color[1] = val,
            8 => self.color[2] = val,
            _ => {}
        }
    }
}

/// Distance Estimator (DE) exato do fractal KIFS/Menger (16 iterações).
/// Otimizado: sin/cos pré-calculados fora do loop para rodar rápido no Zen 3.
#[inline]
pub fn fractal_de(pt: Vec3, params: &FractalParams) -> f32 {
    let scale = params.scale;
    let (s1, c1) = params.angle1.sin_cos();
    let (s2, c2) = params.angle2.sin_cos();
    let shift = params.shift_vec();

    let mut p = Vec4::new(pt.x, pt.y, pt.z, 1.0);

    for _ in 0..FRACTAL_ITERS {
        // absFold
        let mut x = p.x.abs();
        let mut y = p.y.abs();
        let mut z = p.z.abs();

        // rotZ
        let rx = c1 * x + s1 * y;
        let ry = c1 * y - s1 * x;
        x = rx;
        y = ry;

        // mengerFold
        let a = (x - y).min(0.0);
        x -= a;
        y += a;
        let a = (x - z).min(0.0);
        x -= a;
        z += a;
        let a = (y - z).min(0.0);
        y -= a;
        z += a;

        // rotX
        let ry2 = c2 * y + s2 * z;
        let rz2 = c2 * z - s2 * y;
        y = ry2;
        z = rz2;

        // scaleTrans
        p = Vec4::new(x, y, z, p.w) * scale;
        p.x += shift.x;
        p.y += shift.y;
        p.z += shift.z;
    }

    let a = Vec3::new(p.x, p.y, p.z).abs() - Vec3::splat(6.0);
    (a.max_element().min(0.0) + a.max(Vec3::ZERO).length()) / p.w
}

/// Nearest Point (NP) exato: dobra o ponto guardando histórico na stack (0 alocações)
/// e desdobra o ponto mais próximo da caixa [-6, 6]^3 de trás para frente.
pub fn fractal_np(pt: Vec3, params: &FractalParams) -> Vec3 {
    let scale = params.scale;
    let inv_scale = 1.0 / scale;
    let (s1, c1) = params.angle1.sin_cos();
    let (s2, c2) = params.angle2.sin_cos();
    let shift = params.shift_vec();

    let mut hist = [Vec3::ZERO; FRACTAL_ITERS * 2];
    let mut p = pt;

    for i in 0..FRACTAL_ITERS {
        // Histórico antes do absFold
        hist[i * 2] = p;
        let mut x = p.x.abs();
        let mut y = p.y.abs();
        let mut z = p.z.abs();

        // rotZ
        let rx = c1 * x + s1 * y;
        let ry = c1 * y - s1 * x;
        x = rx;
        y = ry;

        // Histórico antes do mengerFold
        hist[i * 2 + 1] = Vec3::new(x, y, z);
        let a = (x - y).min(0.0);
        x -= a;
        y += a;
        let a = (x - z).min(0.0);
        x -= a;
        z += a;
        let a = (y - z).min(0.0);
        y -= a;
        z += a;

        // rotX
        let ry2 = c2 * y + s2 * z;
        let rz2 = c2 * z - s2 * y;
        y = ry2;
        z = rz2;

        // scaleTrans
        p = Vec3::new(x, y, z) * scale + shift;
    }

    // Ponto mais próximo na caixa base [-6, 6]^3
    let mut n = p.clamp(Vec3::splat(-6.0), Vec3::splat(6.0));

    // Desdobra na ordem inversa
    for i in (0..FRACTAL_ITERS).rev() {
        // Desfaz scaleTrans
        n = (n - shift) * inv_scale;

        // Desfaz rotX (ângulo -angle2)
        let ry = c2 * n.y - s2 * n.z;
        let rz = c2 * n.z + s2 * n.y;
        n.y = ry;
        n.z = rz;

        // Desfaz mengerFold
        let ph = hist[i * 2 + 1];
        let mx = ph.x.max(ph.y);
        if ph.x.min(ph.y) < mx.min(ph.z) {
            (n.y, n.z) = (n.z, n.y);
        }
        if mx < ph.z {
            (n.x, n.z) = (n.z, n.x);
        }
        if ph.x < ph.y {
            (n.x, n.y) = (n.y, n.x);
        }

        // Desfaz rotZ (ângulo -angle1)
        let rx = c1 * n.x - s1 * n.y;
        let ry = c1 * n.y + s1 * n.x;
        n.x = rx;
        n.y = ry;

        // Desfaz absFold
        let pa = hist[i * 2];
        if pa.x < 0.0 {
            n.x = -n.x;
        }
        if pa.y < 0.0 {
            n.y = -n.y;
        }
        if pa.z < 0.0 {
            n.z = -n.z;
        }
    }

    n
}
