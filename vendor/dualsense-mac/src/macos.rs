use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::dualsense::{
    build_bt_lightbar_init_report, build_bt_output_report, build_usb_output_report,
    DualSenseOutput,
};

pub const SONY_VENDOR_ID: i32 = 0x054C;
pub const DUALSENSE_PRODUCT_ID: i32 = 0x0CE6;
pub const DUALSENSE_EDGE_PRODUCT_ID: i32 = 0x0DF2;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT32_TYPE: isize = 3;
const K_IO_HID_REPORT_TYPE_OUTPUT: u32 = 1;
const K_IO_HID_REPORT_TYPE_FEATURE: u32 = 2;

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_EVENT_LEFT_MOUSE_DRAGGED: u32 = 6;
const K_CG_EVENT_RIGHT_MOUSE_DRAGGED: u32 = 7;

const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_MOUSE_BUTTON_RIGHT: u32 = 1;
const K_CG_SCROLL_EVENT_UNIT_PIXEL: u32 = 0;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CGSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

type IOHIDManagerRef = *mut c_void;
type IOHIDDeviceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFStringRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFMutableDictionaryRef = *mut c_void;
type CFNumberRef = *const c_void;
type CFArrayRef = *const c_void;
type CGEventRef = *mut c_void;
type IOReturn = i32;

#[repr(C)]
struct CFRunLoopSourceContext {
    version: isize,
    info: *mut c_void,
    retain: Option<extern "C" fn(*const c_void) -> *const c_void>,
    release: Option<extern "C" fn(*const c_void)>,
    copy_description: Option<extern "C" fn(*const c_void) -> CFStringRef>,
    equal: Option<extern "C" fn(*const c_void, *const c_void) -> u8>,
    hash: Option<extern "C" fn(*const c_void) -> usize>,
    schedule: Option<extern "C" fn(*mut c_void, CFRunLoopRef, CFStringRef)>,
    cancel: Option<extern "C" fn(*mut c_void, CFRunLoopRef, CFStringRef)>,
    perform: Option<extern "C" fn(*mut c_void)>,
}

type IOHIDDeviceCallback =
    extern "C" fn(context: *mut c_void, result: IOReturn, sender: *mut c_void, device: IOHIDDeviceRef);

type IOHIDReportCallback = extern "C" fn(
    context: *mut c_void,
    result: IOReturn,
    sender: *mut c_void,
    report_type: u32,
    report_id: u32,
    report: *mut u8,
    report_length: isize,
);

