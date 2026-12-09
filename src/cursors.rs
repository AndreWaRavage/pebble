use crate::config::{CursorPack, CursorRole};

/// Hotspot normalized to the 64x64 SVG viewBox (0.0..1.0)
pub struct CursorSpec {
    pub svg: String,
    pub hotspot: (f32, f32),
    /// Optional separate spinning beachball SVG rendered on top with 120Hz rotation
    pub beachball_svg: Option<String>,
    /// Center & scale of beachball inside the 64x64 viewBox (cx, cy, radius_ratio)
    pub beachball_layout: Option<(f32, f32, f32)>,
}

struct PackPalette {
    fill: &'static str,
    stroke: &'static str,
    stroke_w: f32,
    join: &'static str,
    hand_fill: &'static str,
    hand_stroke: &'static str,
    beachball_colors: [&'static str; 6],
    glossy_beachball: bool,
    beachball_ring: bool,
    shadow_opacity: f32,
}

fn palette(pack: CursorPack) -> PackPalette {
    match pack {
        CursorPack::SnowLeopard => PackPalette {
            fill: "#000000",
            stroke: "#FFFFFF",
            stroke_w: 2.4,
            join: "miter",
            hand_fill: "#FFFFFF",
            hand_stroke: "#000000",
            beachball_colors: [
                "#FF3B30", "#FF9500", "#FFCC00", "#34C759", "#007AFF", "#AF52DE",
            ],
            glossy_beachball: true,
            beachball_ring: false,
            shadow_opacity: 0.28,
        },
        CursorPack::Yosemite => PackPalette {
            fill: "#000000",
            stroke: "#FFFFFF",
            stroke_w: 2.0,
            join: "miter",
            hand_fill: "#FFFFFF",
            hand_stroke: "#000000",
            beachball_colors: [
                "#FF5E57", "#FFA801", "#FFD32A", "#0BE881", "#0FBCF9", "#575FCF",
            ],
            glossy_beachball: false,
            beachball_ring: false,
            shadow_opacity: 0.20,
        },
        CursorPack::BigSur => PackPalette {
            fill: "#0A0A0C",
            stroke: "#FFFFFF",
            stroke_w: 2.7,
            join: "round",
            hand_fill: "#FFFFFF",
            hand_stroke: "#111114",
            beachball_colors: [
                "#FF5F56", "#FFBD2E", "#27C93F", "#2AC3DE", "#007AFF", "#AF52DE",
            ],
            glossy_beachball: false,
            beachball_ring: false,
            shadow_opacity: 0.22,
        },
        CursorPack::Sequoia => PackPalette {
            fill: "#111116",
            stroke: "#FFFFFF",
            stroke_w: 2.3,
            join: "round",
            hand_fill: "#FFFFFF",
            hand_stroke: "#141419",
            beachball_colors: [
                "#FF3B30", "#FF9500", "#34C759", "#32ADE6", "#0A84FF", "#BF5AF2",
            ],
            glossy_beachball: false,
            beachball_ring: true,
            shadow_opacity: 0.24,
        },
        CursorPack::ScreenStudio => PackPalette {
            fill: "#000000",
            stroke: "#FFFFFF",
            stroke_w: 3.8,
            join: "round",
            hand_fill: "#FFFFFF",
            hand_stroke: "#000000",
            beachball_colors: [
                "#FF453A", "#FFD60A", "#30D158", "#64D2FF", "#0A84FF", "#BF5AF2",
            ],
            glossy_beachball: false,
            beachball_ring: true,
            shadow_opacity: 0.26,
        },
    }
}

fn wrap_svg(body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">{}</svg>"#,
        body
    )
}

