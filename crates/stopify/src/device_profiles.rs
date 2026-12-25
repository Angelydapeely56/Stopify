//! A selected output and a Windows system default can refer to the same physical
//! device. Use its CPAL ID for the sound settings and keep the selection separate.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    // Identifies the settings in Extras when following the system default.
    last_default: Option<String>,
    saved: HashMap<String, Levels>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Levels {
    volume: f32,
    last_volume: Option<f32>,
    no_normalize: bool,
    level: VolumeLevel,
}

impl Extras {
    fn activate_output(&mut self, selected: Option<String>, default: Option<String>, volume: f32) -> Option<f32> {
        let old = self.output.clone().or_else(|| self.device_profiles.last_default.clone());
        let target = selected.clone().or_else(|| default.clone());
        self.device_profiles.last_default = default;
        self.output = selected;
        if old == target {
            return None;
        }
        let old = old.unwrap_or_default();
        let target = target.unwrap_or_default();
        self.switch_device_eq(&old, &target);
        let previous =
            Levels { volume, last_volume: self.last_volume, no_normalize: self.no_normalize, level: self.volume_level };
        self.device_profiles.saved.insert(old, previous);
        // Preserve the current sound on a device that has never been used before.
        let sound = self.device_profiles.saved.remove(&target)?;
        self.last_volume = sound.last_volume.filter(|v| v.is_finite() && *v > 0.).map(|v| v.min(1.5));
        self.no_normalize = sound.no_normalize;
        self.volume_level = sound.level;
        Some(if sound.volume.is_finite() { sound.volume.clamp(0., 1.5) } else { volume })
    }
}

#[derive(Default)]
pub struct Monitor {
    default: Option<String>,
    // The player applies a volume command asynchronously. Until it acknowledges it,
    // a second quick switch must not store the previous device's snapshot.
    pending: Option<(f32, Instant)>,
    #[cfg(windows)]
    probe: Option<Probe>,
    #[cfg(windows)]
    initialized: bool,
}

#[cfg(windows)]
struct Probe {
    changes: mpsc::Receiver<Option<String>>,
    // Dropping this sender interrupts the worker's timed wait on logout.
    _stop: mpsc::Sender<()>,
}

#[cfg(windows)]
impl Probe {
    fn start() -> Self {
        use windows::Win32::{
            Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator},
            System::Com::*,
        };
        let (send, changes) = mpsc::channel();
        let (stop, exit) = mpsc::channel();
        let _ = std::thread::Builder::new().name("audio-endpoint".into()).spawn(move || {
            // SAFETY: This thread owns its COM apartment and enumerator. Each GetId
            // string is copied and released on the same thread before the next poll.
            unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
                let enumerator: windows::core::Result<IMMDeviceEnumerator> =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER);
                if let Ok(devices) = enumerator {
                    let mut previous = None;
                    loop {
                        let id = devices.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|device| {
                            let raw = device.GetId().ok()?;
                            let name = raw.to_string();
                            CoTaskMemFree(Some(raw.0.cast()));
                            // Match the ID returned by Player::outputs, including its host.
                            name.ok().map(|id| cpal::DeviceId::new(cpal::HostId::Wasapi, id).to_string())
                        });
                        if previous.as_ref() != Some(&id) {
                            previous = Some(id.clone());
                            if send.send(id).is_err() {
                                break;
                            }
                            tray::wake();
                        }
                        if !matches!(exit.recv_timeout(Duration::from_secs(1)), Err(mpsc::RecvTimeoutError::Timeout)) {
                            break;
                        }
                    }
                }
                CoUninitialize();
            }
        });
        Self { changes, _stop: stop }
    }
}

impl Desk {
    /// Keep the live Windows stream on the resolved endpoint until the player
    /// explicitly handles a change. The saved user selection is still Default.
    pub fn output_for_player(&self) -> Option<String> {
        self.extra.output.clone().or_else(|| self.v.device_profiles.default.clone())
    }

    pub fn switch_output_profile(&mut self, selected: Option<String>) {
        let monitor = &mut self.v.device_profiles;
        let volume = monitor.pending.map_or_else(
            || {
                if self.v.snapshot_ready {
                    self.local.volume
                } else {
                    self.prefs.volume
                }
            },
            |(v, _)| v,
        );
        let default = monitor.default.clone().or_else(|| self.extra.device_profiles.last_default.clone());
        if let Some(level) = self.extra.activate_output(selected, default, volume) {
            self.player.set_volume(level);
            monitor.pending = Some((level, Instant::now()));
        }
        self.player.set_level((!self.extra.no_normalize).then(|| self.extra.volume_level.lufs()));
    }

