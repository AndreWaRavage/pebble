use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub const MIN_CURSOR_SIZE: u32 = 20;
pub const MAX_CURSOR_SIZE: u32 = 96;
pub const CURSOR_SIZE_STEP: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorPack {
    SnowLeopard,
    Yosemite,
    BigSur,
    Sequoia,
    ScreenStudio,
}

impl CursorPack {
    pub fn all() -> &'static [CursorPack] {
        &[
            CursorPack::SnowLeopard,
            CursorPack::Yosemite,
            CursorPack::BigSur,
            CursorPack::Sequoia,
            CursorPack::ScreenStudio,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorRole {
    Normal,
    Hand,
    Wait,
    AppStarting,
    IBeam,
    Cross,
    SizeAll,
    SizeNs,
    SizeWe,
    SizeNwse,
    SizeNesw,
    No,
    Help,
    Pen,
    UpArrow,
}

impl CursorRole {
    pub const ALL: [CursorRole; 15] = [
        CursorRole::Normal,
        CursorRole::Hand,
        CursorRole::Wait,
        CursorRole::AppStarting,
        CursorRole::IBeam,
        CursorRole::Cross,
        CursorRole::SizeAll,
        CursorRole::SizeNs,
        CursorRole::SizeWe,
        CursorRole::SizeNwse,
        CursorRole::SizeNesw,
        CursorRole::No,
        CursorRole::Help,
        CursorRole::Pen,
        CursorRole::UpArrow,
    ];

    pub fn ocr_id(self) -> u32 {
        match self {
            CursorRole::Normal => 32512,      // OCR_NORMAL / IDC_ARROW
            CursorRole::IBeam => 32513,       // OCR_IBEAM
            CursorRole::Wait => 32514,        // OCR_WAIT
            CursorRole::Cross => 32515,       // OCR_CROSS
            CursorRole::UpArrow => 32516,     // OCR_UP
            CursorRole::Pen => 32631,         // IDC_PEN
            CursorRole::SizeNwse => 32642,    // OCR_SIZENWSE
            CursorRole::SizeNesw => 32643,    // OCR_SIZENESW
            CursorRole::SizeWe => 32644,      // OCR_SIZEWE
            CursorRole::SizeNs => 32645,      // OCR_SIZENS
            CursorRole::SizeAll => 32646,     // OCR_SIZEALL
            CursorRole::No => 32648,          // OCR_NO
            CursorRole::Hand => 32649,        // OCR_HAND
            CursorRole::AppStarting => 32650, // OCR_APPSTARTING
            CursorRole::Help => 32651,        // OCR_HELP
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotionConfig {
    pub enabled: bool,
    pub click_bounce_enabled: bool,
    /// Press scale floor (0.72..0.95). Screen Studio default: 0.86
    pub click_scale_min: f32,
    /// Spring stiffness (180..700). Screen Studio default: 420.0
    pub spring_stiffness: f32,
    /// Spring damping (12..40). Screen Studio default: 24.0
    pub spring_damping: f32,
    pub hand_press_enabled: bool,
    pub drag_grab_enabled: bool,
    pub velocity_tilt_enabled: bool,
    /// Max tilt angle in degrees (3..22). Screen Studio default: 10.0
    pub velocity_tilt_max_deg: f32,
    pub click_ripple_enabled: bool,
    /// Ripple max radius in px (16..56). Default: 30.0
    pub ripple_radius: f32,
    /// Ripple opacity (0.15..0.8). Default: 0.35
    pub ripple_opacity: f32,
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            click_bounce_enabled: true,
            click_scale_min: 0.86,
            spring_stiffness: 420.0,
            spring_damping: 24.0,
            hand_press_enabled: true,
            drag_grab_enabled: true,
            velocity_tilt_enabled: true,
            velocity_tilt_max_deg: 10.0,
            click_ripple_enabled: false,
            ripple_radius: 30.0,
            ripple_opacity: 0.35,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoConfig {
    pub enabled: bool,
    pub bilibili_enabled: bool,
    pub youtube_enabled: bool,
    /// If false, triggers native ArrowLeft/ArrowRight (5s + site HUD).
    /// If true, seeks by `custom_step_seconds`.
    pub use_custom_step: bool,
    pub custom_step_seconds: f32,
    pub middle_click_fullscreen: bool,
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bilibili_enabled: true,
            youtube_enabled: true,
            use_custom_step: false,
            custom_step_seconds: 10.0,
            middle_click_fullscreen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub master_enabled: bool,
    pub cursor_size: u32,
    pub role_packs: HashMap<CursorRole, CursorPack>,
    pub motion: MotionConfig,
    pub video: VideoConfig,
    pub launch_at_startup: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut role_packs = HashMap::new();
        for role in CursorRole::ALL {
            role_packs.insert(role, CursorPack::Sequoia);
        }
        Self {
            master_enabled: true,
            cursor_size: 36,
            role_packs,
            motion: MotionConfig::default(),
            video: VideoConfig::default(),
            launch_at_startup: false,
        }
    }
}

impl AppConfig {
    pub fn pack_for(&self, role: CursorRole) -> CursorPack {
        self.role_packs
            .get(&role)
            .copied()
            .unwrap_or(CursorPack::Sequoia)
    }

    pub fn apply_pack_to_all(&mut self, pack: CursorPack) {
        for role in CursorRole::ALL {
            self.role_packs.insert(role, pack);
        }
    }

    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("Pebble").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
                cfg.cursor_size = cfg.cursor_size.clamp(MIN_CURSOR_SIZE, MAX_CURSOR_SIZE);
                for role in CursorRole::ALL {
                    cfg.role_packs.entry(role).or_insert(CursorPack::Sequoia);
                }
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn sync_startup_registry(&self) {
        use winreg::enums::*;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((run_key, _)) =
            hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        {
            if self.launch_at_startup {
                if let Ok(exe) = std::env::current_exe() {
                    let quoted = format!("\"{}\"", exe.display());
                    let _ = run_key.set_value("Pebble", &quoted);
                }
            } else {
                let _ = run_key.delete_value("Pebble");
            }
        }
    }
}
