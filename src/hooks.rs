use crate::bridge::{BridgeCommand, VideoBridge};
use crate::config::{AppConfig, CURSOR_SIZE_STEP, MAX_CURSOR_SIZE, MIN_CURSOR_SIZE};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, HHOOK, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDOWN,
    XBUTTON1, XBUTTON2,
};

#[derive(Debug, Clone, Copy)]
pub enum MouseHookEvent {
    Move(i32, i32),
    ButtonDown { is_left: bool, x: i32, y: i32 },
    ButtonUp { is_left: bool },
    CursorSizeChanged(u32),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TrayRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl TrayRect {
    pub fn contains(&self, px: i32, py: i32) -> bool {
        if self.w <= 0 || self.h <= 0 {
            return false;
        }
        // Slightly generous 4px margin around the tray icon for effortless wheel scrolling
        px >= self.x - 4
            && px <= self.x + self.w + 4
            && py >= self.y - 4
            && py <= self.y + self.h + 4
    }
}

struct HookContext {
    config: Arc<Mutex<AppConfig>>,
    bridge: Arc<VideoBridge>,
    tray_rect: Arc<Mutex<TrayRect>>,
    tray_hovered: Arc<AtomicBool>,
    event_tx: std::sync::mpsc::Sender<MouseHookEvent>,
    on_size_changed: Box<dyn Fn(u32) + Send + Sync>,
}

static HOOK_CTX: OnceLock<HookContext> = OnceLock::new();
static HOOK_THREAD_ID: AtomicI32 = AtomicI32::new(0);

pub fn start_mouse_hook(
    config: Arc<Mutex<AppConfig>>,
    bridge: Arc<VideoBridge>,
    tray_rect: Arc<Mutex<TrayRect>>,
    tray_hovered: Arc<AtomicBool>,
    event_tx: std::sync::mpsc::Sender<MouseHookEvent>,
    on_size_changed: impl Fn(u32) + Send + Sync + 'static,
) {
    let _ = HOOK_CTX.set(HookContext {
        config,
        bridge,
        tray_rect,
        tray_hovered,
        event_tx,
        on_size_changed: Box::new(on_size_changed),
    });

    thread::spawn(|| unsafe {
        let tid = windows_sys::Win32::System::Threading::GetCurrentThreadId();
        HOOK_THREAD_ID.store(tid as i32, Ordering::SeqCst);

        let hook: HHOOK = SetWindowsHookExW(
            WH_MOUSE_LL,
            Some(low_level_mouse_proc),
            std::ptr::null_mut(),
            0,
        );
        if hook.is_null() {
            return;
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(hook);
    });
}

pub fn stop_mouse_hook() {
    let tid = HOOK_THREAD_ID.load(Ordering::SeqCst);
    if tid > 0 {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                tid as u32,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                0,
                0,
            );
        }
    }
}

unsafe extern "system" fn low_level_mouse_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        if let Some(ctx) = HOOK_CTX.get() {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            let x = info.pt.x;
            let y = info.pt.y;
            let msg = wparam as u32;

            match msg {
                WM_MOUSEMOVE => {
                    let _ = ctx.event_tx.send(MouseHookEvent::Move(x, y));
                }
                WM_LBUTTONDOWN => {
                    let _ = ctx
                        .event_tx
                        .send(MouseHookEvent::ButtonDown { is_left: true, x, y });
                }
                WM_LBUTTONUP => {
                    let _ = ctx
                        .event_tx
                        .send(MouseHookEvent::ButtonUp { is_left: true });
                }
                WM_RBUTTONDOWN => {
                    let _ = ctx.event_tx.send(MouseHookEvent::ButtonDown {
                        is_left: false,
                        x,
                        y,
                    });
                }
                WM_RBUTTONUP => {
                    let _ = ctx
                        .event_tx
                        .send(MouseHookEvent::ButtonUp { is_left: false });
                }
                WM_MOUSEWHEEL => {
                    let in_rect = ctx
                        .tray_rect
                        .lock()
                        .map(|r| r.contains(x, y))
                        .unwrap_or(false);
                    let hovered = ctx.tray_hovered.load(Ordering::Relaxed);
                    if in_rect || hovered {
                        let delta = ((info.mouseData >> 16) as i16) as i32;
                        let step = if delta > 0 {
                            CURSOR_SIZE_STEP
                        } else {
                            -CURSOR_SIZE_STEP
                        };
                        let new_size = {
                            let mut cfg = ctx.config.lock().unwrap();
                            let next = (cfg.cursor_size as i32 + step)
                                .clamp(MIN_CURSOR_SIZE as i32, MAX_CURSOR_SIZE as i32)
                                as u32;
                            cfg.cursor_size = next;
                            cfg.save();
                            next
                        };
                        let _ = ctx
                            .event_tx
                            .send(MouseHookEvent::CursorSizeChanged(new_size));
                        (ctx.on_size_changed)(new_size);
                        // Swallow wheel event so underlying taskbar/window does not scroll
                        return 1;
                    }
                }
                WM_XBUTTONDOWN => {
                    if should_intercept_video_side_button(ctx) {
                        let button = (info.mouseData >> 16) as u16;
                        // XBUTTON1 = Back -> seek backward; XBUTTON2 = Forward -> seek forward
                        let direction = if button == XBUTTON1 {
                            -1
                        } else if button == XBUTTON2 {
                            1
                        } else {
                            0
                        };
                        if direction != 0 {
                            let custom_step = {
                                let cfg = ctx.config.lock().unwrap();
                                if cfg.video.use_custom_step {
                                    Some(cfg.video.custom_step_seconds.max(0.5))
                                } else {
                                    None
                                }
                            };
                            ctx.bridge.send_command(BridgeCommand::Seek {
                                direction,
                                custom_step,
                            });
                            return 1;
                        }
                    }
                }
                WM_MBUTTONDOWN => {
                    if should_intercept_video_middle_click(ctx) {
                        ctx.bridge.send_command(BridgeCommand::Fullscreen);
                        return 1;
                    }
                }
                _ => {}
            }
        }
    }

    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

fn site_allowed(ctx: &HookContext, site: &str) -> bool {
    let cfg = ctx.config.lock().unwrap();
    if !cfg.video.enabled {
        return false;
    }
    match site {
        "bilibili" => cfg.video.bilibili_enabled,
        "youtube" => cfg.video.youtube_enabled,
        _ => false,
    }
}

fn should_intercept_video_side_button(ctx: &HookContext) -> bool {
    if !ctx.bridge.is_connected() {
        return false;
    }
    let snap = ctx.bridge.snapshot();
    snap.state.focused
        && snap.state.video_page
        && !snap.state.typing
        && site_allowed(ctx, &snap.state.site)
}

fn should_intercept_video_middle_click(ctx: &HookContext) -> bool {
    {
        let cfg = ctx.config.lock().unwrap();
        if !cfg.video.middle_click_fullscreen {
            return false;
        }
    }
    if !ctx.bridge.is_connected() {
        return false;
    }
    let snap = ctx.bridge.snapshot();
    snap.state.focused
        && snap.state.video_page
        && snap.state.over_video
        && !snap.state.typing
        && site_allowed(ctx, &snap.state.site)
}
