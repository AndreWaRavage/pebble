use crate::config::{AppConfig, CursorPack, CursorRole};
use crate::cursors::{cursor_spec, grab_fist_spec, hand_pressed_spec, CursorSpec};
use crate::hooks::MouseHookEvent;
use crate::physics::MotionEngine;
use resvg::tiny_skia::{
    Color, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateCursor, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorInfo,
    GetCursorPos, LoadCursorW, PeekMessageW, RegisterClassW, SetSystemCursor, ShowWindow,
    SystemParametersInfoW, TranslateMessage, UpdateLayeredWindow, CURSORINFO, CURSOR_SHOWING,
    HCURSOR, MSG, PM_REMOVE, SPI_SETCURSORS, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const CANVAS_SIZE: u32 = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum CacheKey {
    Role(CursorPack, CursorRole, u32),
    HandPressed(CursorPack, u32),
    GrabFist(CursorPack, u32),
    Beachball(CursorPack, u32),
}

struct CachedSprite {
    pixmap: Pixmap,
    hotspot: (f32, f32),
    beachball_layout: Option<(f32, f32, f32)>,
}

/// Manages replacing Windows' 15 standard system cursors with transparent cursors
/// so we can identify the exact active role via `GetCursorInfo` and auto-passthrough
/// any third-party custom cursor (Photoshop, Figma, Jianying) or UAC/admin cursor.
pub struct SystemCursorGuard {
    active: bool,
    slot_handles: Vec<(CursorRole, isize)>,
}

impl SystemCursorGuard {
    pub fn new() -> Self {
        Self {
            active: false,
            slot_handles: Vec::with_capacity(15),
        }
    }

    pub fn activate(&mut self) {
        if self.active {
            return;
        }
        self.slot_handles.clear();
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let and_plane: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
            let xor_plane: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

            for role in CursorRole::ALL {
                let id = role.ocr_id();
                // Create a fresh 1x1 transparent cursor (SetSystemCursor takes ownership)
                let blank = CreateCursor(
                    hinst,
                    0,
                    0,
                    1,
                    1,
                    and_plane.as_ptr() as *const c_void,
                    xor_plane.as_ptr() as *const c_void,
                );
                if !blank.is_null() {
                    let ok = SetSystemCursor(blank, id);
                    if ok != 0 {
                        let live_handle = LoadCursorW(std::ptr::null_mut(), id as *const u16);
                        if !live_handle.is_null() {
                            self.slot_handles.push((role, live_handle as isize));
                        }
                    }
                }
            }
        }
        self.active = true;
    }

    pub fn restore(&mut self) {
        if !self.active {
            return;
        }
        restore_system_cursors();
        self.slot_handles.clear();
        self.active = false;
    }

    /// Returns `Some(role)` if the OS is currently displaying one of the 15 standard cursors,
    /// or `None` if a third-party app set a custom cursor (or cursor is hidden).
    pub fn detect_active_role(&self) -> Option<CursorRole> {
        unsafe {
            let mut ci: CURSORINFO = std::mem::zeroed();
            ci.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
            if GetCursorInfo(&mut ci) == 0 {
                return None;
            }
            if (ci.flags & CURSOR_SHOWING) == 0 || ci.hCursor.is_null() {
                return None;
            }
            let current = ci.hCursor as isize;
            for (role, handle) in &self.slot_handles {
                if *handle == current {
                    return Some(*role);
                }
            }
            None
        }
    }
}

impl Drop for SystemCursorGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

pub fn restore_system_cursors() {
    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
}

pub fn start_overlay_thread(
    config: Arc<Mutex<AppConfig>>,
    mouse_rx: Receiver<MouseHookEvent>,
    running: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        run_overlay_loop(config, mouse_rx, running);
    })
}

