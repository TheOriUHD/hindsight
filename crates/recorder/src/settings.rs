use std::path::PathBuf;

use anyhow::Result;
use hindsight_encode::Codec;
use serde::{Deserialize, Serialize};

use crate::audio::{AudioApp, SourceSpec};

/// How the screen is captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureMethod {
    /// Desktop Duplication, falling back to Windows Graphics Capture.
    Auto,
    Dxgi,
    Wgc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DesktopMode {
    /// Everything that plays on the output device.
    All,
    /// Only the apps in `audio_apps`.
    Apps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodecChoice {
    Auto,
    Av1,
    Hevc,
    H264,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Balanced,
    High,
    Max,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Recording on/off (persists across restarts).
    pub enabled: bool,
    /// DXGI device name like `\\.\DISPLAY2`; None = primary monitor.
    pub monitor: Option<String>,
    pub capture_method: CaptureMethod,
    pub fps: u32,
    /// Output height cap; 0 = native.
    pub max_height: u32,
    pub codec: CodecChoice,
    pub quality: Quality,
    /// Replay length = clip length.
    pub buffer_secs: u32,
    pub hotkey: String,
    /// Saves a shorter clip; empty = off.
    pub quick_hotkey: String,
    pub quick_secs: u32,
    /// Pauses or resumes recording; empty = off.
    pub pause_hotkey: String,
    /// Start/stop manual disk recording; empty = off.
    pub recording_hotkey: String,
    pub desktop_audio: bool,
    pub microphone: bool,
    /// Output device for desktop audio; None = Windows default.
    pub output_device: Option<String>,
    /// Microphone; None = Windows default.
    pub input_device: Option<String>,
    pub desktop_mode: DesktopMode,
    /// Apps recorded when `desktop_mode` is `Apps`.
    pub audio_apps: Vec<AudioApp>,
    /// With several sources, also keep each one on its own track.
    pub separate_tracks: bool,
    pub output_dir: PathBuf,
    pub start_with_windows: bool,
    pub check_updates: bool,
    /// Export preset for "copy to clipboard"; "original" copies the file as is.
    pub copy_preset: String,
    pub save_sound: bool,
    /// Small "Clip saved" toast in the corner of the recorded screen.
    pub save_overlay: bool,
    /// Oldest clips go to the Recycle Bin above this size; 0 = no limit.
    pub storage_limit_gb: u32,
    /// Automatic clips from each game's official event feed.
    pub auto_cs2: bool,
    pub auto_dota2: bool,
    pub auto_lol: bool,
    /// Also clip your own deaths.
    pub auto_deaths: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            monitor: None,
            capture_method: CaptureMethod::Auto,
            fps: 60,
            max_height: 0,
            codec: CodecChoice::Auto,
            quality: Quality::High,
            buffer_secs: 60,
            hotkey: "F8".into(),
            quick_hotkey: String::new(),
            quick_secs: 15,
            pause_hotkey: String::new(),
            recording_hotkey: String::new(),
            desktop_audio: true,
            microphone: false,
            output_device: None,
            input_device: None,
            desktop_mode: DesktopMode::All,
            audio_apps: Vec::new(),
            separate_tracks: true,
            output_dir: dirs::video_dir().unwrap_or_else(|| PathBuf::from(".")).join("Hindsight"),
            start_with_windows: true,
            check_updates: true,
            copy_preset: "discord".into(),
            save_sound: true,
            save_overlay: true,
            storage_limit_gb: 0,
            auto_cs2: false,
            auto_dota2: false,
            auto_lol: false,
            auto_deaths: false,
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        data_dir().join("settings.json")
    }

    pub fn load() -> Self {
        std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
            .map(Settings::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        std::fs::create_dir_all(data_dir())?;
        std::fs::write(Self::path(), serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn sanitized(mut self) -> Self {
        self.fps = self.fps.clamp(24, 360);
        self.buffer_secs = self.buffer_secs.clamp(5, 1200);
        self.quick_secs = self.quick_secs.clamp(5, self.buffer_secs);
        self
    }

    /// What to record audio from, in track order.
    pub fn audio_sources(&self) -> Vec<SourceSpec> {
        let mut out = Vec::new();
        if self.desktop_audio {
            if self.desktop_mode == DesktopMode::Apps && !self.audio_apps.is_empty() {
                out.extend(self.audio_apps.iter().map(|a| SourceSpec::App { exe: a.exe.clone(), name: a.name.clone() }));
            } else {
                out.push(SourceSpec::Output { device: self.output_device.clone() });
            }
        }
        if self.microphone {
            out.push(SourceSpec::Input { device: self.input_device.clone() });
        }
        out
    }

    pub fn codec_prefs(&self) -> Vec<Codec> {
        match self.codec {
            CodecChoice::Auto => vec![Codec::Av1, Codec::Hevc, Codec::H264],
            CodecChoice::Av1 => vec![Codec::Av1, Codec::Hevc, Codec::H264],
            CodecChoice::Hevc => vec![Codec::Hevc, Codec::H264],
            CodecChoice::H264 => vec![Codec::H264],
        }
    }

    pub fn cq(&self) -> u32 {
        match self.quality {
            Quality::Balanced => 28,
            Quality::High => 23,
            Quality::Max => 19,
        }
    }

    /// Peak bitrate cap in kbps for the given output.
    pub fn max_kbps(&self, w: u32, h: u32) -> u32 {
        let bits_per_pixel = match self.quality {
            Quality::Balanced => 0.06,
            Quality::High => 0.10,
            Quality::Max => 0.16,
        };
        let kbps = w as f64 * h as f64 * self.fps as f64 * bits_per_pixel / 1000.0;
        kbps.clamp(8_000.0, 300_000.0) as u32
    }

    /// Output size: native, or scaled down to `max_height` keeping aspect (even dims).
    pub fn output_size(&self, w: u32, h: u32) -> (u32, u32) {
        if self.max_height == 0 || h <= self.max_height {
            return (w & !1, h & !1);
        }
        let oh = self.max_height & !1;
        let ow = ((w as u64 * oh as u64 / h as u64) as u32) & !1;
        (ow, oh)
    }
}

/// Settings, logs and thumbnails: %LOCALAPPDATA%\app.hindsight.clips (the
/// installer owns %LOCALAPPDATA%\Hindsight, so user data stays out of it).
pub fn data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("app.hindsight.clips")
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_replay_lengths_are_supported_and_bounded() {
        for secs in [600, 1200] {
            assert_eq!(Settings { buffer_secs: secs, ..Default::default() }.sanitized().buffer_secs, secs);
        }
        let s = Settings { buffer_secs: 2000, quick_secs: 2000, ..Default::default() }.sanitized();
        assert_eq!(s.buffer_secs, 1200);
        assert_eq!(s.quick_secs, 1200);
    }
}