extern "C" {
    static kCFRunLoopDefaultMode: CFStringRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    static kCFTypeArrayCallBacks: c_void;
    static kCFBooleanTrue: *const c_void;

    fn CFRelease(cf: *const c_void);
    fn CFGetTypeID(cf: *const c_void) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut u8,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopRun();
    fn CFRunLoopStop(rl: CFRunLoopRef);
    fn CFRunLoopWakeUp(rl: CFRunLoopRef);
    fn CFRunLoopSourceCreate(
        allocator: *const c_void,
        order: isize,
        context: *mut CFRunLoopSourceContext,
    ) -> CFRunLoopSourceRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopSourceSignal(source: CFRunLoopSourceRef);
    fn CFStringCreateWithBytes(
        alloc: *const c_void,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external_representation: u8,
    ) -> CFStringRef;
    fn CFNumberCreate(
        allocator: *const c_void,
        the_type: isize,
        value_ptr: *const c_void,
    ) -> CFNumberRef;
    fn CFDictionaryCreateMutable(
        allocator: *const c_void,
        capacity: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFMutableDictionaryRef;
    fn CFDictionarySetValue(
        the_dict: CFMutableDictionaryRef,
        key: *const c_void,
        value: *const c_void,
    );
    fn CFArrayCreate(
        allocator: *const c_void,
        values: *const *const c_void,
        num_values: isize,
        call_backs: *const c_void,
    ) -> CFArrayRef;

    fn IOHIDManagerCreate(allocator: *const c_void, options: u32) -> IOHIDManagerRef;
    fn IOHIDManagerSetDeviceMatchingMultiple(manager: IOHIDManagerRef, multiple: CFArrayRef);
    fn IOHIDManagerRegisterDeviceMatchingCallback(
        manager: IOHIDManagerRef,
        callback: IOHIDDeviceCallback,
        context: *mut c_void,
    );
    fn IOHIDManagerRegisterDeviceRemovalCallback(
        manager: IOHIDManagerRef,
        callback: IOHIDDeviceCallback,
        context: *mut c_void,
    );
    fn IOHIDManagerScheduleWithRunLoop(
        manager: IOHIDManagerRef,
        run_loop: CFRunLoopRef,
        run_loop_mode: CFStringRef,
    );
    fn IOHIDManagerOpen(manager: IOHIDManagerRef, options: u32) -> IOReturn;
    fn IOHIDDeviceOpen(device: IOHIDDeviceRef, options: u32) -> IOReturn;
    fn IOHIDDeviceGetProperty(device: IOHIDDeviceRef, key: CFStringRef) -> *const c_void;
    fn IOHIDDeviceGetReport(
        device: IOHIDDeviceRef,
        report_type: u32,
        report_id: isize,
        report: *mut u8,
        report_length: *mut isize,
    ) -> IOReturn;
    fn IOHIDDeviceSetReport(
        device: IOHIDDeviceRef,
        report_type: u32,
        report_id: isize,
        report: *const u8,
        report_length: isize,
    ) -> IOReturn;
    fn IOHIDDeviceRegisterInputReportCallback(
        device: IOHIDDeviceRef,
        report: *mut u8,
        report_length: isize,
        callback: IOHIDReportCallback,
        context: *mut c_void,
    );

    fn CGEventCreate(source: *const c_void) -> CGEventRef;
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        mouse_type: u32,
        mouse_cursor_position: CGPoint,
        mouse_button: u32,
    ) -> CGEventRef;
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> CGEventRef;
    fn CGEventPost(tap: u32, event: CGEventRef);
    fn CGGetActiveDisplayList(
        max_displays: u32,
        active_displays: *mut u32,
        display_count: *mut u32,
    ) -> i32;
    fn CGDisplayBounds(display: u32) -> CGRect;

    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
}

unsafe fn cf_string(s: &str) -> CFStringRef {
    CFStringCreateWithBytes(
        std::ptr::null(),
        s.as_ptr(),
        s.len() as isize,
        K_CF_STRING_ENCODING_UTF8,
        0,
    )
}

unsafe fn cf_number_i32(val: i32) -> CFNumberRef {
    CFNumberCreate(
        std::ptr::null(),
        K_CF_NUMBER_SINT32_TYPE,
        (&val as *const i32).cast::<c_void>(),
    )
}

