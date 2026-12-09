#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod config;
mod cursors;
mod hooks;
mod overlay;
mod physics;

use bridge::VideoBridge;
use config::{AppConfig, CursorPack, CursorRole};
use hooks::{start_mouse_hook, stop_mouse_hook, TrayRect};
use overlay::{restore_system_cursors, start_overlay_thread};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::{WebView, WebViewBuilder};

const SETTINGS_HTML: &str = include_str!("../ui/settings.html");
const TRAY_ICON_SVG: &str = include_str!("../extension/icon.svg");

enum UserEvent {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    Ipc(String),
    CursorSizeChanged(u32),
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum IpcCommand {
    Init,
    UpdateConfig { config: AppConfig },
    ApplyPackAll { pack: CursorPack },
    ResetMotionDefaults,
    ExportExtension,
}

#[derive(Serialize)]
struct UiBootstrap {
    config: AppConfig,
    bridge_connected: bool,
    previews: HashMap<String, HashMap<String, String>>,
    version: &'static str,
}

fn build_tray_icon() -> Icon {
    let opt = resvg::usvg::Options::default();
    if let Ok(tree) = resvg::usvg::Tree::from_str(TRAY_ICON_SVG, &opt) {
        if let Some(mut pm) = resvg::tiny_skia::Pixmap::new(32, 32) {
            let sx = 32.0 / tree.size().width().max(1.0);
            let sy = 32.0 / tree.size().height().max(1.0);
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::from_scale(sx, sy),
                &mut pm.as_mut(),
            );
            // Un-premultiply RGBA for tray-icon
            let mut rgba = pm.data().to_vec();
            for px in rgba.chunks_exact_mut(4) {
                let a = px[3] as u32;
                if a > 0 && a < 255 {
                    px[0] = ((px[0] as u32 * 255) / a).min(255) as u8;
                    px[1] = ((px[1] as u32 * 255) / a).min(255) as u8;
                    px[2] = ((px[2] as u32 * 255) / a).min(255) as u8;
                }
            }
            if let Ok(icon) = Icon::from_rgba(rgba, 32, 32) {
                return icon;
            }
        }
    }
    Icon::from_rgba(vec![24, 24, 27, 255].repeat(16 * 16), 16, 16).expect("fallback tray icon")
}

fn build_preview_map() -> HashMap<String, HashMap<String, String>> {
    let mut map = HashMap::new();
    for pack in CursorPack::all() {
        let pack_key = serde_json::to_value(pack)
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        let mut role_map = HashMap::new();
        for role in CursorRole::ALL {
            let role_key = serde_json::to_value(role)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string();
            role_map.insert(role_key, cursors::preview_svg_for_ui(*pack, role));
        }
        map.insert(pack_key, role_map);
    }
    map
}

fn push_state_to_webview(
    webview: &WebView,
    config: &Arc<Mutex<AppConfig>>,
    bridge: &Arc<VideoBridge>,
    previews: &HashMap<String, HashMap<String, String>>,
) {
    let payload = UiBootstrap {
        config: config.lock().unwrap().clone(),
        bridge_connected: bridge.is_connected(),
        previews: previews.clone(),
        version: env!("CARGO_PKG_VERSION"),
    };
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.__PEBBLE_SYNC__ && window.__PEBBLE_SYNC__({});", json);
        let _ = webview.evaluate_script(&script);
    }
}

