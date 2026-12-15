//! Monitoraggio Apple Magic Trackpad & Apple Magic Mouse macOS tramite MultitouchSupport.framework.
//! Caricamento dinamico via `dlopen` per compatibilità e fallback sicuro.

#[derive(Clone, Copy, Debug, Default)]
pub struct TrackpadFinger {
    #[allow(dead_code)]
    pub id: i32,
    /// Coordinata X normalizzata `[0.0 .. 1.0]` (sinistra -> destra)
    pub x: f32,
    /// Coordinata Y normalizzata `[0.0 .. 1.0]` (basso -> alto nei dati grezzi MT)
    pub y: f32,
    /// Area di contatto del dito
    pub size: f32,
    /// Orientamento in radianti
    #[allow(dead_code)]
    pub angle: f32,
    /// Stato contatto MT (1..=4 attivo)
    #[allow(dead_code)]
    pub state: i32,
}

#[derive(Clone, Debug, Default)]
pub struct TrackpadSnapshot {
    pub connected: bool,
    pub external_magic_trackpad: bool,
    pub device_count: usize,
    pub fingers: Vec<TrackpadFinger>,
    pub magic_mouse_connected: bool,
    pub magic_mouse_count: usize,
    pub magic_mouse_fingers: Vec<TrackpadFinger>,
}

#[cfg(target_os = "macos")]
mod macos_mt {
    use super::{TrackpadFinger, TrackpadSnapshot};
    use std::ffi::{c_char, c_void};
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;

    const RTLD_LAZY: i32 = 0x1;