/// Verifica se il processo ha il permesso di Accessibilità su macOS.
/// Se `prompt` è true, mostra il popup di sistema per autorizzarlo.
pub fn check_accessibility(prompt: bool) -> bool {
    unsafe {
        if !prompt {
            return AXIsProcessTrusted() != 0;
        }
        let dict = CFDictionaryCreateMutable(
            std::ptr::null(),
            1,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        let key = cf_string("AXTrustedCheckOptionPrompt");
        CFDictionarySetValue(dict, key, kCFBooleanTrue);
        let trusted = AXIsProcessTrustedWithOptions(dict) != 0;
        CFRelease(key);
        CFRelease(dict);
        trusted
    }
}

/// Ritorna la posizione corrente del cursore del mouse sullo schermo.
pub fn cursor_position() -> CGPoint {
    unsafe {
        let ev = CGEventCreate(std::ptr::null());
        if ev.is_null() {
            return CGPoint::default();
        }
        let loc = CGEventGetLocation(ev);
        CFRelease(ev);
        loc
    }
}

/// Limita il punto all'interno dei monitor attivi (supporta multi-monitor).
fn clamp_to_displays(pt: CGPoint) -> CGPoint {
    unsafe {
        let mut displays = [0u32; 16];
        let mut count: u32 = 0;
        if CGGetActiveDisplayList(16, displays.as_mut_ptr(), &mut count) != 0 || count == 0 {
            return pt;
        }
        let mut best_pt = pt;
        let mut best_dist = f64::INFINITY;
        for &d in &displays[..count as usize] {
            let r = CGDisplayBounds(d);
            let min_x = r.origin.x;
            let max_x = r.origin.x + r.size.width - 1.0;
            let min_y = r.origin.y;
            let max_y = r.origin.y + r.size.height - 1.0;
            if pt.x >= min_x && pt.x <= max_x && pt.y >= min_y && pt.y <= max_y {
                return pt;
            }
            let cx = pt.x.clamp(min_x, max_x);
            let cy = pt.y.clamp(min_y, max_y);
            let dist = (pt.x - cx).powi(2) + (pt.y - cy).powi(2);
            if dist < best_dist {
                best_dist = dist;
                best_pt = CGPoint { x: cx, y: cy };
            }
        }
        best_pt
    }
}

pub fn move_cursor_by(dx: f64, dy: f64, left_held: bool, right_held: bool) {
    let cur = cursor_position();
    let target = clamp_to_displays(CGPoint {
        x: cur.x + dx,
        y: cur.y + dy,
    });
    let (ev_type, btn) = if left_held {
        (K_CG_EVENT_LEFT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_LEFT)
    } else if right_held {
        (K_CG_EVENT_RIGHT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_RIGHT)
    } else {
        (K_CG_EVENT_MOUSE_MOVED, K_CG_MOUSE_BUTTON_LEFT)
    };
    unsafe {
        let ev = CGEventCreateMouseEvent(std::ptr::null(), ev_type, target, btn);
        if !ev.is_null() {
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev);
        }
    }
}

pub fn post_mouse_button(right: bool, down: bool) {
    let cur = cursor_position();
    let (ev_type, btn) = match (right, down) {
        (false, true) => (K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_LEFT),
        (false, false) => (K_CG_EVENT_LEFT_MOUSE_UP, K_CG_MOUSE_BUTTON_LEFT),
        (true, true) => (K_CG_EVENT_RIGHT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_RIGHT),
        (true, false) => (K_CG_EVENT_RIGHT_MOUSE_UP, K_CG_MOUSE_BUTTON_RIGHT),
    };
    unsafe {
        let ev = CGEventCreateMouseEvent(std::ptr::null(), ev_type, cur, btn);
        if !ev.is_null() {
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev);
        }
    }
}

pub fn post_click(right: bool) {
    post_mouse_button(right, true);
    post_mouse_button(right, false);
}

pub fn post_scroll_pixels(dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    unsafe {
        let ev = CGEventCreateScrollWheelEvent2(
            std::ptr::null(),
            K_CG_SCROLL_EVENT_UNIT_PIXEL,
            2,
            dy,
            dx,
            0,
        );
        if !ev.is_null() {
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev);
        }
    }
}

pub trait HidHandler {
    fn on_connect(&mut self);
    fn on_disconnect(&mut self);
    fn on_report(&mut self, report: &[u8]);
}

/// Canale thread-safe e non bloccante per inviare Output Report HID (rumble, LED, grilletti)
/// al thread `dualsense-hid` che possiede `IOHIDManager`.
#[derive(Clone, Default)]
pub struct OutputChannel {
    inner: Arc<OutputChannelInner>,
}

#[derive(Default)]
struct OutputChannelInner {
    pending: Mutex<Option<DualSenseOutput>>,
    last_desired: Mutex<Option<DualSenseOutput>>,
    waker: Mutex<Option<(usize, usize)>>,
    last_io_return: AtomicI32,
    sent_count: AtomicU64,
    usb_connected: AtomicBool,
    bluetooth_connected: AtomicBool,
    bluetooth_output_enabled: AtomicBool,
}