fn main() {
    // Enable Per-Monitor V2 DPI awareness for crisp 120Hz vector cursors
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }

    // Guarantee Windows cursors are restored even on unexpected panic
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_system_cursors();
        prev_hook(info);
    }));

    let config = Arc::new(Mutex::new(AppConfig::load()));
    let bridge = VideoBridge::start();
    let running = Arc::new(AtomicBool::new(true));
    let tray_rect = Arc::new(Mutex::new(TrayRect::default()));
    let tray_hovered = Arc::new(AtomicBool::new(false));
    let previews = Arc::new(build_preview_map());

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Forward tray & menu events into the tao event loop
    {
        let p = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |ev| {
            let _ = p.send_event(UserEvent::Tray(ev));
        }));
    }
    {
        let p = proxy.clone();
        MenuEvent::set_event_handler(Some(move |ev| {
            let _ = p.send_event(UserEvent::Menu(ev));
        }));
    }

    // Build minimal right-click tray menu
    let cfg_snap = config.lock().unwrap().clone();
    let item_open = MenuItem::with_id("open", "打开 Pebble 设置", true, None);
    let item_master = CheckMenuItem::with_id("master", "启用光标接管", true, cfg_snap.master_enabled, None);
    let item_motion = CheckMenuItem::with_id("motion", "启用指针动效", true, cfg_snap.motion.enabled, None);
    let item_video = CheckMenuItem::with_id("video", "启用视频网站快捷键", true, cfg_snap.video.enabled, None);
    let item_startup = CheckMenuItem::with_id("startup", "开机自启", true, cfg_snap.launch_at_startup, None);
    let item_quit = MenuItem::with_id("quit", "退出 Pebble", true, None);

    let tray_menu = Menu::new();
    let _ = tray_menu.append_items(&[
        &item_open,
        &PredefinedMenuItem::separator(),
        &item_master,
        &item_motion,
        &item_video,
        &PredefinedMenuItem::separator(),
        &item_startup,
        &item_quit,
    ]);

    let tray_icon = TrayIconBuilder::new()
        .with_tooltip("Pebble — 滚轮调光标大小 / 左键打开设置")
        .with_icon(build_tray_icon())
        .with_menu(Box::new(tray_menu))
        .with_menu_on_left_click(false)
        .build()
        .expect("failed to build tray icon");

    if let Some(r) = tray_icon.rect() {
        *tray_rect.lock().unwrap() = TrayRect {
            x: r.position.x as i32,
            y: r.position.y as i32,
            w: r.size.width as i32,
            h: r.size.height as i32,
        };
    }

    // Start 120Hz overlay engine + global low-level mouse hook
    let (mouse_tx, mouse_rx) = mpsc::channel();
    let _overlay_handle = start_overlay_thread(Arc::clone(&config), mouse_rx, Arc::clone(&running));

    {
        let p = proxy.clone();
        start_mouse_hook(
            Arc::clone(&config),
            Arc::clone(&bridge),
            Arc::clone(&tray_rect),
            Arc::clone(&tray_hovered),
            mouse_tx,
            move |new_size| {
                let _ = p.send_event(UserEvent::CursorSizeChanged(new_size));
            },
        );
    }

    // On-demand WebView2 settings window (None when closed -> ~10MB idle RAM)
    let mut settings_window: Option<(Window, WebView)> = None;

    event_loop.run(move |event, event_loop_window_target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(UserEvent::Tray(tray_ev)) => {
                match tray_ev {
                    TrayIconEvent::Enter { rect, .. } | TrayIconEvent::Move { rect, .. } => {
                        tray_hovered.store(true, Ordering::Relaxed);
                        *tray_rect.lock().unwrap() = TrayRect {
                            x: rect.position.x as i32,
                            y: rect.position.y as i32,
                            w: rect.size.width as i32,
                            h: rect.size.height as i32,
                        };
                    }
                    TrayIconEvent::Leave { .. } => {
                        tray_hovered.store(false, Ordering::Relaxed);
                    }
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => {
                        if let Some((ref win, _)) = settings_window {
                            win.set_focus();
                        } else {
                            let win = WindowBuilder::new()
                                .with_title("Pebble")
                                .with_inner_size(LogicalSize::new(860.0, 620.0))
                                .with_min_inner_size(LogicalSize::new(760.0, 540.0))
                                .build(event_loop_window_target);
                            if let Ok(win) = win {
                                let p = proxy.clone();
                                let wv = WebViewBuilder::new()
                                    .with_html(SETTINGS_HTML)
                                    .with_ipc_handler(move |req| {
                                        let _ = p.send_event(UserEvent::Ipc(req.body().clone()));
                                    })
                                    .build(&win);
                                if let Ok(wv) = wv {
                                    settings_window = Some((win, wv));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }

            Event::UserEvent(UserEvent::Menu(menu_ev)) => match menu_ev.id.0.as_str() {
                "open" => {
                    if let Some((ref win, _)) = settings_window {
                        win.set_focus();
                    } else {
                        let win = WindowBuilder::new()
                            .with_title("Pebble")
                            .with_inner_size(LogicalSize::new(860.0, 620.0))
                            .with_min_inner_size(LogicalSize::new(760.0, 540.0))
                            .build(event_loop_window_target);
                        if let Ok(win) = win {
                            let p = proxy.clone();
                            let wv = WebViewBuilder::new()
                                .with_html(SETTINGS_HTML)
                                .with_ipc_handler(move |req| {
                                    let _ = p.send_event(UserEvent::Ipc(req.body().clone()));
                                })
                                .build(&win);
                            if let Ok(wv) = wv {
                                settings_window = Some((win, wv));
                            }
                        }
                    }
                }
                "master" => {
                    let mut cfg = config.lock().unwrap();
                    cfg.master_enabled = !cfg.master_enabled;
                    item_master.set_checked(cfg.master_enabled);
                    cfg.save();
                    drop(cfg);
                    if let Some((_, ref wv)) = settings_window {
                        push_state_to_webview(wv, &config, &bridge, &previews);
                    }
                }
                "motion" => {
                    let mut cfg = config.lock().unwrap();
                    cfg.motion.enabled = !cfg.motion.enabled;
                    item_motion.set_checked(cfg.motion.enabled);
                    cfg.save();
                    drop(cfg);
                    if let Some((_, ref wv)) = settings_window {
                        push_state_to_webview(wv, &config, &bridge, &previews);
                    }
                }
                "video" => {
                    let mut cfg = config.lock().unwrap();
                    cfg.video.enabled = !cfg.video.enabled;
                    item_video.set_checked(cfg.video.enabled);
                    cfg.save();
                    drop(cfg);
                    if let Some((_, ref wv)) = settings_window {
                        push_state_to_webview(wv, &config, &bridge, &previews);
                    }
                }
                "startup" => {
                    let mut cfg = config.lock().unwrap();
                    cfg.launch_at_startup = !cfg.launch_at_startup;
                    item_startup.set_checked(cfg.launch_at_startup);
                    cfg.sync_startup_registry();
                    cfg.save();
                    drop(cfg);
                    if let Some((_, ref wv)) = settings_window {
                        push_state_to_webview(wv, &config, &bridge, &previews);
                    }
                }
                "quit" => {
                    running.store(false, Ordering::SeqCst);
                    stop_mouse_hook();
                    restore_system_cursors();
                    settings_window = None;
                    *control_flow = ControlFlow::Exit;
                }
                _ => {}
            },

            Event::UserEvent(UserEvent::CursorSizeChanged(_)) => {
                if let Some((_, ref wv)) = settings_window {
                    push_state_to_webview(wv, &config, &bridge, &previews);
                }
            }

            Event::UserEvent(UserEvent::Ipc(raw)) => {
                if let Ok(cmd) = serde_json::from_str::<IpcCommand>(&raw) {
                    match cmd {
                        IpcCommand::Init => {
                            if let Some((_, ref wv)) = settings_window {
                                push_state_to_webview(wv, &config, &bridge, &previews);
                            }
                        }
                        IpcCommand::UpdateConfig { config: next } => {
                            let startup_changed = {
                                let prev = config.lock().unwrap();
                                prev.launch_at_startup != next.launch_at_startup
                            };
                            item_master.set_checked(next.master_enabled);
                            item_motion.set_checked(next.motion.enabled);
                            item_video.set_checked(next.video.enabled);
                            item_startup.set_checked(next.launch_at_startup);
                            if startup_changed {
                                next.sync_startup_registry();
                            }
                            next.save();
                            *config.lock().unwrap() = next;
                        }
                        IpcCommand::ApplyPackAll { pack } => {
                            {
                                let mut cfg = config.lock().unwrap();
                                cfg.apply_pack_to_all(pack);
                                cfg.save();
                            }
                            if let Some((_, ref wv)) = settings_window {
                                push_state_to_webview(wv, &config, &bridge, &previews);
                            }
                        }
                        IpcCommand::ResetMotionDefaults => {
                            {
                                let mut cfg = config.lock().unwrap();
                                cfg.motion = config::MotionConfig::default();
                                item_motion.set_checked(cfg.motion.enabled);
                                cfg.save();
                            }
                            if let Some((_, ref wv)) = settings_window {
                                push_state_to_webview(wv, &config, &bridge, &previews);
                            }
                        }
                        IpcCommand::ExportExtension => {
                            let res = VideoBridge::export_extension_folder();
                            if let Some((_, ref wv)) = settings_window {
                                let msg = match res {
                                    Ok(p) => format!(
                                        "window.__PEBBLE_TOAST__ && window.__PEBBLE_TOAST__({});",
                                        serde_json::to_string(&format!(
                                            "已导出到：{}",
                                            p.display()
                                        ))
                                        .unwrap_or_default()
                                    ),
                                    Err(e) => format!(
                                        "window.__PEBBLE_TOAST__ && window.__PEBBLE_TOAST__({});",
                                        serde_json::to_string(&format!("导出失败：{}", e))
                                            .unwrap_or_default()
                                    ),
                                };
                                let _ = wv.evaluate_script(&msg);
                            }
                        }
                    }
                }
            }

            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Destroy WebView2 immediately on close to keep background memory minimal
                settings_window = None;
            }

            _ => {}
        }
    });
}
