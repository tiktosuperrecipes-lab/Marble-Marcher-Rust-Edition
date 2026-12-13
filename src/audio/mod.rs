use crate::config::asset_path;
use kira::sound::FromFileError;
use kira::sound::static_sound::StaticSoundData;
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Tween};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicId {
    Menu,
    Level(usize),
    Credits,
}

pub struct AudioEngine {
    _manager: Option<AudioManager<DefaultBackend>>,
    music_track: Option<TrackHandle>,
    sfx_track: Option<TrackHandle>,
    current_music: Option<StreamingSoundHandle<FromFileError>>,
    current_id: Option<MusicId>,

    sfx_hover: Option<StaticSoundData>,
    sfx_click: Option<StaticSoundData>,
    sfx_count: Option<StaticSoundData>,
    sfx_go: Option<StaticSoundData>,
    sfx_goal: Option<StaticSoundData>,
    sfx_bounce1: Option<StaticSoundData>,
    sfx_bounce2: Option<StaticSoundData>,
    sfx_bounce3: Option<StaticSoundData>,
    sfx_shatter: Option<StaticSoundData>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()).ok();
        let music_track = manager
            .as_mut()
            .and_then(|m| m.add_sub_track(TrackBuilder::new()).ok());
        let sfx_track = manager
            .as_mut()
            .and_then(|m| m.add_sub_track(TrackBuilder::new()).ok());

        if manager.is_none() {
            log::warn!("Dispositivo de áudio indisponível. Rodando sem som.");
        }

        Self {
            _manager: manager,
            music_track,
            sfx_track,
            current_music: None,
            current_id: None,
            sfx_hover: load_sfx("menu_hover.wav"),
            sfx_click: load_sfx("menu_click.wav"),
            sfx_count: load_sfx("count_down.wav"),
            sfx_go: load_sfx("count_go.wav"),
            sfx_goal: load_sfx("goal.wav"),
            sfx_bounce1: load_sfx("bounce1.wav"),
            sfx_bounce2: load_sfx("bounce2.wav"),
            sfx_bounce3: load_sfx("bounce3.wav"),
            sfx_shatter: load_sfx("shatter.wav"),
        }
    }

    pub fn set_volumes(&mut self, music_linear: f32, sfx_linear: f32) {
        if let Some(track) = self.music_track.as_mut() {
            track.set_volume(linear_to_db(music_linear), Tween::default());
        }
        if let Some(track) = self.sfx_track.as_mut() {
            track.set_volume(linear_to_db(sfx_linear), Tween::default());
        }
    }

    pub fn play_music(&mut self, id: MusicId) {
        if self.current_id == Some(id) {
            return;
        }
        self.stop_music();

        let file = match id {
            MusicId::Menu => "menu.ogg",
            MusicId::Level(0) => "level1.ogg",
            MusicId::Level(1) => "level2.ogg",
            MusicId::Level(2) => "level3.ogg",
            MusicId::Level(_) => "level4.ogg",
            MusicId::Credits => "credits.ogg",
        };

        let path = asset_path(file);
        let Some(track) = self.music_track.as_mut() else {
            return;
        };
        if let Ok(data) = StreamingSoundData::from_file(path) {
            let looped = data.loop_region(0.0..);
            if let Ok(handle) = track.play(looped) {
                self.current_music = Some(handle);
                self.current_id = Some(id);
            }
        }
    }

    pub fn stop_music(&mut self) {
        if let Some(mut handle) = self.current_music.take() {
            handle.stop(Tween::default());
        }
        self.current_id = None;
    }

    pub fn play_hover(&mut self) {
        self.play_sfx(self.sfx_hover.clone(), 1.0);
    }

    pub fn play_click(&mut self) {
        self.play_sfx(self.sfx_click.clone(), 1.0);
    }

    pub fn play_countdown(&mut self, is_go: bool) {
        let sfx = if is_go {
            self.sfx_go.clone()
        } else {
            self.sfx_count.clone()
        };
        self.play_sfx(sfx, 1.0);
    }

    pub fn play_goal(&mut self) {
        self.play_sfx(self.sfx_goal.clone(), 1.0);
    }

    pub fn play_shatter(&mut self) {
        self.play_sfx(self.sfx_shatter.clone(), 1.0);
    }

    pub fn play_bounce(&mut self, intensity: f32) {
        if intensity > 0.5 {
            self.play_sfx(self.sfx_bounce1.clone(), 1.0);
        } else if intensity > 0.25 {
            self.play_sfx(self.sfx_bounce2.clone(), 1.0);
        } else if intensity > 0.1 {
            self.play_sfx(self.sfx_bounce3.clone(), (intensity / 0.25).clamp(0.1, 1.0));
        }
    }

    fn play_sfx(&mut self, data: Option<StaticSoundData>, gain: f32) {
        let Some(sound) = data else { return };
        let Some(track) = self.sfx_track.as_mut() else {
            return;
        };
        let configured = if gain < 0.999 {
            sound.volume(linear_to_db(gain))
        } else {
            sound
        };
        let _ = track.play(configured);
    }
}

fn load_sfx(file: &str) -> Option<StaticSoundData> {
    StaticSoundData::from_file(asset_path(file)).ok()
}

fn linear_to_db(linear: f32) -> Decibels {
    if linear <= 0.0001 {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * linear.log10())
    }
}