impl OutputChannel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Accoda un nuovo stato di feedback (coalescing automatico sull'ultimo stato) e sveglia il RunLoop HID.
    pub fn send(&self, output: DualSenseOutput) {
        if let Ok(mut guard) = self.inner.pending.lock() {
            *guard = Some(output);
        }
        if let Ok(mut guard) = self.inner.last_desired.lock() {
            *guard = Some(output);
        }
        self.wake();
    }

    fn wake(&self) {
        if let Ok(guard) = self.inner.waker.lock() {
            if let Some((rl_addr, src_addr)) = *guard {
                unsafe {
                    CFRunLoopSourceSignal(src_addr as CFRunLoopSourceRef);
                    CFRunLoopWakeUp(rl_addr as CFRunLoopRef);
                }
            }
        }
    }

    fn attach_waker(&self, rl: CFRunLoopRef, source: CFRunLoopSourceRef) {
        if let Ok(mut guard) = self.inner.waker.lock() {
            *guard = Some((rl as usize, source as usize));
        }
    }

    fn detach_waker(&self) {
        if let Ok(mut guard) = self.inner.waker.lock() {
            *guard = None;
        }
    }

    fn take_pending(&self) -> Option<DualSenseOutput> {
        self.inner.pending.lock().ok().and_then(|mut g| g.take())
    }

    fn last_desired(&self) -> Option<DualSenseOutput> {
        self.inner.last_desired.lock().ok().and_then(|g| *g)
    }

    /// Ultimo codice `IOReturn` restituito da `IOHIDDeviceSetReport` (`0` = successo).
    pub fn last_io_return(&self) -> i32 {
        self.inner.last_io_return.load(Ordering::Relaxed)
    }

    /// Numero totale di Output Report inviati al controller.
    pub fn sent_count(&self) -> u64 {
        self.inner.sent_count.load(Ordering::Relaxed)
    }

    /// Indica se almeno un DualSense è connesso via USB.
    pub fn is_usb_connected(&self) -> bool {
        self.inner.usb_connected.load(Ordering::Relaxed)
    }

    /// Indica se almeno un DualSense è connesso via Bluetooth.
    pub fn is_bluetooth_connected(&self) -> bool {
        self.inner.bluetooth_connected.load(Ordering::Relaxed)
    }

    /// Abilita o disabilita l'invio di Output Report HID su dispositivi Bluetooth.
    pub fn set_bluetooth_output_enabled(&self, enabled: bool) {
        self.inner
            .bluetooth_output_enabled
            .store(enabled, Ordering::Relaxed);
    }

    /// Indica se l'invio di Output Report HID via Bluetooth è abilitato.
    pub fn is_bluetooth_output_enabled(&self) -> bool {
        self.inner.bluetooth_output_enabled.load(Ordering::Relaxed)
    }

    fn set_transport_flags(&self, has_usb: bool, has_bt: bool) {
        self.inner.usb_connected.store(has_usb, Ordering::Relaxed);
        self.inner
            .bluetooth_connected
            .store(has_bt, Ordering::Relaxed);
    }
}

struct DeviceEntry {
    device: IOHIDDeviceRef,
    is_bluetooth: bool,
    bt_seq: u8,
    bt_lightbar_inited: bool,
    usb_use_63: bool,
}

struct CallbackCtx {
    handler: Box<dyn HidHandler>,
    buffers: HashMap<usize, Box<[u8; 128]>>,
    devices: HashMap<usize, DeviceEntry>,
    output_channel: Option<OutputChannel>,
}

fn refresh_transport_flags(ctx: &CallbackCtx) {
    if let Some(chan) = ctx.output_channel.as_ref() {
        let has_usb = ctx.devices.values().any(|d| !d.is_bluetooth);
        let has_bt = ctx.devices.values().any(|d| d.is_bluetooth);
        chan.set_transport_flags(has_usb, has_bt);
    }
}

unsafe fn detect_bluetooth_transport(device: IOHIDDeviceRef) -> bool {
    let key = cf_string("Transport");
    let val = IOHIDDeviceGetProperty(device, key);
    CFRelease(key);
    if val.is_null() || CFGetTypeID(val) != CFStringGetTypeID() {
        return false;
    }
    let mut buf = [0u8; 64];
    if CFStringGetCString(
        val as CFStringRef,
        buf.as_mut_ptr(),
        buf.len() as isize,
        K_CF_STRING_ENCODING_UTF8,
    ) != 0
    {
        let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        if let Ok(s) = std::str::from_utf8(&buf[..len]) {
            return s.to_ascii_lowercase().contains("bluetooth");
        }
    }
    false
}