fn run_overlay_loop(
    config: Arc<Mutex<AppConfig>>,
    mouse_rx: Receiver<MouseHookEvent>,
    running: Arc<AtomicBool>,
) {
    let mut cursor_guard = SystemCursorGuard::new();
    let hwnd = unsafe { create_overlay_window() };
    if hwnd.is_null() {
        return;
    }

    let (mem_dc, dib_bmp, dib_bits) = unsafe { create_dib_surface() };
    if mem_dc.is_null() || dib_bmp.is_null() || dib_bits.is_null() {
        unsafe {
            DestroyWindow(hwnd);
        }
        return;
    }

    let mut pos = get_cursor_pos();
    let mut physics = MotionEngine::new(pos);
    let mut cache: HashMap<CacheKey, CachedSprite> = HashMap::new();
    let mut canvas = Pixmap::new(CANVAS_SIZE, CANVAS_SIZE).expect("canvas pixmap");
    let mut overlay_visible = false;
    let mut last_role = CursorRole::Normal;
    let mut last_size = 0u32;
    let mut last_pack_hash = 0u64;

    let frame_interval = Duration::from_micros(8_333); // 120Hz cadence

    while running.load(Ordering::Relaxed) {
        let frame_start = Instant::now();

        // Pump overlay window messages
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Snapshot config
        let cfg = config.lock().unwrap().clone();

        // Drain mouse hook events
        let mut force_redraw = false;
        while let Ok(ev) = mouse_rx.try_recv() {
            match ev {
                MouseHookEvent::Move(x, y) => {
                    pos = (x, y);
                    physics.on_move(pos);
                    force_redraw = true;
                }
                MouseHookEvent::ButtonDown { is_left, x, y } => {
                    pos = (x, y);
                    physics.on_button_down(is_left, pos, &cfg.motion);
                    force_redraw = true;
                }
                MouseHookEvent::ButtonUp { is_left } => {
                    physics.on_button_up(is_left, &cfg.motion);
                    force_redraw = true;
                }
                MouseHookEvent::CursorSizeChanged(_) => {
                    force_redraw = true;
                }
            }
        }

        if !cfg.master_enabled {
            if cursor_guard.active {
                cursor_guard.restore();
            }
            if overlay_visible {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                overlay_visible = false;
            }
            thread::sleep(Duration::from_millis(30));
            continue;
        }

        if !cursor_guard.active {
            cursor_guard.activate();
            force_redraw = true;
        }

        // Refresh cursor position from Win32 in case a message was coalesced
        let live_pos = get_cursor_pos();
        if live_pos != pos {
            pos = live_pos;
            physics.on_move(pos);
            force_redraw = true;
        }

        // Detect active OS cursor role; None = 3rd-party custom cursor or hidden -> passthrough
        let Some(role) = cursor_guard.detect_active_role() else {
            if overlay_visible {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                overlay_visible = false;
            }
            thread::sleep(Duration::from_millis(8));
            continue;
        };

        let pack = cfg.pack_for(role);
        let pack_hash = (pack as u64) * 31 + (role as u64);
        if role != last_role || cfg.cursor_size != last_size || pack_hash != last_pack_hash {
            last_role = role;
            last_size = cfg.cursor_size;
            last_pack_hash = pack_hash;
            force_redraw = true;
            if cache.len() > 96 {
                cache.clear();
            }
        }

        let needs_frame = physics.step(pos, role, &cfg.motion) || force_redraw || !overlay_visible;

        if needs_frame {
            render_frame(
                &mut canvas,
                &mut cache,
                pack,
                role,
                cfg.cursor_size,
                &physics,
                &cfg.motion,
            );

            unsafe {
                // Convert tiny-skia premultiplied RGBA -> Win32 premultiplied BGRA
                let src = canvas.data();
                let dst = std::slice::from_raw_parts_mut(
                    dib_bits as *mut u8,
                    (CANVAS_SIZE * CANVAS_SIZE * 4) as usize,
                );
                for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                    d[0] = s[2]; // B
                    d[1] = s[1]; // G
                    d[2] = s[0]; // R
                    d[3] = s[3]; // A
                }

                let half = (CANVAS_SIZE / 2) as i32;
                let dst_pt = POINT {
                    x: pos.0 - half,
                    y: pos.1 - half,
                };
                let src_pt = POINT { x: 0, y: 0 };
                let size = SIZE {
                    cx: CANVAS_SIZE as i32,
                    cy: CANVAS_SIZE as i32,
                };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };

                let screen_dc = GetDC(std::ptr::null_mut());
                UpdateLayeredWindow(
                    hwnd,
                    screen_dc,
                    &dst_pt,
                    &size,
                    mem_dc,
                    &src_pt,
                    0,
                    &blend,
                    ULW_ALPHA,
                );
                ReleaseDC(std::ptr::null_mut(), screen_dc);

                if !overlay_visible {
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    overlay_visible = true;
                }
            }
        }

        let elapsed = frame_start.elapsed();
        if elapsed < frame_interval {
            thread::sleep(frame_interval - elapsed);
        }
    }

    cursor_guard.restore();
    unsafe {
        DeleteObject(dib_bmp as _);
        DeleteDC(mem_dc);
        DestroyWindow(hwnd);
    }
}