fn beachball_svg(p: &PackPalette) -> String {
    let gloss = if p.glossy_beachball {
        r#"
        <radialGradient id="aquaGloss" cx="50%" cy="22%" r="60%">
          <stop offset="0%" stop-color="rgba(255,255,255,0.78)"/>
          <stop offset="55%" stop-color="rgba(255,255,255,0.12)"/>
          <stop offset="100%" stop-color="rgba(0,0,0,0.16)"/>
        </radialGradient>
        <ellipse cx="32" cy="21" rx="16" ry="9" fill="rgba(255,255,255,0.45)"/>
        <circle cx="32" cy="32" r="24" fill="url(#aquaGloss)"/>
        "#
    } else {
        ""
    };

    let ring = if p.beachball_ring {
        r#"<circle cx="32" cy="32" r="24" fill="none" stroke="rgba(255,255,255,0.9)" stroke-width="2.2"/>"#
    } else if p.glossy_beachball {
        r#"<circle cx="32" cy="32" r="24" fill="none" stroke="rgba(0,0,0,0.28)" stroke-width="1.5"/>"#
    } else {
        r#"<circle cx="32" cy="32" r="24" fill="none" stroke="rgba(0,0,0,0.14)" stroke-width="1.3"/>"#
    };

    wrap_svg(&format!(
        r#"
        <defs>
          <clipPath id="bb"><circle cx="32" cy="32" r="24"/></clipPath>
        </defs>
        <circle cx="32" cy="33.5" r="24" fill="rgba(0,0,0,{sh})"/>
        <g clip-path="url(#bb)">
          <path d="M32,32 C37,20 45,14 54.5,19 L32,6 Z" fill="{c0}"/>
          <path d="M32,32 L32,6 A26,26 0 0,1 54.5,19 Z" fill="{c0}"/>
          <path d="M32,32 L54.5,19 A26,26 0 0,1 54.5,45 Z" fill="{c1}"/>
          <path d="M32,32 L54.5,45 A26,26 0 0,1 32,58 Z" fill="{c2}"/>
          <path d="M32,32 L32,58 A26,26 0 0,1 9.5,45 Z" fill="{c3}"/>
          <path d="M32,32 L9.5,45 A26,26 0 0,1 9.5,19 Z" fill="{c4}"/>
          <path d="M32,32 L9.5,19 A26,26 0 0,1 32,6 Z" fill="{c5}"/>
        </g>
        {gloss}
        {ring}
        "#,
        sh = p.shadow_opacity,
        c0 = p.beachball_colors[0],
        c1 = p.beachball_colors[1],
        c2 = p.beachball_colors[2],
        c3 = p.beachball_colors[3],
        c4 = p.beachball_colors[4],
        c5 = p.beachball_colors[5],
        gloss = gloss,
        ring = ring,
    ))
}

fn arrow_path(pack: CursorPack) -> &'static str {
    match pack {
        CursorPack::SnowLeopard => {
            "M14,8 L14,49.5 L23.8,40.4 L31.0,55.0 L36.6,52.2 L29.4,37.8 L43.4,37.8 Z"
        }
        CursorPack::Yosemite => {
            "M14,8 L14,50 L24.2,40.6 L31.6,55.6 L37.2,52.9 L29.9,38.0 L44.0,38.0 Z"
        }
        CursorPack::BigSur => {
            "M14,8 L14,50 L24.5,40.2 L32.2,55.2 L38.6,52.0 L31.2,37.2 L45.0,37.2 Z"
        }
        CursorPack::Sequoia => {
            "M14,7.5 L14,49.5 L24.0,40.5 L31.3,55.6 L37.2,52.8 L30.1,37.9 L44.3,37.9 Z"
        }
        CursorPack::ScreenStudio => {
            "M14,8 L14,50.8 L25.2,41.2 L33.0,55.8 L40.0,52.0 L32.4,37.8 L46.8,37.8 Z"
        }
    }
}

fn arrow_body(p: &PackPalette, pack: CursorPack) -> String {
    let path = arrow_path(pack);
    format!(
        r#"
        <path d="{path}" transform="translate(0, 1.8)" fill="rgba(0,0,0,{sh})" stroke="rgba(0,0,0,{sh})" stroke-width="{sw}" stroke-linejoin="{join}" paint-order="stroke"/>
        <path d="{path}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="{join}" paint-order="stroke"/>
        "#,
        path = path,
        sh = p.shadow_opacity,
        fill = p.fill,
        stroke = p.stroke,
        sw = p.stroke_w,
        join = p.join
    )
}