unsafe fn send_bt_lightbar_init(entry: &mut DeviceEntry) {
    if !entry.is_bluetooth || entry.bt_lightbar_inited {
        return;
    }
    let report = build_bt_lightbar_init_report(entry.bt_seq);
    entry.bt_seq = entry.bt_seq.wrapping_add(1) & 0x0F;
    let _ = IOHIDDeviceSetReport(
        entry.device,
        K_IO_HID_REPORT_TYPE_OUTPUT,
        0x31,
        report.as_ptr(),
        report.len() as isize,
    );
    entry.bt_lightbar_inited = true;
}

/// Invia un Output Report HID al controller: `0x02` su USB oppure `0x31` (con CRC-32) su Bluetooth
/// se `allow_bluetooth` è true.
unsafe fn send_output_to_device(
    entry: &mut DeviceEntry,
    output: &DualSenseOutput,
    allow_bluetooth: bool,
) -> Option<IOReturn> {
    if entry.is_bluetooth {
        if !allow_bluetooth {
            return None;
        }
        if !entry.bt_lightbar_inited {
            send_bt_lightbar_init(entry);
        }
        let report = build_bt_output_report(output, entry.bt_seq);
        entry.bt_seq = entry.bt_seq.wrapping_add(1) & 0x0F;
        let ret = IOHIDDeviceSetReport(
            entry.device,
            K_IO_HID_REPORT_TYPE_OUTPUT,
            0x31,
            report.as_ptr(),
            report.len() as isize,
        );
        return Some(ret);
    }

    let usb48 = build_usb_output_report(output);
    let ret = if !entry.usb_use_63 {
        let r48 = IOHIDDeviceSetReport(
            entry.device,
            K_IO_HID_REPORT_TYPE_OUTPUT,
            0x02,
            usb48.as_ptr(),
            usb48.len() as isize,
        );
        if r48 == 0 {
            0
        } else {
            // Alcuni firmware / DualSense Edge su USB richiedono 63 byte
            let mut usb63 = [0u8; 63];
            usb63[..48].copy_from_slice(&usb48);
            let r63 = IOHIDDeviceSetReport(
                entry.device,
                K_IO_HID_REPORT_TYPE_OUTPUT,
                0x02,
                usb63.as_ptr(),
                usb63.len() as isize,
            );
            if r63 == 0 {
                entry.usb_use_63 = true;
            }
            r63
        }
    } else {
        let mut usb63 = [0u8; 63];
        usb63[..48].copy_from_slice(&usb48);
        IOHIDDeviceSetReport(
            entry.device,
            K_IO_HID_REPORT_TYPE_OUTPUT,
            0x02,
            usb63.as_ptr(),
            usb63.len() as isize,
        )
    };
    Some(ret)
}