    pub fn tick_output_profile(&mut self) {
        if let Some((level, since)) = self.v.device_profiles.pending {
            if self.v.snapshot_ready && (self.local.volume == level || since.elapsed() > Duration::from_secs(1)) {
                self.v.device_profiles.pending = None;
                self.save();
            }
        }
        #[cfg(windows)]
        if !cfg!(any(test, feature = "lab")) {
            let monitor = &mut self.v.device_profiles;
            let probe = monitor.probe.get_or_insert_with(Probe::start);
            let Ok(id) = probe.changes.try_recv() else {
                return;
            };
            let initial = !std::mem::replace(&mut monitor.initialized, true);
            monitor.default = id.clone();
            if !initial && self.v.outputs.is_some() {
                self.jobs.outputs();
            }
            // Following a physical output explicitly is independent of system changes.
            if self.extra.output.is_some() {
                return;
            }
            if initial {
                // Binding the current endpoint is not a change of output. This
                // prevents WASAPI from rerouting before the next background poll.
                self.player.send(PlayerCommand::SetOutput(id.clone()));
            } else {
                // The engine parks playback before switching when protection is on.
                self.player.send(PlayerCommand::DefaultOutputChanged(id.clone()));
            }
            // On a temporary loss keep the old profile until an actual endpoint is known.
            if id.is_none() || id == self.extra.device_profiles.last_default {
                return;
            }
            self.switch_output_profile(None);
            self.v.eq = Default::default();
            self.player.equalizer().configure(self.extra.eq_config());
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str) -> Option<String> {
        Some(name.to_string())
    }

    #[test]
    fn automatic_switches_follow_defaults_and_keep_device_sound_across_launches() {
        let mut e = Extras::default();
        e.last_volume = Some(0.21);
        e.eq_enabled = true;
        e.eq_gains[2] = 4.;
        e.volume_level = VolumeLevel::Quiet;
        assert_eq!(e.activate_output(None, device("headphones"), 0.), None);
        assert_eq!(e.activate_output(None, device("speakers"), 0.), None);
        e.last_volume = Some(0.7);
        e.eq_enabled = false;
        e.eq_gains[2] = -3.;
        e.volume_level = VolumeLevel::Loud;
        e.no_normalize = true;
        let mut e: Extras = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        assert_eq!(e.activate_output(None, device("headphones"), 0.83), Some(0.));
        assert_eq!(e.output, None);
        assert_eq!(e.toggle_mute(0.), 0.21);
        assert!(e.eq_enabled && !e.no_normalize);
        assert_eq!(e.eq_gains[2], 4.);
        assert_eq!(e.volume_level, VolumeLevel::Quiet);
        assert_eq!(e.activate_output(device("speakers"), device("headphones"), 0.21), Some(0.83));
        assert_eq!(e.output, device("speakers"));
        assert_eq!(e.toggle_mute(0.), 0.7);
        assert!(!e.eq_enabled && e.no_normalize);
        assert_eq!(e.volume_level, VolumeLevel::Loud);
        assert_eq!(e.eq_gains[2], -3.);
    }

    #[test]
    fn same_device_uses_one_profile_for_default_and_explicit_selection() {
        let mut e = Extras::default();
        e.activate_output(None, device("a"), 0.22);
        e.activate_output(device("a"), device("a"), 0.33);
        assert_eq!(e.output, device("a"));
        assert!(!e.device_profiles.saved.contains_key("a"));
        e.activate_output(None, device("b"), 0.44);
        assert_eq!(e.activate_output(device("a"), device("b"), 0.55), Some(0.44));
        assert_eq!(e.activate_output(None, device("b"), 0.66), Some(0.55));
        assert_eq!(e.output, None);
    }

    #[test]
    fn explicit_switches_remember_system_default_without_device_detection() {
        let mut e = Extras::default();
        e.activate_output(device("headset"), None, 0.29);
        assert_eq!(e.activate_output(None, None, 0.67), Some(0.29));
        assert_eq!(e.activate_output(device("headset"), None, 0.2), Some(0.67));
    }
}