    extern "C" {
        fn dlopen(filename: *const c_char, flag: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTPoint {
        x: f32,
        y: f32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTVector {
        position: MTPoint,
        velocity: MTPoint,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTTouch {
        frame: i32,
        timestamp: f64,
        identifier: i32,
        state: i32,
        finger_id: i32,
        hand_id: i32,
        normalized: MTVector,
        size: f32,
        zero1: i32,
        angle: f32,
        major_axis: f32,
        minor_axis: f32,
        unknown: MTVector,
        zero2: [i32; 2],
        density: f32,
    }

    type MTContactCallback =
        extern "C" fn(*mut c_void, *const MTTouch, i32, f64, i32) -> i32;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum MtDeviceKind {
        Trackpad,
        MagicMouse,
    }

    struct SharedMtState {
        device_kinds: [(usize, MtDeviceKind); 8],
        device_kind_count: usize,
        trackpad_fingers: [TrackpadFinger; 16],
        trackpad_finger_count: usize,
        mouse_fingers: [TrackpadFinger; 16],
        mouse_finger_count: usize,
    }

    impl Default for SharedMtState {
        fn default() -> Self {
            Self {
                device_kinds: [(0, MtDeviceKind::Trackpad); 8],
                device_kind_count: 0,
                trackpad_fingers: [TrackpadFinger::default(); 16],
                trackpad_finger_count: 0,
                mouse_fingers: [TrackpadFinger::default(); 16],
                mouse_finger_count: 0,
            }
        }
    }

    static MT_SHARED: OnceLock<Mutex<SharedMtState>> = OnceLock::new();

    fn shared() -> &'static Mutex<SharedMtState> {
        MT_SHARED.get_or_init(|| Mutex::new(SharedMtState::default()))
    }

    extern "C" fn contact_callback(
        device: *mut c_void,
        data: *const MTTouch,
        n_fingers: i32,
        _timestamp: f64,
        _frame: i32,
    ) -> i32 {
        if let Ok(mut guard) = shared().lock() {
            let dev_addr = device as usize;
            let kind = guard.device_kinds[..guard.device_kind_count]
                .iter()
                .find(|(addr, _)| *addr == dev_addr)
                .map(|(_, k)| *k)
                .unwrap_or(MtDeviceKind::Trackpad);

            let mut parsed = [TrackpadFinger::default(); 16];
            let mut count = 0usize;
            if !data.is_null() && n_fingers > 0 {
                let n = (n_fingers as usize).min(16);
                let touches = unsafe { std::slice::from_raw_parts(data, n) };
                for t in touches {
                    // Stati 1..=4 rappresentano un contatto attivo sulla superficie
                    if (1..=4).contains(&t.state)
                        && t.normalized.position.x.is_finite()
                        && t.normalized.position.y.is_finite()
                    {
                        parsed[count] = TrackpadFinger {
                            id: t.identifier,
                            x: t.normalized.position.x.clamp(0.0, 1.0),
                            y: t.normalized.position.y.clamp(0.0, 1.0),
                            size: t.size.max(0.0),
                            angle: t.angle,
                            state: t.state,
                        };
                        count += 1;
                    }
                }
            }
            match kind {
                MtDeviceKind::Trackpad => {
                    guard.trackpad_fingers[..count].copy_from_slice(&parsed[..count]);
                    guard.trackpad_finger_count = count;
                }
                MtDeviceKind::MagicMouse => {
                    guard.mouse_fingers[..count].copy_from_slice(&parsed[..count]);
                    guard.mouse_finger_count = count;
                }
            }
        }
        0
    }

    struct MtApi {
        create_list: unsafe extern "C" fn() -> *mut c_void,
        is_built_in: unsafe extern "C" fn(*mut c_void) -> bool,
        get_family_id: Option<unsafe extern "C" fn(*mut c_void, *mut i32) -> i32>,
        get_surface_dims: Option<unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> i32>,
        register_cb: unsafe extern "C" fn(*mut c_void, MTContactCallback),
        unregister_cb: unsafe extern "C" fn(*mut c_void, MTContactCallback),
        device_start: unsafe extern "C" fn(*mut c_void, i32) -> i32,
        device_stop: unsafe extern "C" fn(*mut c_void) -> i32,
        cf_array_get_count: unsafe extern "C" fn(*mut c_void) -> isize,
        cf_array_get_value_at_index: unsafe extern "C" fn(*mut c_void, isize) -> *mut c_void,
        cf_release: unsafe extern "C" fn(*mut c_void),
    }

    impl MtApi {
        unsafe fn load() -> Option<Self> {
            let mt_handle = dlopen(
                c"/System/Library/PrivateFrameworks/MultitouchSupport.framework/MultitouchSupport"
                    .as_ptr(),
                RTLD_LAZY,
            );
            let cf_handle = dlopen(
                c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation".as_ptr(),
                RTLD_LAZY,
            );
            if mt_handle.is_null() || cf_handle.is_null() {
                return None;
            }
            let sym = |h: *mut c_void, name: &std::ffi::CStr| -> Option<*mut c_void> {
                let p = dlsym(h, name.as_ptr());
                if p.is_null() {
                    None
                } else {
                    Some(p)
                }
            };
            Some(Self {
                create_list: std::mem::transmute(sym(mt_handle, c"MTDeviceCreateList")?),
                is_built_in: std::mem::transmute(sym(mt_handle, c"MTDeviceIsBuiltIn")?),
                get_family_id: sym(mt_handle, c"MTDeviceGetFamilyID")
                    .map(|p| std::mem::transmute(p)),
                get_surface_dims: sym(mt_handle, c"MTDeviceGetSensorSurfaceDimensions")
                    .map(|p| std::mem::transmute(p)),
                register_cb: std::mem::transmute(sym(
                    mt_handle,
                    c"MTRegisterContactFrameCallback",
                )?),
                unregister_cb: std::mem::transmute(sym(
                    mt_handle,
                    c"MTUnregisterContactFrameCallback",
                )?),
                device_start: std::mem::transmute(sym(mt_handle, c"MTDeviceStart")?),
                device_stop: std::mem::transmute(sym(mt_handle, c"MTDeviceStop")?),
                cf_array_get_count: std::mem::transmute(sym(cf_handle, c"CFArrayGetCount")?),
                cf_array_get_value_at_index: std::mem::transmute(sym(
                    cf_handle,
                    c"CFArrayGetValueAtIndex",
                )?),
                cf_release: std::mem::transmute(sym(cf_handle, c"CFRelease")?),
            })
        }

        unsafe fn classify_device(&self, dev: *mut c_void) -> MtDeviceKind {
            if let Some(f) = self.get_family_id {
                let mut fam: i32 = 0;
                if f(dev, &mut fam) == 0 && (fam == 112 || fam == 113) {
                    return MtDeviceKind::MagicMouse;
                }
            }
            if let Some(f) = self.get_surface_dims {
                let (mut w, mut h) = (0i32, 0i32);
                if f(dev, &mut w, &mut h) == 0 && w > 0 && h > 0 && w < h {
                    return MtDeviceKind::MagicMouse;
                }
            }
            MtDeviceKind::Trackpad
        }
    }

    pub struct TrackpadMonitor {
        api: Option<MtApi>,
        devices: Vec<usize>,
        trackpad_count: usize,
        magic_mouse_count: usize,
        external_magic_trackpad: bool,
        last_scan: Instant,
    }

    impl TrackpadMonitor {
        pub fn new() -> Self {
            let api = unsafe { MtApi::load() };
            let mut monitor = Self {
                api,
                devices: Vec::new(),
                trackpad_count: 0,
                magic_mouse_count: 0,
                external_magic_trackpad: false,
                last_scan: Instant::now(),
            };
            monitor.scan_devices();
            monitor
        }

        fn scan_devices(&mut self) {
            self.stop_devices();
            let Some(api) = &self.api else {
                return;
            };
            let mut kinds = [(0usize, MtDeviceKind::Trackpad); 8];
            let mut kind_count = 0usize;
            unsafe {
                let list = (api.create_list)();
                if list.is_null() {
                    return;
                }
                let count = (api.cf_array_get_count)(list);
                for i in 0..count {
                    let dev = (api.cf_array_get_value_at_index)(list, i);
                    if dev.is_null() {
                        continue;
                    }
                    let kind = api.classify_device(dev);
                    match kind {
                        MtDeviceKind::Trackpad => {
                            self.trackpad_count += 1;
                            if !(api.is_built_in)(dev) {
                                self.external_magic_trackpad = true;
                            }
                        }
                        MtDeviceKind::MagicMouse => {
                            self.magic_mouse_count += 1;
                        }
                    }
                    if kind_count < kinds.len() {
                        kinds[kind_count] = (dev as usize, kind);
                        kind_count += 1;
                    }
                    (api.register_cb)(dev, contact_callback);
                    (api.device_start)(dev, 0);
                    self.devices.push(dev as usize);
                }
                (api.cf_release)(list);
            }
            if let Ok(mut guard) = shared().lock() {
                guard.device_kinds = kinds;
                guard.device_kind_count = kind_count;
            }
        }

        fn stop_devices(&mut self) {
            if let Some(api) = &self.api {
                for dev_addr in self.devices.drain(..) {
                    let dev = dev_addr as *mut c_void;
                    unsafe {
                        (api.unregister_cb)(dev, contact_callback);
                        (api.device_stop)(dev);
                    }
                }
            }
            self.trackpad_count = 0;
            self.magic_mouse_count = 0;
            self.external_magic_trackpad = false;
            if let Ok(mut guard) = shared().lock() {
                guard.device_kind_count = 0;
                guard.trackpad_finger_count = 0;
                guard.mouse_finger_count = 0;
            }
        }

        pub fn refresh_if_needed(&mut self) {
            if self.last_scan.elapsed().as_secs_f32() < 2.5 {
                return;
            }
            self.last_scan = Instant::now();
            let Some(api) = &self.api else {
                return;
            };
            let current_count = unsafe {
                let list = (api.create_list)();
                if list.is_null() {
                    0
                } else {
                    let c = (api.cf_array_get_count)(list) as usize;
                    (api.cf_release)(list);
                    c
                }
            };
            if current_count != self.devices.len() {
                self.scan_devices();
            }
        }

        pub fn snapshot(&self) -> TrackpadSnapshot {
            let (fingers, magic_mouse_fingers) = if let Ok(guard) = shared().lock() {
                (
                    guard.trackpad_fingers[..guard.trackpad_finger_count].to_vec(),
                    guard.mouse_fingers[..guard.mouse_finger_count].to_vec(),
                )
            } else {
                (Vec::new(), Vec::new())
            };
            TrackpadSnapshot {
                connected: self.trackpad_count > 0,
                external_magic_trackpad: self.external_magic_trackpad,
                device_count: self.trackpad_count,
                fingers,
                magic_mouse_connected: self.magic_mouse_count > 0,
                magic_mouse_count: self.magic_mouse_count,
                magic_mouse_fingers,
            }
        }
    }

    impl Drop for TrackpadMonitor {
        fn drop(&mut self) {
            self.stop_devices();
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod macos_mt {
    use super::TrackpadSnapshot;

    pub struct TrackpadMonitor;

    impl TrackpadMonitor {
        pub fn new() -> Self {
            Self
        }
        pub fn refresh_if_needed(&mut self) {}
        pub fn snapshot(&self) -> TrackpadSnapshot {
            TrackpadSnapshot::default()
        }
    }
}

pub use macos_mt::TrackpadMonitor;
