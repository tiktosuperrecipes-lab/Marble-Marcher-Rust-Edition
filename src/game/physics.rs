use crate::config::settings::MarbleType;
use crate::math::{FractalParams, fractal_de, fractal_np};
use glam::{Mat3, Vec2, Vec3};

pub const GROUND_FORCE: f32 = 0.008;
pub const AIR_FORCE: f32 = 0.004;
pub const GROUND_FRICTION: f32 = 0.99;
pub const AIR_FRICTION: f32 = 0.995;
pub const NUM_PHYS_STEPS: usize = 6;
pub const MARBLE_BOUNCE: f32 = 1.2;
pub const GRAVITY: f32 = 0.005;
pub const GROUND_RATIO: f32 = 1.15;

#[derive(Debug, Clone)]
pub struct MarbleBody {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rad: f32,
    pub on_ground: bool,
    pub jump_cooldown: u32,
    pub coyote_ticks: u32,
    pub thruster_fuel: f32,
    pub thruster_active: bool,
}

impl Default for MarbleBody {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            rad: 1.0,
            on_ground: false,
            jump_cooldown: 0,
            coyote_ticks: 0,
            thruster_fuel: 1.0,
            thruster_active: false,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PhysicsResult {
    pub on_ground: bool,
    pub shattered: bool,
    pub bounce_intensity: f32,
    pub jumped: bool,
}

/// Comandos do jogador para um tick de física
#[derive(Debug, Clone, Copy, Default)]
pub struct MarbleInput {
    pub move_input: Vec2,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub thruster_held: bool,
}

pub struct PhysicsConfig {
    pub planet: bool,
    pub gravity_mode: u8,
    pub hyper_speed: bool,
    pub marble_type: MarbleType,
    pub custom_mode: bool,
    pub can_jump: bool,
    pub jump_force: f32,
    pub marble_torque: f32,
    pub thruster_enabled: bool,
    pub thruster_power: f32,
    pub thruster_infinite: bool,
}

/// Executa um tick de física (60Hz fixo) para Vidro Clássico ou Borracha Amortecida.
pub fn step_marble_physics(
    body: &mut MarbleBody,
    frac_params: &FractalParams,
    marble_mat: &Mat3,
    cam_look_x: f32,
    input: &MarbleInput,
    cfg: &PhysicsConfig,
) -> PhysicsResult {
    let mut result = PhysicsResult::default();

    let mut dir = input.move_input;
    let mag2 = dir.length_squared();
    if mag2 > 1.0 {
        dir /= mag2.sqrt();
    }

    if body.jump_cooldown > 0 {
        body.jump_cooldown -= 1;
    }

    let local_up = if cfg.planet {
        body.pos.try_normalize().unwrap_or(Vec3::Y)
    } else {
        Vec3::Y
    };

    let falling_with_space = input.jump_held
        && !body.on_ground
        && body.jump_cooldown == 0
        && body.vel.dot(local_up) < -0.015 * body.rad;
    let wants_thrust =
        cfg.custom_mode && cfg.thruster_enabled && (input.thruster_held || falling_with_space);
    let has_fuel = cfg.thruster_infinite || body.thruster_fuel > 0.001;
    let thrusting = wants_thrust && has_fuel;
    body.thruster_active = thrusting;

    let mut on_ground = false;
    let mut max_delta_v = 0.0_f32;
    let mut shattered = false;

    for _ in 0..NUM_PHYS_STEPS {
        let mut force = body.rad * GRAVITY / (NUM_PHYS_STEPS as f32);
        match cfg.gravity_mode {
            1 => force *= 0.25,
            2 => force *= 4.0,
            _ => {}
        }

        let step_up = if cfg.planet {
            body.pos.try_normalize().unwrap_or(Vec3::Y)
        } else {
            Vec3::Y
        };
        body.vel -= step_up * force;

        if thrusting {
            body.vel += step_up * (force * cfg.thruster_power);
            let v_up = body.vel.dot(step_up);
            if v_up < 0.0 {
                let brake = (0.045 * cfg.thruster_power / (NUM_PHYS_STEPS as f32)).min(0.25);
                body.vel -= step_up * (v_up * brake);
            }
        }

        body.pos += body.vel / (NUM_PHYS_STEPS as f32);

        let step_col = match cfg.marble_type {
            MarbleType::Glass => collide_glass(body, frac_params, &mut max_delta_v),
            MarbleType::Rubber => collide_rubber(body, frac_params, &mut max_delta_v),
        };
        if step_col.shattered {
            shattered = true;
            on_ground = false;
            break;
        }
        on_ground |= step_col.grounded;
    }

    body.on_ground = on_ground;
    if on_ground {
        body.coyote_ticks = 6;
    } else if body.coyote_ticks > 0 {
        body.coyote_ticks -= 1;
    }

    if cfg.thruster_infinite {
        body.thruster_fuel = 1.0;
    } else if thrusting {
        body.thruster_fuel = (body.thruster_fuel - 1.0 / (60.0 * 3.0)).max(0.0);
    } else if on_ground {
        body.thruster_fuel = (body.thruster_fuel + 1.0 / (60.0 * 1.1)).min(1.0);
    }

    result.on_ground = on_ground;
    result.shattered = shattered;
    let raw_intensity = max_delta_v / body.rad.max(1e-6);
    result.bounce_intensity = match cfg.marble_type {
        MarbleType::Glass => raw_intensity,
        MarbleType::Rubber => raw_intensity * 0.45,
    };

    if shattered {
        body.thruster_active = false;
        return result;
    }

    if cfg.custom_mode
        && cfg.can_jump
        && body.coyote_ticks > 0
        && input.jump_pressed
        && body.jump_cooldown == 0
    {
        let up = marble_mat.y_axis;
        body.vel += up * (body.rad * 0.13 * cfg.jump_force);
        body.coyote_ticks = 0;
        body.jump_cooldown = 12;
        result.jumped = true;
    }

    let torque = if cfg.custom_mode {
        cfg.marble_torque
    } else {
        1.0
    };
    let grip_mul = match cfg.marble_type {
        MarbleType::Glass => 1.0,
        MarbleType::Rubber => 1.15,
    };
    let mut f = body.rad * torque * grip_mul * if on_ground { GROUND_FORCE } else { AIR_FORCE };
    if cfg.hyper_speed {
        f *= 4.0;
    }
    let (sn, cs) = cam_look_x.sin_cos();
    let local_force = Vec3::new(dir.x * cs - dir.y * sn, 0.0, -dir.y * cs - dir.x * sn);
    body.vel += (*marble_mat * local_force) * f;

    let ground_fric = match cfg.marble_type {
        MarbleType::Glass => GROUND_FRICTION,
        MarbleType::Rubber => 0.985,
    };
    body.vel *= if on_ground { ground_fric } else { AIR_FRICTION };

    result
}

struct CollisionStep {
    grounded: bool,
    shattered: bool,
}

fn collide_glass(
    body: &mut MarbleBody,
    frac_params: &FractalParams,
    delta_v: &mut f32,
) -> CollisionStep {
    let de = fractal_de(body.pos, frac_params);
    if de >= body.rad {
        return CollisionStep {
            grounded: de < body.rad * GROUND_RATIO,
            shattered: false,
        };
    }

    if de < body.rad * 0.001 {
        body.pos.y = -9999.0;
        return CollisionStep {
            grounded: false,
            shattered: true,
        };
    }

    let np = fractal_np(body.pos, frac_params);
    let d = np - body.pos;
    let len2 = d.length_squared();
    if len2 < 1e-14 {
        return CollisionStep {
            grounded: true,
            shattered: false,
        };
    }

    let dn = d / len2.sqrt();
    let dv = body.vel.dot(dn);
    *delta_v = delta_v.max(dv);

    body.pos -= dn * body.rad - d;
    body.vel -= dn * (dv * MARBLE_BOUNCE);

    CollisionStep {
        grounded: true,
        shattered: false,
    }
}

/// Colisão da bolinha de borracha: camada externa de 20% com mola-amortecedor
/// que absorve impactos sem tranco seco, mantendo núcleo sólido em 0.80 * rad.
fn collide_rubber(
    body: &mut MarbleBody,
    frac_params: &FractalParams,
    delta_v: &mut f32,
) -> CollisionStep {
    let de = fractal_de(body.pos, frac_params);
    if de >= body.rad {
        return CollisionStep {
            grounded: de < body.rad * GROUND_RATIO,
            shattered: false,
        };
    }

    if de < body.rad * 0.001 {
        body.pos.y = -9999.0;
        return CollisionStep {
            grounded: false,
            shattered: true,
        };
    }

    let np = fractal_np(body.pos, frac_params);
    let d = np - body.pos;
    let len2 = d.length_squared();
    if len2 < 1e-14 {
        return CollisionStep {
            grounded: true,
            shattered: false,
        };
    }

    let dn = d / len2.sqrt();
    let dv = body.vel.dot(dn);
    let core_rad = body.rad * 0.80;

    // Camada elástica (entre core_rad e rad): amortece a velocidade de choque e empurra macio
    let pen = (body.rad - de).max(0.0);
    let pen_ratio = (pen / (body.rad * 0.20)).clamp(0.0, 1.0);
    let spring_push = pen * (0.38 / (NUM_PHYS_STEPS as f32));
    body.vel -= dn * spring_push;

    if dv > 0.0 {
        let damp = (0.32 / (NUM_PHYS_STEPS as f32)) * (0.4 + 0.6 * pen_ratio);
        body.vel -= dn * (dv * damp);
        *delta_v = delta_v.max(dv * pen_ratio);
    }

    // Núcleo interno impede que a bola atravesse paredes em quedas extremas
    if de < core_rad {
        let dv_core = body.vel.dot(dn);
        body.pos -= dn * core_rad - d;
        if dv_core > 0.0 {
            body.vel -= dn * (dv_core * 1.06);
        }
    }

    CollisionStep {
        grounded: true,
        shattered: false,
    }
}
