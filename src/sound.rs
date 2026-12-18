//! Offline sound cues. Playback is delegated to `pw-play` (PipeWire) or
//! `paplay` (PulseAudio) so Momo keeps no audio stream open while idle.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    Headpat,
    Pop,
    Happy,
    Pout,
    Welcome,
    Goodbye,
    Task,
    Timer,
}

impl Sound {
    fn file(self) -> &'static str {
        match self {
            Sound::Headpat => "headpat.wav",
            Sound::Pop => "pop.wav",
            Sound::Happy => "happy.wav",
            Sound::Pout => "pout.wav",
            Sound::Welcome => "welcome.wav",
            Sound::Goodbye => "goodbye.wav",
            Sound::Task => "task-complete.wav",
            Sound::Timer => "timer-complete.wav",
        }
    }
}

#[derive(Clone, Copy)]
enum Backend {
    PwPlay,
    PaPlay,
    None,
}

pub struct SoundPlayer {
    dir: PathBuf,
    backend: Backend,
    current: Option<Child>,
    last_by_sound: Vec<(Sound, Instant)>,
    last_playback: Option<Instant>,
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}

impl SoundPlayer {
    pub fn new(assets: &Path) -> Self {
        let backend = if which("pw-play") {
            Backend::PwPlay
        } else if which("paplay") {
            Backend::PaPlay
        } else {
            Backend::None
        };
        SoundPlayer {
            dir: assets.join("sounds"),
            backend,
            current: None,
            last_by_sound: Vec::new(),
            last_playback: None,
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.current.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Reap a finished player without blocking.
    pub fn reap(&mut self) {
        if let Some(child) = self.current.as_mut() {
            if matches!(child.try_wait(), Ok(Some(_))) {
                self.current = None;
            }
        }
    }

    pub fn play(&mut self, sound: Sound, volume: f64) {
        if volume <= 0.0 {
            return;
        }
        let now = Instant::now();
        let recent_same = self
            .last_by_sound
            .iter()
            .any(|(s, t)| *s == sound && now.duration_since(*t).as_millis() < 320);
        let recent_any = self
            .last_playback
            .is_some_and(|t| now.duration_since(t).as_millis() < 90);
        if recent_same || recent_any {
            return;
        }
        self.last_by_sound.retain(|(s, _)| *s != sound);
        self.last_by_sound.push((sound, now));
        self.last_playback = Some(now);

        let path = self.dir.join(sound.file());
        if !path.is_file() {
            return;
        }
        self.stop();
        let mut command = match self.backend {
            Backend::PwPlay => {
                let mut c = Command::new("pw-play");
                c.arg(format!("--volume={:.2}", volume.clamp(0.0, 1.0)));
                c.arg("--media-role=Notification");
                c
            }
            Backend::PaPlay => {
                let mut c = Command::new("paplay");
                c.arg(format!("--volume={}", (volume.clamp(0.0, 1.0) * 65536.0) as u32));
                c
            }
            Backend::None => return,
        };
        command
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        self.current = command.spawn().ok();
    }
}

impl Drop for SoundPlayer {
    fn drop(&mut self) {
        // Let a goodbye chime finish instead of cutting it off.
        if let Some(mut child) = self.current.take() {
            let _ = child.wait();
        }
    }
}
