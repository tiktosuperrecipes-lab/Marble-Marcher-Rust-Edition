/// Estado dos cheats/modo debug (F1/F2). Tudo desligado por padrão.
#[derive(Debug, Clone, Default)]
pub struct Cheats {
    pub enabled: bool,
    pub free_camera: bool,
    /// 0 = normal, 1 = baixa, 2 = alta
    pub gravity_mode: u8,
    /// Índice (0..=8) do parâmetro do fractal ajustado pelo scroll
    pub param_mod: Option<usize>,
    pub ignore_goal: bool,
    pub hyper_speed: bool,
    pub disable_motion: bool,
    pub zoom_to_scale: bool,
}

impl Cheats {
    pub fn cycle_gravity(&mut self) {
        self.gravity_mode = (self.gravity_mode + 1) % 3;
    }

    /// Z: sai do ajuste de parâmetro, ou alterna o zoom que muda a escala da bolinha
    pub fn toggle_zoom_or_clear_param(&mut self) {
        if self.param_mod.is_some() {
            self.param_mod = None;
        } else {
            self.zoom_to_scale = !self.zoom_to_scale;
        }
    }
}
