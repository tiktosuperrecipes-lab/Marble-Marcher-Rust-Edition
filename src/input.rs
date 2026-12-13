use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use glam::Vec2;
use std::collections::HashSet;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use winit::keyboard::{KeyCode, PhysicalKey};

pub struct InputState {
    keys_held: HashSet<KeyCode>,
    keys_just_pressed: HashSet<KeyCode>,

    pub mouse_delta: Vec2,
    pub mouse_pos: Vec2,
    pub scroll_delta: f32,
    pub left_mouse_held: bool,
    pub right_mouse_just_pressed: bool,
    jump_latched: bool,

    gilrs: Option<Gilrs>,
    active_gamepad: Option<GamepadId>,
    gamepad_just_pressed: HashSet<Button>,
}

impl InputState {
    pub fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(g) => {
                for (id, pad) in g.gamepads() {
                    log::info!("Controle detectado: {} (id {:?})", pad.name(), id);
                }
                Some(g)
            }
            Err(e) => {
                log::warn!("Gilrs desativado ({e}). Jogando só no teclado/mouse.");
                None
            }
        };

        let active_gamepad = gilrs
            .as_ref()
            .and_then(|g| g.gamepads().next().map(|(id, _)| id));

        Self {
            keys_held: HashSet::new(),
            keys_just_pressed: HashSet::new(),
            mouse_delta: Vec2::ZERO,
            mouse_pos: Vec2::ZERO,
            scroll_delta: 0.0,
            left_mouse_held: false,
            right_mouse_just_pressed: false,
            jump_latched: false,
            gilrs,
            active_gamepad,
            gamepad_just_pressed: HashSet::new(),
        }
    }

    pub fn handle_key(&mut self, event: &KeyEvent) {
        let PhysicalKey::Code(code) = event.physical_key else {
            return;
        };
        match event.state {
            ElementState::Pressed => {
                if !event.repeat {
                    self.keys_just_pressed.insert(code);
                    if code == KeyCode::Space {
                        self.jump_latched = true;
                    }
                }
                self.keys_held.insert(code);
            }
            ElementState::Released => {
                self.keys_held.remove(&code);
            }
        }
    }

    pub fn handle_mouse_button(&mut self, button: MouseButton, state: ElementState) {
        match button {
            MouseButton::Left => self.left_mouse_held = state == ElementState::Pressed,
            MouseButton::Right if state == ElementState::Pressed => {
                self.right_mouse_just_pressed = true;
            }
            _ => {}
        }
    }

    pub fn handle_mouse_motion(&mut self, dx: f64, dy: f64) {
        self.mouse_delta.x += dx as f32;
        self.mouse_delta.y += dy as f32;
    }

    pub fn handle_cursor_moved(&mut self, x: f64, y: f64) {
        self.mouse_pos = Vec2::new(x as f32, y as f32);
    }

    pub fn handle_mouse_wheel(&mut self, delta: MouseScrollDelta) {
        self.scroll_delta += match delta {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) / 40.0,
        };
    }

    pub fn poll_gamepad(&mut self) {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return;
        };
        while let Some(ev) = gilrs.next_event() {
            self.active_gamepad = Some(ev.id);
            if let EventType::ButtonPressed(btn, _) = ev.event {
                self.gamepad_just_pressed.insert(btn);
                if btn == Button::South {
                    self.jump_latched = true;
                }
            }
        }
    }

    pub fn is_key_held(&self, key: KeyCode) -> bool {
        self.keys_held.contains(&key)
    }

    pub fn was_key_pressed(&self, key: KeyCode) -> bool {
        self.keys_just_pressed.contains(&key)
    }

    pub fn was_pad_pressed(&self, btn: Button) -> bool {
        self.gamepad_just_pressed.contains(&btn)
    }

    fn is_pad_held(&self, btn: Button) -> bool {
        self.gilrs
            .as_ref()
            .zip(self.active_gamepad)
            .and_then(|(g, id)| g.connected_gamepad(id))
            .is_some_and(|p| p.is_pressed(btn))
    }

    /// Retorna o dígito 0..=8 pressionado para ajuste de parâmetro (teclas 1-9)
    pub fn pressed_cheat_param(&self) -> Option<usize> {
        let digits = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ];
        digits.iter().position(|k| self.was_key_pressed(*k))
    }

    /// Vetor de movimento normalizado [-1..1] combinando WASD/Setas + Analógico Esquerdo/DPad
    pub fn move_axes(&self) -> Vec2 {
        let mut x = 0.0_f32;
        let mut y = 0.0_f32;

        if self.is_key_held(KeyCode::KeyA) || self.is_key_held(KeyCode::ArrowLeft) {
            x -= 1.0;
        }
        if self.is_key_held(KeyCode::KeyD) || self.is_key_held(KeyCode::ArrowRight) {
            x += 1.0;
        }
        if self.is_key_held(KeyCode::KeyS) || self.is_key_held(KeyCode::ArrowDown) {
            y -= 1.0;
        }
        if self.is_key_held(KeyCode::KeyW) || self.is_key_held(KeyCode::ArrowUp) {
            y += 1.0;
        }

        if let (Some(g), Some(id)) = (&self.gilrs, self.active_gamepad)
            && let Some(pad) = g.connected_gamepad(id)
        {
            let lx = apply_deadzone(pad.value(Axis::LeftStickX), 0.15);
            let ly = apply_deadzone(pad.value(Axis::LeftStickY), 0.15);
            let dx = pad.value(Axis::DPadX);
            let dy = pad.value(Axis::DPadY);
            x += lx + dx;
            y += ly + dy;
        }

        let v = Vec2::new(x, y);
        if v.length_squared() > 1.0 {
            v.normalize()
        } else {
            v
        }
    }

    /// Delta do analógico direito + gatilhos de zoom do controle
    pub fn gamepad_look_and_zoom(&self, dt_sec: f32) -> (Vec2, f32) {
        let Some(g) = &self.gilrs else {
            return (Vec2::ZERO, 0.0);
        };
        let Some(id) = self.active_gamepad else {
            return (Vec2::ZERO, 0.0);
        };
        let Some(pad) = g.connected_gamepad(id) else {
            return (Vec2::ZERO, 0.0);
        };

        let rx = apply_deadzone(pad.value(Axis::RightStickX), 0.15);
        let ry = apply_deadzone(pad.value(Axis::RightStickY), 0.15);
        let look = Vec2::new(-rx, ry) * (2.6 * dt_sec);

        let mut zoom = 0.0;
        if pad.is_pressed(Button::RightTrigger) || pad.is_pressed(Button::RightTrigger2) {
            zoom += 1.8 * dt_sec;
        }
        if pad.is_pressed(Button::LeftTrigger) || pad.is_pressed(Button::LeftTrigger2) {
            zoom -= 1.8 * dt_sec;
        }
        (look, zoom)
    }

    /// Pulo pendente: persiste entre frames até um tick de física consumi-lo
    pub fn jump_pressed(&self) -> bool {
        self.jump_latched
    }

    pub fn jump_held(&self) -> bool {
        self.is_key_held(KeyCode::Space) || self.is_pad_held(Button::South)
    }

    pub fn thruster_held(&self) -> bool {
        self.is_key_held(KeyCode::ShiftLeft)
            || self.is_key_held(KeyCode::ShiftRight)
            || self.is_pad_held(Button::West)
    }

    pub fn restart_pressed(&self) -> bool {
        self.was_key_pressed(KeyCode::KeyR)
            || self.right_mouse_just_pressed
            || self.was_pad_pressed(Button::East)
    }

    pub fn pause_pressed(&self) -> bool {
        self.was_key_pressed(KeyCode::Escape) || self.was_pad_pressed(Button::Start)
    }

    pub fn speedup_held(&self) -> bool {
        self.left_mouse_held || self.is_pad_held(Button::South)
    }

    /// Limpa eventos de "pressionado neste frame" (hotkeys e UI)
    pub fn clear_frame_events(&mut self) {
        self.keys_just_pressed.clear();
        self.gamepad_just_pressed.clear();
        self.right_mouse_just_pressed = false;
    }

    /// Limpa o input acumulado para a física; chamar só quando algum tick o consumiu
    pub fn clear_tick_input(&mut self) {
        self.mouse_delta = Vec2::ZERO;
        self.scroll_delta = 0.0;
        self.jump_latched = false;
    }
}

fn apply_deadzone(value: f32, deadzone: f32) -> f32 {
    let abs = value.abs();
    if abs <= deadzone {
        0.0
    } else {
        let scaled = (abs - deadzone) / (1.0 - deadzone);
        scaled.copysign(value)
    }
}