pub fn hand_pressed_spec(pack: CursorPack) -> CursorSpec {
    let p = palette(pack);
    let sw = (p.stroke_w * 0.92).max(2.0);
    let d = "M25,16.5 C25,13 30.8,13 30.8,16.5 L30.8,26 L34,24 C36.5,23 39,24.8 39,27.5 L39,28.5 L42,27 C44.5,26.2 47,28 47,30.5 L47,32 L49.5,31.5 C51.5,31.2 53,33 53,35.5 L52.5,45.5 C52,52.5 46.5,56.5 39,56.5 L31,56.5 C25,56.5 21.5,53 18.5,48 L12.5,38.5 C10.8,35.8 12.2,32.5 15,32 C17.5,31.5 19.5,33 21.5,35.5 L25,39.5 Z";
    let body = format!(
        r#"
        <path d="{d}" transform="translate(0, 1.6)" fill="rgba(0,0,0,{sh})"/>
        <path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round"/>
        <line x1="30.8" y1="26" x2="30.8" y2="35" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
        <line x1="39" y1="28.5" x2="39" y2="36.5" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
        <line x1="47" y1="32" x2="47" y2="38.5" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
        "#,
        d = d,
        sh = p.shadow_opacity,
        fill = p.hand_fill,
        stroke = p.hand_stroke,
        sw = sw
    );
    CursorSpec {
        svg: wrap_svg(&body),
        hotspot: (28.0 / 64.0, 14.5 / 64.0),
        beachball_svg: None,
        beachball_layout: None,
    }
}

pub fn grab_fist_spec(pack: CursorPack) -> CursorSpec {
    let p = palette(pack);
    let sw = (p.stroke_w * 0.92).max(2.0);
    let d = "M18,29 C18,24.5 23.5,24 25,27.5 C25.5,23.5 31.5,23 33,26.5 C34,23.5 40,23.5 41,27.5 C42.5,25 48,26 48,30.5 L48,42 C48,50 42.5,55 34.5,55 L29,55 C22.5,55 18,50.5 16,44.5 L13.5,38 C12.2,34.8 14.5,31.5 18,32 Z";
    let body = format!(
        r#"
        <path d="{d}" transform="translate(0, 1.6)" fill="rgba(0,0,0,{sh})"/>
        <path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round"/>
        <line x1="25" y1="27.5" x2="25" y2="36" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
        <line x1="33" y1="26.5" x2="33" y2="36" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
        <line x1="41" y1="27.5" x2="41" y2="36" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
        "#,
        d = d,
        sh = p.shadow_opacity,
        fill = p.hand_fill,
        stroke = p.hand_stroke,
        sw = sw
    );
    CursorSpec {
        svg: wrap_svg(&body),
        hotspot: (31.0 / 64.0, 34.0 / 64.0),
        beachball_svg: None,
        beachball_layout: None,
    }
}

