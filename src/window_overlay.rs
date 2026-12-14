//! Gestione overlay HUD su macOS (trasparenza, ordine finestre).

#[cfg(target_os = "macos")]
pub mod macos_window {
    use std::ffi::{c_char, c_void};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::{Window, WindowLevel};

    extern "C" {
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    const NS_WINDOW_COLLECTION_BEHAVIOR_CAN_JOIN_ALL_SPACES: usize = 1 << 0;
    const NS_WINDOW_COLLECTION_BEHAVIOR_MOVE_TO_ACTIVE_SPACE: usize = 1 << 1;
    const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY: usize = 1 << 7;
    const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY: usize = 1 << 8;
    const NS_WINDOW_BELOW: isize = -1;

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct NSRect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    }

    /// Ripristina lo sfondo nativo (non trasparente) della sola barra del titolo macOS
    /// inserendo una `NSVisualEffectView` con materiale Titlebar dentro `NSTitlebarContainerView`.
    unsafe fn ensure_normal_titlebar(ns_win: *mut c_void) {
        let get_obj: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const c_void);
        let btn_fn: unsafe extern "C" fn(*mut c_void, *const c_void, isize) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const c_void);
        let close_btn = btn_fn(ns_win, sel_registerName(c"standardWindowButton:".as_ptr()), 0);
        if close_btn.is_null() {
            return;
        }
        let sel_superview = sel_registerName(c"superview".as_ptr());
        let titlebar_view = get_obj(close_btn, sel_superview);
        if titlebar_view.is_null() {
            return;
        }
        let titlebar_container = get_obj(titlebar_view, sel_superview);
        if titlebar_container.is_null() {
            return;
        }

        let cls_nsstring = objc_getClass(c"NSString".as_ptr());
        let cls_vev = objc_getClass(c"NSVisualEffectView".as_ptr());
        if cls_nsstring.is_null() || cls_vev.is_null() {
            return;
        }
        let str_fn: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_char) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const c_void);
        let marker_id = str_fn(
            cls_nsstring,
            sel_registerName(c"stringWithUTF8String:".as_ptr()),
            c"rust_joystick_titlebar_bg".as_ptr(),
        );

        // Evita duplicati se la funzione viene richiamata più volte.
        let subviews = get_obj(titlebar_container, sel_registerName(c"subviews".as_ptr()));
        if !subviews.is_null() {
            let count_fn: unsafe extern "C" fn(*mut c_void, *const c_void) -> usize =
                std::mem::transmute(objc_msgSend as *const c_void);
            let obj_at_fn: unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let eq_fn: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> bool =
                std::mem::transmute(objc_msgSend as *const c_void);
            let sel_count = sel_registerName(c"count".as_ptr());
            let sel_obj_at = sel_registerName(c"objectAtIndex:".as_ptr());
            let sel_ident = sel_registerName(c"identifier".as_ptr());
            let sel_eq = sel_registerName(c"isEqualToString:".as_ptr());
            let n = count_fn(subviews, sel_count);
            for i in 0..n {
                let sv = obj_at_fn(subviews, sel_obj_at, i);
                if !sv.is_null() {
                    let ident = get_obj(sv, sel_ident);
                    if !ident.is_null() && eq_fn(ident, sel_eq, marker_id) {
                        return;
                    }
                }
            }
        }

        let bounds_fn: unsafe extern "C" fn(*mut c_void, *const c_void) -> NSRect =
            std::mem::transmute(objc_msgSend as *const c_void);
        let bounds = bounds_fn(titlebar_container, sel_registerName(c"bounds".as_ptr()));

        let alloc_vev = get_obj(cls_vev, sel_registerName(c"alloc".as_ptr()));
        if alloc_vev.is_null() {
            return;
        }
        let init_frame_fn: unsafe extern "C" fn(*mut c_void, *const c_void, NSRect) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const c_void);
        let vev = init_frame_fn(
            alloc_vev,
            sel_registerName(c"initWithFrame:".as_ptr()),
            bounds,
        );
        if vev.is_null() {
            return;
        }

        let set_isize: unsafe extern "C" fn(*mut c_void, *const c_void, isize) =
            std::mem::transmute(objc_msgSend as *const c_void);
        let set_usize: unsafe extern "C" fn(*mut c_void, *const c_void, usize) =
            std::mem::transmute(objc_msgSend as *const c_void);
        let set_obj: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) =
            std::mem::transmute(objc_msgSend as *const c_void);

        // NSVisualEffectMaterialTitlebar = 3, BlendingModeBehindWindow = 0, StateFollowsWindowActiveState = 0
        set_isize(vev, sel_registerName(c"setMaterial:".as_ptr()), 3);
        set_isize(vev, sel_registerName(c"setBlendingMode:".as_ptr()), 0);
        set_isize(vev, sel_registerName(c"setState:".as_ptr()), 0);
        // NSViewWidthSizable (2) | NSViewHeightSizable (16) = 18
        set_usize(vev, sel_registerName(c"setAutoresizingMask:".as_ptr()), 18);
        set_obj(vev, sel_registerName(c"setIdentifier:".as_ptr()), marker_id);

        let add_sub_fn: unsafe extern "C" fn(
            *mut c_void,
            *const c_void,
            *mut c_void,
            isize,
            *mut c_void,
        ) = std::mem::transmute(objc_msgSend as *const c_void);
        add_sub_fn(
            titlebar_container,
            sel_registerName(c"addSubview:positioned:relativeTo:".as_ptr()),
            vev,
            NS_WINDOW_BELOW,
            titlebar_view,
        );
        let rel_fn: unsafe extern "C" fn(*mut c_void, *const c_void) =
            std::mem::transmute(objc_msgSend as *const c_void);
        rel_fn(vev, sel_registerName(c"release".as_ptr()));
    }

    unsafe fn ns_window_from(window: &Window) -> Option<*mut c_void> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            return None;
        };
        let ns_view = appkit.ns_view.as_ptr();
        if ns_view.is_null() {
            return None;
        }
        let sel_window = sel_registerName(c"window".as_ptr());
        let msg_send: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const c_void);
        let ns_win = msg_send(ns_view, sel_window);
        if ns_win.is_null() {
            None
        } else {
            Some(ns_win)
        }
    }

    /// Configura la finestra Opzioni macOS come ausiliaria così che possa flottare
    /// anche sopra la finestra GPU in Full Screen nativo senza cambiare Space.
    pub fn configure_hud_for_fullscreen_overlay(hud_window: &Window) {
        unsafe {
            let Some(ns_win) = ns_window_from(hud_window) else {
                return;
            };
            let sel_get = sel_registerName(c"collectionBehavior".as_ptr());
            let sel_set = sel_registerName(c"setCollectionBehavior:".as_ptr());
            let get_fn: unsafe extern "C" fn(*mut c_void, *const c_void) -> usize =
                std::mem::transmute(objc_msgSend as *const c_void);
            let set_fn: unsafe extern "C" fn(*mut c_void, *const c_void, usize) =
                std::mem::transmute(objc_msgSend as *const c_void);
            let current = get_fn(ns_win, sel_get);
            let desired = (current
                & !NS_WINDOW_COLLECTION_BEHAVIOR_MOVE_TO_ACTIVE_SPACE
                & !NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY)
                | NS_WINDOW_COLLECTION_BEHAVIOR_CAN_JOIN_ALL_SPACES
                | NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY;
            set_fn(ns_win, sel_set, desired);

            // Assicura trasparenza reale della finestra HUD su macOS
            let sel_set_opaque = sel_registerName(c"setOpaque:".as_ptr());
            let set_bool: unsafe extern "C" fn(*mut c_void, *const c_void, bool) =
                std::mem::transmute(objc_msgSend as *const c_void);
            set_bool(ns_win, sel_set_opaque, false);

            // Mantiene la barra del titolo macOS normale (non trasparente)
            let sel_set_titlebar_transparent =
                sel_registerName(c"setTitlebarAppearsTransparent:".as_ptr());
            set_bool(ns_win, sel_set_titlebar_transparent, false);
            ensure_normal_titlebar(ns_win);

            let cls_nscolor = objc_getClass(c"NSColor".as_ptr());
            if !cls_nscolor.is_null() {
                let sel_clear = sel_registerName(c"clearColor".as_ptr());
                let get_obj: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
                    std::mem::transmute(objc_msgSend as *const c_void);
                let clear_col = get_obj(cls_nscolor, sel_clear);
                let sel_set_bg = sel_registerName(c"setBackgroundColor:".as_ptr());
                let set_obj: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) =
                    std::mem::transmute(objc_msgSend as *const c_void);
                set_obj(ns_win, sel_set_bg, clear_col);
            }
        }
    }

    pub fn set_hud_layer_transparent(hud_window: &Window) {
        unsafe {
            let Ok(handle) = hud_window.window_handle() else {
                return;
            };
            let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
                return;
            };
            let ns_view = appkit.ns_view.as_ptr();
            if ns_view.is_null() {
                return;
            }
            let sel_layer = sel_registerName(c"layer".as_ptr());
            let get_obj: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let layer = get_obj(ns_view, sel_layer);
            if !layer.is_null() {
                let sel_set_opaque = sel_registerName(c"setOpaque:".as_ptr());
                let set_bool: unsafe extern "C" fn(*mut c_void, *const c_void, bool) =
                    std::mem::transmute(objc_msgSend as *const c_void);
                set_bool(layer, sel_set_opaque, false);
            }
        }
    }

    /// `true` se l'applicazione è quella attiva (in primo piano) nel sistema macOS.
    pub fn app_is_active() -> bool {
        unsafe {
            let cls = objc_getClass(c"NSApplication".as_ptr());
            if cls.is_null() {
                return true;
            }
            let get_obj: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let app = get_obj(cls, sel_registerName(c"sharedApplication".as_ptr()));
            if app.is_null() {
                return true;
            }
            let get_bool: unsafe extern "C" fn(*mut c_void, *const c_void) -> bool =
                std::mem::transmute(objc_msgSend as *const c_void);
            get_bool(app, sel_registerName(c"isActive".as_ptr()))
        }
    }

    /// Il livello "sempre in primo piano" vale solo mentre l'app è attiva:
    /// quando si passa a un'altra app la HUD torna a livello normale.
    pub fn sync_hud_level_with_app_state(hud_window: &Window, hud_wants_top: bool, active: bool) {
        if hud_wants_top && active {
            hud_window.set_window_level(WindowLevel::AlwaysOnTop);
        } else {
            hud_window.set_window_level(WindowLevel::Normal);
        }
    }

    pub fn set_hud_window_alpha(hud_window: &Window, alpha: f32) {
        unsafe {
            if let Some(ns_win) = ns_window_from(hud_window) {
                let sel = sel_registerName(c"setAlphaValue:".as_ptr());
                let f: unsafe extern "C" fn(*mut c_void, *const c_void, f64) =
                    std::mem::transmute(objc_msgSend as *const c_void);
                f(ns_win, sel, alpha as f64);
            }
        }
    }

    /// Porta la finestra Opzioni in primo piano (anche sopra Full Screen) o la manda dietro la finestra GPU.
    pub fn set_hud_on_top(hud_window: &Window, game_window: &Window, on_top: bool) {
        configure_hud_for_fullscreen_overlay(hud_window);
        set_hud_layer_transparent(hud_window);
        if on_top {
            hud_window.set_window_level(WindowLevel::AlwaysOnTop);
            hud_window.set_minimized(false);
            hud_window.set_visible(true);
            unsafe {
                if let Some(ns_hud) = ns_window_from(hud_window) {
                    let sel_front =
                        sel_registerName(c"orderFrontRegardless".as_ptr());
                    let front_fn: unsafe extern "C" fn(*mut c_void, *const c_void) =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    front_fn(ns_hud, sel_front);
                }
            }
            hud_window.focus_window();
        } else {
            hud_window.set_window_level(WindowLevel::Normal);
            unsafe {
                if let (Some(ns_hud), Some(ns_game)) =
                    (ns_window_from(hud_window), ns_window_from(game_window))
                {
                    let sel_win_num = sel_registerName(c"windowNumber".as_ptr());
                    let win_num_fn: unsafe extern "C" fn(*mut c_void, *const c_void) -> isize =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    let game_num = win_num_fn(ns_game, sel_win_num);

                    let sel_order =
                        sel_registerName(c"orderWindow:relativeTo:".as_ptr());
                    let order_fn: unsafe extern "C" fn(*mut c_void, *const c_void, isize, isize) =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    order_fn(ns_hud, sel_order, NS_WINDOW_BELOW, game_num);
                }
            }
            game_window.focus_window();
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub mod macos_window {
    use winit::window::{Window, WindowLevel};

    pub fn configure_hud_for_fullscreen_overlay(_hud_window: &Window) {}

    pub fn set_hud_layer_transparent(_hud_window: &Window) {}

    pub fn set_hud_window_alpha(_hud_window: &Window, _alpha: f32) {}

    pub fn app_is_active() -> bool {
        true
    }

    pub fn sync_hud_level_with_app_state(hud_window: &Window, hud_wants_top: bool, _active: bool) {
        hud_window.set_window_level(if hud_wants_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        });
    }

    pub fn set_hud_on_top(hud_window: &Window, game_window: &Window, on_top: bool) {
        if on_top {
            hud_window.set_window_level(WindowLevel::AlwaysOnTop);
            hud_window.set_minimized(false);
            hud_window.focus_window();
        } else {
            hud_window.set_window_level(WindowLevel::Normal);
            game_window.focus_window();
        }
    }
}