extern "C" fn on_output_source_perform(info: *mut c_void) {
    if info.is_null() {
        return;
    }
    unsafe {
        let ctx = &mut *(info as *mut CallbackCtx);
        let Some(chan) = ctx.output_channel.as_ref() else {
            return;
        };
        let Some(output) = chan.take_pending() else {
            return;
        };
        let allow_bt = chan.is_bluetooth_output_enabled();
        for entry in ctx.devices.values_mut() {
            if let Some(ret) = send_output_to_device(entry, &output, allow_bt) {
                chan.inner.last_io_return.store(ret, Ordering::Relaxed);
                chan.inner.sent_count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

extern "C" fn on_device_matched(
    context: *mut c_void,
    _result: IOReturn,
    _sender: *mut c_void,
    device: IOHIDDeviceRef,
) {
    if context.is_null() || device.is_null() {
        return;
    }
    unsafe {
        let ctx = &mut *(context as *mut CallbackCtx);
        let _ = IOHIDDeviceOpen(device, 0);

        // Richiede Feature Report 0x05 (calibrazione): su Bluetooth attiva i report completi 0x31
        // che includono le coordinate 12-bit del touchpad!
        let mut feat_buf = [0u8; 64];
        let mut feat_len: isize = 41;
        let _ = IOHIDDeviceGetReport(
            device,
            K_IO_HID_REPORT_TYPE_FEATURE,
            0x05,
            feat_buf.as_mut_ptr(),
            &mut feat_len,
        );

        let is_bluetooth = detect_bluetooth_transport(device);
        let key = device as usize;
        let mut buf = Box::new([0u8; 128]);
        let ptr = buf.as_mut_ptr();
        let len = buf.len() as isize;
        ctx.buffers.insert(key, buf);

        let mut entry = DeviceEntry {
            device,
            is_bluetooth,
            bt_seq: 0,
            bt_lightbar_inited: false,
            usb_use_63: false,
        };
        if let Some(chan) = ctx.output_channel.as_ref() {
            let allow_bt = chan.is_bluetooth_output_enabled();
            if is_bluetooth && allow_bt {
                send_bt_lightbar_init(&mut entry);
            }
            if let Some(desired) = chan.last_desired() {
                if let Some(ret) = send_output_to_device(&mut entry, &desired, allow_bt) {
                    chan.inner.last_io_return.store(ret, Ordering::Relaxed);
                    chan.inner.sent_count.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        ctx.devices.insert(key, entry);
        refresh_transport_flags(ctx);

        IOHIDDeviceRegisterInputReportCallback(device, ptr, len, on_input_report, context);
        ctx.handler.on_connect();
    }
}

extern "C" fn on_device_removed(
    context: *mut c_void,
    _result: IOReturn,
    _sender: *mut c_void,
    device: IOHIDDeviceRef,
) {
    if context.is_null() || device.is_null() {
        return;
    }
    unsafe {
        let ctx = &mut *(context as *mut CallbackCtx);
        let key = device as usize;
        ctx.buffers.remove(&key);
        ctx.devices.remove(&key);
        refresh_transport_flags(ctx);
        ctx.handler.on_disconnect();
    }
}

extern "C" fn on_input_report(
    context: *mut c_void,
    _result: IOReturn,
    sender: *mut c_void,
    _report_type: u32,
    _report_id: u32,
    report: *mut u8,
    report_length: isize,
) {
    if context.is_null() || report.is_null() || report_length <= 0 {
        return;
    }
    unsafe {
        let ctx = &mut *(context as *mut CallbackCtx);
        let slice = std::slice::from_raw_parts(report, report_length as usize);

        // Affina il rilevamento USB vs Bluetooth in base al Report ID reale ricevuto dal pad
        if !sender.is_null() && !slice.is_empty() {
            let detected_bt = match slice[0] {
                0x31 if slice.len() >= 43 => Some(true),
                0x01 if slice.len() >= 42 => Some(false),
                _ => None,
            };
            if let Some(is_bt) = detected_bt {
                let allow_bt = ctx
                    .output_channel
                    .as_ref()
                    .is_some_and(|c| c.is_bluetooth_output_enabled());
                let mut changed = false;
                if let Some(entry) = ctx.devices.get_mut(&(sender as usize)) {
                    if entry.is_bluetooth != is_bt {
                        entry.is_bluetooth = is_bt;
                        if is_bt && allow_bt && !entry.bt_lightbar_inited {
                            send_bt_lightbar_init(entry);
                        }
                        changed = true;
                    }
                }
                if changed {
                    refresh_transport_flags(ctx);
                }
            }
        }

        ctx.handler.on_report(slice);
    }
}

unsafe fn make_match_dict(vendor_id: i32, product_id: i32) -> CFMutableDictionaryRef {
    let dict = CFDictionaryCreateMutable(
        std::ptr::null(),
        2,
        &kCFTypeDictionaryKeyCallBacks,
        &kCFTypeDictionaryValueCallBacks,
    );
    let k_vid = cf_string("VendorID");
    let v_vid = cf_number_i32(vendor_id);
    let k_pid = cf_string("ProductID");
    let v_pid = cf_number_i32(product_id);
    CFDictionarySetValue(dict, k_vid, v_vid);
    CFDictionarySetValue(dict, k_pid, v_pid);
    CFRelease(k_vid);
    CFRelease(v_vid);
    CFRelease(k_pid);
    CFRelease(v_pid);
    dict
}

/// Avvia il loop IOHIDManager in ascolto di DualSense / DualSense Edge (USB e Bluetooth).
pub fn run_hid_loop(handler: Box<dyn HidHandler>) -> Result<(), String> {
    run_hid_loop_with_output(handler, None)
}

/// Avvia il loop IOHIDManager con supporto opzionale all'invio di Output Report (rumble, LED, grilletti).
pub fn run_hid_loop_with_output(
    handler: Box<dyn HidHandler>,
    output_channel: Option<OutputChannel>,
) -> Result<(), String> {
    unsafe {
        let manager = IOHIDManagerCreate(std::ptr::null(), 0);
        if manager.is_null() {
            return Err("Impossibile creare IOHIDManager".into());
        }

        let d1 = make_match_dict(SONY_VENDOR_ID, DUALSENSE_PRODUCT_ID);
        let d2 = make_match_dict(SONY_VENDOR_ID, DUALSENSE_EDGE_PRODUCT_ID);
        let dicts = [d1 as *const c_void, d2 as *const c_void];
        let arr = CFArrayCreate(
            std::ptr::null(),
            dicts.as_ptr(),
            dicts.len() as isize,
            &kCFTypeArrayCallBacks,
        );
        IOHIDManagerSetDeviceMatchingMultiple(manager, arr);
        CFRelease(arr);
        CFRelease(d1);
        CFRelease(d2);

        let chan_for_waker = output_channel.clone();
        let ctx = Box::into_raw(Box::new(CallbackCtx {
            handler,
            buffers: HashMap::new(),
            devices: HashMap::new(),
            output_channel,
        })) as *mut c_void;

        IOHIDManagerRegisterDeviceMatchingCallback(manager, on_device_matched, ctx);
        IOHIDManagerRegisterDeviceRemovalCallback(manager, on_device_removed, ctx);

        let rl = CFRunLoopGetCurrent();
        IOHIDManagerScheduleWithRunLoop(manager, rl, kCFRunLoopDefaultMode);

        let mut source: CFRunLoopSourceRef = std::ptr::null_mut();
        if let Some(chan) = chan_for_waker.as_ref() {
            let mut src_ctx = CFRunLoopSourceContext {
                version: 0,
                info: ctx,
                retain: None,
                release: None,
                copy_description: None,
                equal: None,
                hash: None,
                schedule: None,
                cancel: None,
                perform: Some(on_output_source_perform),
            };
            source = CFRunLoopSourceCreate(std::ptr::null(), 0, &mut src_ctx);
            if !source.is_null() {
                CFRunLoopAddSource(rl, source, kCFRunLoopDefaultMode);
                chan.attach_waker(rl, source);
            }
        }

        let ret = IOHIDManagerOpen(manager, 0);
        if ret != 0 {
            if let Some(chan) = chan_for_waker.as_ref() {
                chan.detach_waker();
            }
            if !source.is_null() {
                CFRelease(source);
            }
            let _ = Box::from_raw(ctx as *mut CallbackCtx);
            CFRelease(manager);
            return Err(format!("IOHIDManagerOpen fallito con codice 0x{ret:08x}"));
        }

        // Gestione pulita di Ctrl+C non necessaria per forzare stop immediato,
        // CFRunLoopRun termina con SIGINT del processo.
        let _ = CFRunLoopStop;
        CFRunLoopRun();

        if let Some(chan) = chan_for_waker.as_ref() {
            chan.detach_waker();
        }
        if !source.is_null() {
            CFRelease(source);
        }
        let _ = Box::from_raw(ctx as *mut CallbackCtx);
        CFRelease(manager);
        Ok(())
    }
}
