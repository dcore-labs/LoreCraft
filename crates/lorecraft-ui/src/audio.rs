use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use std::fs::File;
use std::path::Path;

pub const ERROR_MISSING_FILE: &str = "audio.error_missing_file";
pub const ERROR_UNSUPPORTED_FORMAT: &str = "audio.error_unsupported_format";
pub const ERROR_NO_OUTPUT_DEVICE: &str = "audio.error_no_output_device";
pub const ERROR_PLAYBACK_FAILED: &str = "audio.error_playback_failed";

const SUPPORTED_EXTENSIONS: &[&str] = &["wav", "mp3", "ogg", "flac"];

/// Formats the label shown in the Effects footer for a playing Material audio clip.
pub fn material_audio_label(title: &str, stored_path: &str, fallback_title: &str) -> String {
    let title = title.trim();
    let title = if title.is_empty() { fallback_title.trim() } else { title };
    let file_name = stored_path.rsplit(['/', '\\']).next().filter(|name| !name.is_empty()).unwrap_or(stored_path);
    if title.is_empty() || title == file_name {
        file_name.to_string()
    } else {
        format!("{title} — {file_name}")
    }
}

fn has_supported_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|extension| SUPPORTED_EXTENSIONS.contains(&extension.as_str()))
}

/// Single-track non-blocking audio player backed by rodio.
#[derive(Default)]
pub struct AudioPlayer {
    sink: Option<MixerDeviceSink>,
    player: Option<Player>,
    current: Option<(u64, String)>,
}

impl AudioPlayer {
    /// Starts playing a clip identified by `node_id`. Any previous clip is stopped first.
    /// Errors are returned as locale keys so the UI can localize them without touching audio hardware in tests.
    pub fn play(&mut self, node_id: u64, label: String, resolved_path: &Path) -> Result<(), String> {
        if !resolved_path.is_file() {
            return Err(ERROR_MISSING_FILE.to_string());
        }
        if !has_supported_extension(resolved_path) {
            return Err(ERROR_UNSUPPORTED_FORMAT.to_string());
        }
        let file = File::open(resolved_path).map_err(|_| ERROR_MISSING_FILE.to_string())?;
        let decoder = Decoder::try_from(file).map_err(|_| ERROR_UNSUPPORTED_FORMAT.to_string())?;

        self.stop();
        let mut sink = DeviceSinkBuilder::open_default_sink().map_err(|_| ERROR_NO_OUTPUT_DEVICE.to_string())?;
        sink.log_on_drop(false);
        let player = Player::connect_new(sink.mixer());
        player.append(decoder);
        self.sink = Some(sink);
        self.player = Some(player);
        self.current = Some((node_id, label));
        Ok(())
    }

    /// Stops the current clip and releases the audio output device.
    pub fn stop(&mut self) {
        if let Some(player) = self.player.take() {
            player.stop();
        }
        self.sink = None;
        self.current = None;
    }

    /// Returns the currently playing `(node_id, label)` and clears finished playback state automatically.
    pub fn is_playing(&mut self) -> Option<(u64, String)> {
        let finished = self.player.as_ref().is_some_and(Player::empty);
        if finished {
            self.player = None;
            self.sink = None;
            self.current = None;
        }
        self.current.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|value| value.as_nanos()).unwrap_or(0);
        std::env::temp_dir().join(format!("lorecraft_audio_{name}_{}_{}", std::process::id(), stamp))
    }

    #[test]
    fn missing_file_is_reported_without_audio_device() {
        let mut player = AudioPlayer::default();
        let path = temp_path("missing.wav");
        let error = player.play(1, "Clip".into(), &path).err().unwrap();
        assert_eq!(error, ERROR_MISSING_FILE);
        assert!(player.is_playing().is_none());
    }

    #[test]
    fn unsupported_extension_is_rejected_before_audio_device() {
        let path = temp_path("unsupported.txt");
        std::fs::write(&path, b"not audio").unwrap();
        let mut player = AudioPlayer::default();
        let error = player.play(1, "Clip".into(), &path).err().unwrap();
        assert_eq!(error, ERROR_UNSUPPORTED_FORMAT);
        assert!(player.is_playing().is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn stop_clears_state() {
        let mut player = AudioPlayer::default();
        player.stop();
        assert!(player.is_playing().is_none());
    }

    #[test]
    fn label_includes_node_title_and_file_name() {
        let label = material_audio_label("Theme", "Story_assets/theme.ogg", "Audio");
        assert_eq!(label, "Theme — theme.ogg");
        let fallback = material_audio_label("", "Story_assets/theme.ogg", "Audio");
        assert_eq!(fallback, "Audio — theme.ogg");
    }
}