fn render_frame(
    canvas: &mut Pixmap,
    cache: &mut HashMap<CacheKey, CachedSprite>,
    pack: CursorPack,
    role: CursorRole,
    cursor_size: u32,
    physics: &MotionEngine,
    motion_cfg: &crate::config::MotionConfig,
) {
    canvas.fill(Color::TRANSPARENT);
    let center = (CANVAS_SIZE as f32) * 0.5;

    // 1. Optional click ripple centered at exact cursor hotspot (canvas center)
    if physics.ripple.active && motion_cfg.click_ripple_enabled {
        let p = physics.ripple.progress;
        let eased = 1.0 - (1.0 - p).powi(3);
        let radius = 4.0 + eased * motion_cfg.ripple_radius;
        let alpha = ((1.0 - p) * motion_cfg.ripple_opacity).clamp(0.0, 1.0);
        if alpha > 0.01 {
            if let Some(path) = PathBuilder::from_circle(center, center, radius) {
                let mut paint = Paint::default();
                paint.set_color_rgba8(24, 24, 27, (alpha * 255.0) as u8);
                paint.anti_alias = true;
                let mut stroke = Stroke::default();
                stroke.width = 1.8;
                canvas.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        }
    }

    // 2. Pick main sprite (hand-pressed / drag-fist / normal role)
    let is_hand_pressed = physics.active_hand_press(role, motion_cfg);
    let is_drag_fist = !is_hand_pressed && physics.active_drag_fist(role, motion_cfg);

    let key = if is_hand_pressed {
        CacheKey::HandPressed(pack, cursor_size)
    } else if is_drag_fist {
        CacheKey::GrabFist(pack, cursor_size)
    } else {
        CacheKey::Role(pack, role, cursor_size)
    };

    if !cache.contains_key(&key) {
        let spec = match key {
            CacheKey::HandPressed(p, _) => hand_pressed_spec(p),
            CacheKey::GrabFist(p, _) => grab_fist_spec(p),
            CacheKey::Role(p, r, _) => cursor_spec(p, r),
            CacheKey::Beachball(_, _) => unreachable!(),
        };
        if let Some(sprite) = rasterize_spec(&spec, cursor_size) {
            cache.insert(key, sprite);
        }
    }

    let Some(sprite) = cache.get(&key) else {
        return;
    };

    let size_f = cursor_size as f32;
    let hx = sprite.hotspot.0 * size_f;
    let hy = sprite.hotspot.1 * size_f;
    let press_y_offset = if is_hand_pressed { 1.5 } else { 0.0 };

    // Transform around hotspot so scaling & tilting pivot naturally at the pointer tip
    let base_transform = Transform::from_translate(-hx, -hy)
        .post_scale(physics.scale, physics.scale)
        .post_rotate(physics.tilt_deg)
        .post_translate(center, center + press_y_offset);

    if role != CursorRole::Wait {
        canvas.draw_pixmap(
            0,
            0,
            sprite.pixmap.as_ref(),
            &PixmapPaint::default(),
            base_transform,
            None,
        );
    }

    // 3. Render 120fps spinning beachball for Wait & AppStarting
    if let Some((bx_norm, by_norm, b_ratio)) = sprite.beachball_layout {
        let bb_px = ((size_f * b_ratio).round() as u32).clamp(12, CANVAS_SIZE);
        let bb_key = CacheKey::Beachball(pack, bb_px);
        if !cache.contains_key(&bb_key) {
            let role_spec = cursor_spec(pack, CursorRole::Wait);
            if let Some(bb_svg) = role_spec.beachball_svg {
                if let Some(pm) = rasterize_svg(&bb_svg, bb_px) {
                    cache.insert(
                        bb_key,
                        CachedSprite {
                            pixmap: pm,
                            hotspot: (0.5, 0.5),
                            beachball_layout: None,
                        },
                    );
                }
            }
        }
        if let Some(bb_sprite) = cache.get(&bb_key) {
            let half_bb = (bb_px as f32) * 0.5;
            let local_cx = bx_norm * size_f - hx;
            let local_cy = by_norm * size_f - hy;
            let bb_transform = Transform::from_translate(-half_bb, -half_bb)
                .post_rotate(physics.beachball_deg)
                .post_translate(local_cx, local_cy)
                .post_scale(physics.scale, physics.scale)
                .post_rotate(physics.tilt_deg)
                .post_translate(center, center);

            canvas.draw_pixmap(
                0,
                0,
                bb_sprite.pixmap.as_ref(),
                &PixmapPaint::default(),
                bb_transform,
                None,
            );
        }
    }
}

fn rasterize_spec(spec: &CursorSpec, size: u32) -> Option<CachedSprite> {
    let pixmap = rasterize_svg(&spec.svg, size)?;
    Some(CachedSprite {
        pixmap,
        hotspot: spec.hotspot,
        beachball_layout: spec.beachball_layout,
    })
}

fn rasterize_svg(svg: &str, target_px: u32) -> Option<Pixmap> {
    let px = target_px.clamp(8, CANVAS_SIZE);
    let mut pixmap = Pixmap::new(px, px)?;
    if svg.trim().is_empty() {
        return Some(pixmap);
    }
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &opt).ok()?;
    let sx = (px as f32) / tree.size().width().max(1.0);
    let sy = (px as f32) / tree.size().height().max(1.0);
    resvg::render(&tree, Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    Some(pixmap)
}

fn get_cursor_pos() -> (i32, i32) {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        (pt.x, pt.y)
    }
}