pub fn cursor_spec(pack: CursorPack, role: CursorRole) -> CursorSpec {
    let p = palette(pack);
    let sw = p.stroke_w;

    match role {
        CursorRole::Normal => CursorSpec {
            svg: wrap_svg(&arrow_body(&p, pack)),
            hotspot: (14.0 / 64.0, 8.0 / 64.0),
            beachball_svg: None,
            beachball_layout: None,
        },
        CursorRole::Hand => {
            let hsw = (sw * 0.90).max(2.0);
            let d = "M25,10 C25,6.8 30.8,6.8 30.8,10 L30.8,25.5 L34,23.5 C36.6,22.5 39,24.5 39,27.2 L39,28 L42,26.8 C44.6,26 47,27.8 47,30.5 L47,32 L49.5,31.2 C51.8,31 53.2,33 53.2,35.5 L52.5,45.5 C52,52.5 46.5,56.5 39,56.5 L31,56.5 C25,56.5 21.5,53 18.5,48 L12.5,37.5 C10.8,34.8 12.2,31.5 15,31 C17.5,30.6 19.5,32.2 21.5,34.8 L25,38.8 Z";
            let body = format!(
                r#"
                <path d="{d}" transform="translate(0, 1.6)" fill="rgba(0,0,0,{sh})"/>
                <path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{hsw}" stroke-linejoin="round"/>
                <line x1="30.8" y1="25.5" x2="30.8" y2="34.5" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
                <line x1="39" y1="28" x2="39" y2="36" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
                <line x1="47" y1="32" x2="47" y2="38" stroke="{stroke}" stroke-width="1.9" stroke-linecap="round"/>
                "#,
                d = d,
                sh = p.shadow_opacity,
                fill = p.hand_fill,
                stroke = p.hand_stroke,
                hsw = hsw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (28.0 / 64.0, 9.0 / 64.0),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::Wait => CursorSpec {
            svg: wrap_svg(""),
            hotspot: (0.5, 0.5),
            beachball_svg: Some(beachball_svg(&p)),
            beachball_layout: Some((0.5, 0.5, 1.0)),
        },
        CursorRole::AppStarting => CursorSpec {
            svg: wrap_svg(&format!(
                r#"<g transform="translate(-3,-2) scale(0.84)">{}</g>"#,
                arrow_body(&p, pack)
            )),
            hotspot: (10.0 / 64.0, 6.0 / 64.0),
            beachball_svg: Some(beachball_svg(&p)),
            beachball_layout: Some((45.0 / 64.0, 45.0 / 64.0, 0.48)),
        },
        CursorRole::IBeam => {
            let body = format!(
                r#"
                <path d="M23,10 C27,10 30,11.5 32,14.5 C34,11.5 37,10 41,10 M23,54 C27,54 30,52.5 32,49.5 C34,52.5 37,54 41,54 M32,14 L32,50"
                      fill="none" stroke="{stroke}" stroke-width="{outer}" stroke-linecap="round" stroke-linejoin="round"/>
                <path d="M23,10 C27,10 30,11.5 32,14.5 C34,11.5 37,10 41,10 M23,54 C27,54 30,52.5 32,49.5 C34,52.5 37,54 41,54 M32,14 L32,50"
                      fill="none" stroke="{fill}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>
                "#,
                stroke = p.stroke,
                outer = sw + 3.2,
                fill = p.fill
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::Cross => {
            let body = format!(
                r#"
                <path d="M32,10 L32,54 M10,32 L54,32" fill="none" stroke="{stroke}" stroke-width="{outer}" stroke-linecap="round"/>
                <path d="M32,10 L32,54 M10,32 L54,32" fill="none" stroke="{fill}" stroke-width="2.8" stroke-linecap="round"/>
                "#,
                stroke = p.stroke,
                outer = sw + 3.4,
                fill = p.fill
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::SizeAll => {
            let body = format!(
                r#"
                <path d="M32,7 L23,17 L28.5,17 L28.5,28.5 L17,28.5 L17,23 L7,32 L17,41 L17,35.5 L28.5,35.5 L28.5,47 L23,47 L32,57 L41,47 L35.5,47 L35.5,35.5 L47,35.5 L47,41 L57,32 L47,23 L47,28.5 L35.5,28.5 L35.5,17 L41,17 Z"
                      fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke"/>
                "#,
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::SizeNs => {
            let body = format!(
                r#"
                <path d="M32,8 L21,21 L28,21 L28,43 L21,43 L32,56 L43,43 L36,43 L36,21 L43,21 Z"
                      fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke"/>
                "#,
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::SizeWe => {
            let body = format!(
                r#"
                <path d="M8,32 L21,21 L21,28 L43,28 L43,21 L56,32 L43,43 L43,36 L21,36 L21,43 Z"
                      fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke"/>
                "#,
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::SizeNwse => {
            let body = format!(
                r#"
                <g transform="rotate(-45 32 32)">
                  <path d="M32,8 L21,21 L28,21 L28,43 L21,43 L32,56 L43,43 L36,43 L36,21 L43,21 Z"
                        fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke"/>
                </g>
                "#,
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::SizeNesw => {
            let body = format!(
                r#"
                <g transform="rotate(45 32 32)">
                  <path d="M32,8 L21,21 L28,21 L28,43 L21,43 L32,56 L43,43 L36,43 L36,21 L43,21 Z"
                        fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke"/>
                </g>
                "#,
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::No => {
            let body = format!(
                r##"
                <circle cx="32" cy="32" r="21" fill="none" stroke="{stroke}" stroke-width="{outer}"/>
                <line x1="17" y1="17" x2="47" y2="47" stroke="{stroke}" stroke-width="{outer}" stroke-linecap="round"/>
                <circle cx="32" cy="32" r="21" fill="none" stroke="#E11D48" stroke-width="5.2"/>
                <line x1="17" y1="17" x2="47" y2="47" stroke="#E11D48" stroke-width="5.2" stroke-linecap="round"/>
                "##,
                stroke = p.stroke,
                outer = 5.2 + sw * 1.3
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 0.5),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::Help => {
            let body = format!(
                r##"
                <g transform="translate(-3,-2) scale(0.84)">{arrow}</g>
                <circle cx="46" cy="46" r="12" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" paint-order="stroke"/>
                <path d="M42.8,42.5 C42.8,40.4 44.3,39.2 46.2,39.2 C48.2,39.2 49.6,40.4 49.6,42.2 C49.6,43.8 48.6,44.6 47.4,45.5 C46.4,46.2 46,46.9 46,48.2"
                      fill="none" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round"/>
                <circle cx="46" cy="52" r="1.5" fill="#FFFFFF"/>
                "##,
                arrow = arrow_body(&p, pack),
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (10.0 / 64.0, 6.0 / 64.0),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::Pen => {
            let body = format!(
                r#"
                <path d="M12,52 L17,36 L44,9 C46.5,6.5 50.5,6.5 53,9 L55,11 C57.5,13.5 57.5,17.5 55,20 L28,47 Z"
                      fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke"/>
                <line x1="39" y1="14" x2="50" y2="25" stroke="{stroke}" stroke-width="2.2"/>
                "#,
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (12.0 / 64.0, 52.0 / 64.0),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
        CursorRole::UpArrow => {
            let body = format!(
                r#"
                <path d="M32,8 L16,28 L26.5,28 L26.5,56 L37.5,56 L37.5,28 L48,28 Z"
                      fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke"/>
                "#,
                fill = p.fill,
                stroke = p.stroke,
                sw = sw
            );
            CursorSpec {
                svg: wrap_svg(&body),
                hotspot: (0.5, 8.0 / 64.0),
                beachball_svg: None,
                beachball_layout: None,
            }
        }
    }
}

/// Returns preview SVG for the Settings UI (for Wait / AppStarting includes the beachball inline).
pub fn preview_svg_for_ui(pack: CursorPack, role: CursorRole) -> String {
    let spec = cursor_spec(pack, role);
    let p = palette(pack);
    match role {
        CursorRole::Wait => beachball_svg(&p),
        CursorRole::AppStarting => {
            let bb = format!(
                r#"
                <g transform="translate(30,30) scale(0.48)">
                  <defs><clipPath id="bb2"><circle cx="32" cy="32" r="24"/></clipPath></defs>
                  <g clip-path="url(#bb2)">
                    <path d="M32,32 L32,6 A26,26 0 0,1 54.5,19 Z" fill="{c0}"/>
                    <path d="M32,32 L54.5,19 A26,26 0 0,1 54.5,45 Z" fill="{c1}"/>
                    <path d="M32,32 L54.5,45 A26,26 0 0,1 32,58 Z" fill="{c2}"/>
                    <path d="M32,32 L32,58 A26,26 0 0,1 9.5,45 Z" fill="{c3}"/>
                    <path d="M32,32 L9.5,45 A26,26 0 0,1 9.5,19 Z" fill="{c4}"/>
                    <path d="M32,32 L9.5,19 A26,26 0 0,1 32,6 Z" fill="{c5}"/>
                  </g>
                  <circle cx="32" cy="32" r="24" fill="none" stroke="rgba(255,255,255,0.85)" stroke-width="2.2"/>
                </g>
                "#,
                c0 = p.beachball_colors[0],
                c1 = p.beachball_colors[1],
                c2 = p.beachball_colors[2],
                c3 = p.beachball_colors[3],
                c4 = p.beachball_colors[4],
                c5 = p.beachball_colors[5],
            );
            wrap_svg(&format!(
                r#"<g transform="translate(-3,-2) scale(0.84)">{}</g>{}"#,
                arrow_body(&p, pack),
                bb
            ))
        }
        _ => spec.svg,
    }
}
