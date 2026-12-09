use std::ffi::c_void;
use std::process::Command;
use std::sync::mpsc::{self, Sender};
use std::thread;

type SystemSoundID = u32;
type OSStatus = i32;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_URL_POSIX_PATH_STYLE: isize = 0;

extern "C" {
    fn CFStringCreateWithBytes(
        alloc: *const c_void,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external_representation: u8,
    ) -> *const c_void;
    fn CFURLCreateWithFileSystemPath(
        allocator: *const c_void,
        file_path: *const c_void,
        path_style: isize,
        is_directory: u8,
    ) -> *const c_void;
    fn CFRelease(cf: *const c_void);
    fn AudioServicesCreateSystemSoundID(
        in_file_url: *const c_void,
        out_system_sound_id: *mut SystemSoundID,
    ) -> OSStatus;
    fn AudioServicesPlaySystemSound(in_system_sound_id: SystemSoundID);
    fn AudioServicesDisposeSystemSoundID(in_system_sound_id: SystemSoundID) -> OSStatus;
}

#[derive(Debug, Clone, Copy)]
pub enum SoundCue {
    Connected,
    Disconnected,
    Paused,
    Resumed,
    VolumeStep,
    MuteToggle,
}

enum AudioCommand {
    Play(SoundCue),
    VolumeDelta(i32),
    ToggleMute,
}

fn load_system_sound(path: &str) -> Option<SystemSoundID> {
    unsafe {
        let cf_str = CFStringCreateWithBytes(
            std::ptr::null(),
            path.as_ptr(),
            path.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
            0,
        );
        if cf_str.is_null() {
            return None;
        }
        let cf_url =
            CFURLCreateWithFileSystemPath(std::ptr::null(), cf_str, K_CF_URL_POSIX_PATH_STYLE, 0);
        CFRelease(cf_str);
        if cf_url.is_null() {
            return None;
        }
        let mut sound_id: SystemSoundID = 0;
        let status = AudioServicesCreateSystemSoundID(cf_url, &mut sound_id);
        CFRelease(cf_url);
        if status == 0 && sound_id != 0 {
            Some(sound_id)
        } else {
            None
        }
    }
}

/// Gestore audio asincrono (suoni di feedback nativi macOS + controllo volume sistema).
/// Esegue su un thread dedicato per non introdurre mai latenza nel loop HID del touchpad.
pub struct AudioEngine {
    tx: Sender<AudioCommand>,
    feedback_enabled: bool,
    volume_enabled: bool,
}

impl AudioEngine {
    pub fn new(feedback_enabled: bool, volume_enabled: bool) -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();

        thread::spawn(move || {
            let s_connect = load_system_sound("/System/Library/Sounds/Glass.aiff");
            let s_disconnect = load_system_sound("/System/Library/Sounds/Basso.aiff");
            let s_pause = load_system_sound("/System/Library/Sounds/Morse.aiff");
            let s_resume = load_system_sound("/System/Library/Sounds/Pop.aiff");
            let s_vol = load_system_sound("/System/Library/Sounds/Tink.aiff");
            let s_mute = load_system_sound("/System/Library/Sounds/Submarine.aiff");

            while let Ok(cmd) = rx.recv() {
                match cmd {
                    AudioCommand::Play(cue) => {
                        let sid = match cue {
                            SoundCue::Connected => s_connect,
                            SoundCue::Disconnected => s_disconnect,
                            SoundCue::Paused => s_pause,
                            SoundCue::Resumed => s_resume,
                            SoundCue::VolumeStep => s_vol,
                            SoundCue::MuteToggle => s_mute,
                        };
                        if let Some(id) = sid {
                            unsafe {
                                AudioServicesPlaySystemSound(id);
                            }
                        }
                    }
                    AudioCommand::VolumeDelta(delta) => {
                        let script = format!(
                            "set v to output volume of (get volume settings)\n\
                             set nv to v + ({delta})\n\
                             if nv > 100 then set nv to 100\n\
                             if nv < 0 then set nv to 0\n\
                             set volume output volume nv"
                        );
                        let _ = Command::new("osascript").args(["-e", &script]).output();
                    }
                    AudioCommand::ToggleMute => {
                        let script = "set m to output muted of (get volume settings)\n\
                                      set volume output muted (not m)";
                        let _ = Command::new("osascript").args(["-e", script]).output();
                    }
                }
            }

            for sid in [
                s_connect,
                s_disconnect,
                s_pause,
                s_resume,
                s_vol,
                s_mute,
            ]
            .into_iter()
            .flatten()
            {
                unsafe {
                    let _ = AudioServicesDisposeSystemSoundID(sid);
                }
            }
        });

        Self {
            tx,
            feedback_enabled,
            volume_enabled,
        }
    }

    pub fn play(&self, cue: SoundCue) {
        if self.feedback_enabled {
            let _ = self.tx.send(AudioCommand::Play(cue));
        }
    }

    pub fn adjust_volume(&self, delta: i32) {
        if self.volume_enabled {
            let _ = self.tx.send(AudioCommand::VolumeDelta(delta));
            self.play(SoundCue::VolumeStep);
        }
    }

    pub fn toggle_mute(&self) {
        if self.volume_enabled {
            let _ = self.tx.send(AudioCommand::ToggleMute);
            self.play(SoundCue::MuteToggle);
        }
    }
}