unsafe fn create_overlay_window() -> HWND {
    let hinst = GetModuleHandleW(std::ptr::null());
    let class_name: Vec<u16> = "PebbleCursorOverlayClass\0".encode_utf16().collect();

    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(overlay_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&wc);

    CreateWindowExW(
        WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE,
        class_name.as_ptr(),
        class_name.as_ptr(),
        WS_POPUP,
        0,
        0,
        CANVAS_SIZE as i32,
        CANVAS_SIZE as i32,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        hinst,
        std::ptr::null(),
    )
}

unsafe fn create_dib_surface() -> (HDC, HBITMAP, *mut c_void) {
    let screen_dc = GetDC(std::ptr::null_mut());
    let mem_dc = CreateCompatibleDC(screen_dc);
    ReleaseDC(std::ptr::null_mut(), screen_dc);

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: CANVAS_SIZE as i32,
            biHeight: -(CANVAS_SIZE as i32), // Top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed(); 1],
    };

    let mut bits: *mut c_void = std::ptr::null_mut();
    let bmp = CreateDIBSection(
        mem_dc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits,
        std::ptr::null_mut(),
        0,
    );
    if !bmp.is_null() {
        SelectObject(mem_dc, bmp as _);
    }
    (mem_dc, bmp, bits)
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
