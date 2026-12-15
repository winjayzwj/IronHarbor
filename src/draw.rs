//! Small immediate-mode painter. All coordinates use logical game units. GPUI
//! supplies the Retina scale, glyph rasterization, compositing and Metal atlas.
use crate::ui::Action;
use gpui::{
    App, BorderStyle, Bounds, ContentMask, FontWeight, Pixels, RenderImage, SharedString, TextRun,
    Window, fill, font, point, px, quad, rgb, rgba, size,
};
use image::{Frame, RgbaImage};
use iron_harbor::{game::*, world::*};
use std::sync::Arc;

pub const INK: u32 = 0x0a1720;
pub const DARK: u32 = 0x11212c;
pub const PANEL: u32 = 0x1b313e;
pub const LITE: u32 = 0x294555;
pub const LINE: u32 = 0x3b5765;
pub const TEXT: u32 = 0xf6f1dc;
pub const SOFT: u32 = 0xaac2c9;
pub const MUTED: u32 = 0x829fa9;
pub const GOLD: u32 = 0xffce70;
pub const MINT: u32 = 0x80deb6;
pub const RED: u32 = 0xff8b72;
pub const SKY: u32 = 0x74ceef;
pub const ACCENT: u32 = 0xf2af4a;
pub const SHADOW: u32 = 0x071017;
pub const ICONS: [usize; 6] = [8, 9, 10, 11, 12, 13];
pub fn side_color(side: Side) -> u32 {
    match side {
        Side::Red => RED,
        Side::Blue => SKY,
        Side::Free => TEXT,
    }
}
pub fn report_color(c: Channel) -> u32 {
    match c {
        Channel::Warning => RED,
        Channel::Dispatch => SKY,
        Channel::Battle => GOLD,
        Channel::Port => SOFT,
        Channel::Success => MINT,
    }
}
pub fn report_tag(c: Channel) -> &'static str {
    match c {
        Channel::Warning => "警报",
        Channel::Dispatch => "行军",
        Channel::Battle => "交锋",
        Channel::Port => "港务",
        Channel::Success => "捷报",
    }
}
pub type Texture = Arc<RenderImage>;
pub struct Scene {
    pub buildings: Vec<Texture>,
    pub cards: Vec<Texture>,
}
pub struct Charts {
    pub chart: Texture,
    pub views: Vec<Texture>,
    pub ships: Vec<Texture>,
    pub west: Texture,
}
pub struct Art {
    pub gestures: Vec<Texture>,
    pub frontline: Texture,
    pub feet: [Texture; 4],
    pub troops: Vec<Texture>,
    pub field_fx: Vec<Texture>,
    pub compass: Texture,
    pub stages: Vec<Texture>,
    pub swish: Texture,
    charts: Charts,
    pub rivals: Vec<Texture>,
    pub units: Vec<Texture>,
    scenes: [std::cell::OnceCell<Scene>; 2],
    pub scenery: Vec<Texture>,
    pub icons: Vec<Texture>,
    pub crew: Vec<Texture>,
    pub truck: Texture,
    pub truck_left: Texture,
    pub lighthouse: Texture,
}
pub fn load_png(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .expect("embedded PNG")
        .into_rgba8()
}
pub fn texture(mut image: RgbaImage) -> Texture {
    for pixel in image.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(image)]))
}
fn tiles(bytes: &[u8], cols: u32, rows: u32, scale: u32) -> Vec<Texture> {
    split_tiles(&load_png(bytes), cols, rows, scale)
}
fn split_tiles(image: &RgbaImage, cols: u32, rows: u32, scale: u32) -> Vec<Texture> {
    let (w, h) = image.dimensions();
    (0..cols * rows)
        .map(|i| {
            let x = i % cols;
            let y = i / cols;
            let mut cell = image::imageops::crop_imm(
                image,
                w * x / cols + 2,
                h * y / rows + 2,
                w / cols - 4,
                h / rows - 4,
            )
            .to_image();
            if scale > 0 {
                cell = image::imageops::resize(
                    &cell,
                    scale,
                    scale,
                    image::imageops::FilterType::Triangle,
                );
            }
            texture(cell)
        })
        .collect()
}

/// One image per team state replaces the per-soldier stack of shadow
/// quads, outline strokes and a second set of selection-ring strokes.
fn footprint(outline: Option<u32>) -> Texture {
    let mut img = RgbaImage::new(84, 32);
    for y in 0..32 {
        for x in 0..84 {
            let dx = x as f32 - 41.5;
            let dy = y as f32 - 15.5;
            let shadow = (dx / 33.).powi(2) + (dy / 9.5).powi(2);
            let edge = (dx / 36.).powi(2) + ((dy + 1.) / 11.7).powi(2);
            let (color, alpha) = if let Some(c) = outline
                && (0.76..1.22).contains(&edge)
            {
                (c, 249)
            } else if outline.is_some() && (0.55..1.42).contains(&edge) {
                (INK, 214)
            } else if shadow < 1. {
                (SHADOW, ((1.12 - shadow * 0.5) * 144.) as u8)
            } else {
                continue;
            };
            let [_, r, g, b] = color.to_be_bytes();
            img.put_pixel(x, y, image::Rgba([r, g, b, alpha]));
        }
    }
    texture(img)
}
fn directions(bytes: &[u8]) -> Vec<Texture> {
    let image = load_png(bytes);
    let mut sprites = split_tiles(&image, 4, 4, 112);
    let reversed = split_tiles(&image::imageops::flip_horizontal(&image), 4, 4, 112);
    for row in reversed.as_chunks::<4>().0 {
        sprites.extend(row.iter().rev().cloned());
    }
    sprites
}
impl Art {
    pub fn ocean(&self) -> &Charts {
        &self.charts
    }
    pub fn field(&self, f: iron_harbor::combat::Field) -> &Texture {
        use iron_harbor::combat::Field::*;
        &self.stages[match f {
            Port => 0,
            Dunes => 1,
            Jungle => 2,
            Rail => 3,
            Valley | Legacy => 4,
            Snow => 5,
        }]
    }
    pub fn scene(&self, winter: bool) -> &Scene {
        self.scenes[usize::from(winter)].get_or_init(|| {
            let (buildings, cards): (&[u8], &[u8]) = if winter {
                (
                    include_bytes!("../assets/winter-buildings.png"),
                    include_bytes!("../assets/winter-sites.png"),
                )
            } else {
                (
                    include_bytes!("../assets/buildings.png"),
                    include_bytes!("../assets/sites.png"),
                )
            };
            Scene {
                buildings: tiles(buildings, 4, 4, 224),
                cards: tiles(cards, 3, 4, 0),
            }
        })
    }
    pub fn load() -> Self {
        let ships = load_png(include_bytes!("../assets/ships.png"));
        let west =
            image::imageops::crop_imm(&ships, 2, 2, ships.width() / 4 - 4, ships.height() / 4 - 4)
                .to_image();
        let charts = Charts {
            chart: texture(load_png(include_bytes!("../assets/ocean.png"))),
            views: tiles(include_bytes!("../assets/ports.png"), 3, 4, 0),
            ships: split_tiles(&ships, 4, 4, 160),
            west: texture(image::imageops::flip_horizontal(&west)),
        };
        drop(ships);
        let compass = charts.ships[11].clone();
        let crew = tiles(include_bytes!("../assets/officers.png"), 2, 2, 196);
        let icons = tiles(include_bytes!("../assets/icons.png"), 4, 4, 112);
        let lighthouse = texture(image::imageops::resize(
            &load_png(include_bytes!("../assets/AppIcon.png")),
            144,
            144,
            image::imageops::FilterType::Triangle,
        ));
        // A hand-pixelled convoy sprite with a separate silhouette for each heading.
        let pixels = [
            "............................",
            "..##############............",
            ".#wwwwwwwwwwwwww#..#####....",
            ".#ayyyyayyyaayyy###ggggg#...",
            ".#ayyyyayyyaayyy##gbbbbw#...",
            ".#aaaaaaaaaaaaaa##gbbbbw#...",
            ".#ssssssssssssss##gggggg###.",
            ".#################ggsggggy#.",
            ".#dggggggggggggggggggggggw#.",
            ".##gg###ggggggggggg###gggg#.",
            "..###mmm###########mmm#####.",
            "....#mbm#.........#mbm#.....",
            ".....###...........###......",
        ];
        let mut truck = RgbaImage::new(28, 13);
        for (y, line) in pixels.into_iter().enumerate() {
            for (x, c) in line.bytes().enumerate() {
                let color: u32 = match c {
                    b'#' => 0x081522,
                    b'w' => 0xfff4c4,
                    b'a' => 0xc6883b,
                    b'y' => 0xffd25c,
                    b's' => 0x936129,
                    b'g' => 0x609393,
                    b'b' => 0x98e6eb,
                    b'm' => 0x4d606e,
                    b'd' => 0xfa6542,
                    _ => continue,
                };
                let [_, r, g, b] = color.to_be_bytes();
                truck.put_pixel(x as u32, y as u32, image::Rgba([r, g, b, 255]));
            }
        }
        let truck = image::imageops::resize(&truck, 112, 52, image::imageops::FilterType::Nearest);
        let raw = load_png(include_bytes!("../assets/gestures.png"));
        let gestures = split_tiles(&raw, 4, 4, 164);
        let arc = image::imageops::crop_imm(
            &raw,
            raw.width() * 2 / 4 + 2,
            raw.height() * 3 / 4 + 2,
            raw.width() / 4 - 4,
            raw.height() / 4 - 4,
        )
        .to_image();
        drop(raw);
        let mut stages = tiles(include_bytes!("../assets/stages.png"), 2, 2, 0);
        stages.push(texture(load_png(include_bytes!("../assets/battle.png"))));
        stages.push(texture(load_png(include_bytes!(
            "../assets/winter-battle.png"
        ))));
        Self {
            compass,
            charts,
            frontline: texture(load_png(include_bytes!("../assets/frontline.png"))),
            feet: [
                None,
                Some(crate::field_view::GREEN),
                Some(crate::field_view::CORAL),
                Some(crate::field_view::BLUE),
            ]
            .map(footprint),
            troops: directions(include_bytes!("../assets/field-units.png")),
            field_fx: directions(include_bytes!("../assets/field-fx.png")),
            swish: texture(image::imageops::flip_horizontal(&arc)),
            gestures,
            stages,
            scenes: Default::default(),
            rivals: tiles(include_bytes!("../assets/opponents.png"), 2, 2, 196),
            units: tiles(include_bytes!("../assets/units.png"), 4, 4, 164),
            scenery: tiles(include_bytes!("../assets/nature.png"), 4, 4, 160),
            icons,
            crew,
            lighthouse,
            truck_left: texture(image::imageops::flip_horizontal(&truck)),
            truck: texture(truck),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn has(self, p: Point) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
    pub fn mid(self) -> Point {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
    pub fn inset(self, n: f32) -> Rect {
        rect(self.x + n, self.y + n, self.w - 2. * n, self.h - 2. * n)
    }
    pub fn bounds(self, s: f32) -> Bounds<Pixels> {
        let l = (self.x * s).round();
        let t = (self.y * s).round();
        Bounds::new(
            point(px(l), px(t)),
            size(
                px(((self.x + self.w) * s).round() - l),
                px(((self.y + self.h) * s).round() - t),
            ),
        )
    }
}
#[derive(Clone, Copy)]
pub struct Layout {
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub map: Rect,
    pub side: f32,
    pub top: f32,
    pub bottom: f32,
}
impl Layout {
    pub fn from_window(w: f32, h: f32) -> Self {
        let scale = (w / 1152.).min(h / 770.).clamp(0.78, 1.38);
        let (w, h) = (w / scale, h / scale);
        let side = (w * 0.26).clamp(322., 368.);
        let top = 70.;
        let bottom = 68.;
        Self {
            w,
            h,
            scale,
            map: rect(0., top, w - side, h - top - bottom),
            side,
            top,
            bottom,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub area: Rect,
    pub action: Action,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Gold,
    Base,
    Active,
    Quiet,
    Danger,
    Disabled,
}
#[derive(Clone, Copy)]
pub enum Face {
    Body,
    Strong,
    Title,
    Mono,
    Digits,
}
use Face::*;

pub struct Pen<'a> {
    pub win: &'a mut Window,
    pub cx: &'a mut App,
    pub art: &'a Art,
    pub scene: &'a Scene,
    pub layout: Layout,
    pub hover: Option<Action>,
    pub down: Option<Action>,
    pub hits: &'a mut Vec<Hit>,
}
impl Pen<'_> {
    pub fn clip(&mut self, r: Rect, draw: impl FnOnce(&mut Pen<'_>)) {
        let mask = ContentMask {
            bounds: r.bounds(self.layout.scale),
        };
        self.win.with_content_mask(Some(mask), |win| {
            let mut p = Pen {
                win,
                cx: self.cx,
                art: self.art,
                scene: self.scene,
                layout: self.layout,
                hover: self.hover,
                down: self.down,
                hits: self.hits,
            };
            draw(&mut p)
        });
    }
    pub fn hit(&mut self, r: Rect, action: Action) {
        self.hits.push(Hit { area: r, action });
    }
    pub fn fill(&mut self, r: Rect, c: u32) {
        if r.w > 0. && r.h > 0. {
            self.win
                .paint_quad(fill(r.bounds(self.layout.scale), rgb(c)));
        }
    }
    pub fn wash(&mut self, r: Rect, c: u32, alpha: u8) {
        if alpha > 0 && r.w > 0. && r.h > 0. {
            self.win.paint_quad(fill(
                r.bounds(self.layout.scale),
                rgba(c << 8 | alpha as u32),
            ));
        }
    }
    pub fn frame(&mut self, r: Rect, c: u32, border: u32, radius: f32) {
        self.win.paint_quad(quad(
            r.bounds(self.layout.scale),
            px(radius * self.layout.scale),
            rgb(c),
            px(1.),
            rgb(border),
            BorderStyle::Solid,
        ));
    }
    pub fn image(&mut self, r: Rect, t: &Texture) {
        let _ = self.win.paint_image(
            r.bounds(self.layout.scale),
            px(0.).into(),
            t.clone(),
            0,
            false,
        );
    }
    pub fn icon(&mut self, k: usize, x: f32, y: f32, s: f32) {
        self.image(rect(x - s / 2., y - s / 2., s, s), &self.art.icons[k]);
    }
    pub fn card(&mut self, k: usize, r: Rect) {
        let w = r.w.max(r.h * 2.);
        let (x, y) = r.mid();
        self.clip(r, |p| {
            p.image(rect(x - w / 2., y - w / 4., w, w / 2.), &p.scene.cards[k])
        });
    }
    pub fn portrait(&mut self, k: usize, r: Rect, border: u32) {
        self.fill(r.inset(-2.), INK);
        self.fill(r.inset(-1.), border);
        self.image(r, &self.art.crew[k]);
    }
    pub fn bar(&mut self, r: Rect, frac: f32, color: u32) {
        self.fill(r, INK);
        let part = rect(r.x, r.y, r.w * frac.clamp(0., 1.), r.h);
        self.fill(part, color);
        self.wash(rect(part.x, part.y, part.w, 1.), 0xffffff, 80);
    }
    pub fn label(&mut self, s: &str, r: Rect, align: f32, pt: f32, color: u32, face: Face) {
        if s.is_empty() || r.w <= 0. {
            return;
        }
        let scale = self.layout.scale;
        #[cfg(target_os = "windows")]
        let mut f = match face {
            _ if s == "⚙" || s == "↵" => font("Segoe UI Symbol"),
            Mono if s.is_ascii() => font("Consolas").bold(),
            Digits if s.is_ascii() => font("Segoe UI").bold(),
            Body => font("Iron Harbor Sans"),
            _ => font("Iron Harbor Sans").bold(),
        };
        #[cfg(not(target_os = "windows"))]
        let mut f = match face {
            Mono => font("Menlo").bold(),
            Digits => font("DIN Alternate").bold(),
            Title => font("Songti SC").bold(),
            Strong => font("PingFang SC").bold(),
            Body => font("PingFang SC"),
        };
        if matches!(face, Body) {
            f.weight = FontWeight::MEDIUM;
        }
        let run = TextRun {
            font: f,
            len: s.len(),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text: SharedString = s.to_string().into();
        let line = self
            .win
            .text_system()
            .shape_line(text, px(pt * scale), &[run], None);
        let width: f32 = line.width.into();
        let origin = point(
            px((r.x * scale + align * (r.w * scale - width).max(0.)).round()),
            px(((r.y + r.h / 2.) * scale - pt * scale * 0.75).round()),
        );
        let height = px(pt * scale * 1.5);
        if width > r.w * scale + 1. {
            let mask = ContentMask {
                bounds: rect(r.x, r.y - 3., r.w, r.h + 6.).bounds(scale),
            };
            self.win.with_content_mask(Some(mask), |win| {
                let _ = line.paint(origin, height, win, self.cx);
            });
        } else {
            let _ = line.paint(origin, height, self.win, self.cx);
        }
    }
    // Explicit coordinates keep single-line map and HUD annotations legible at their call sites.
    #[allow(clippy::too_many_arguments)]
    pub fn left(&mut self, s: &str, x: f32, cy: f32, w: f32, pt: f32, color: u32, face: Face) {
        self.label(s, rect(x, cy - pt, w, pt * 2.), 0., pt, color, face)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn right(&mut self, s: &str, x: f32, cy: f32, w: f32, pt: f32, color: u32, face: Face) {
        self.label(s, rect(x - w, cy - pt, w, pt * 2.), 1., pt, color, face)
    }
    pub fn center(&mut self, s: &str, r: Rect, pt: f32, color: u32, face: Face) {
        self.label(s, r, 0.5, pt, color, face)
    }
    pub fn button(&mut self, mut r: Rect, a: Action, s: &str, style: Button, pt: f32) {
        let hover = self.hover == Some(a);
        let press = self.down == Some(a);
        let (bg, border, fg, shadow, highlight) = match style {
            Button::Gold => (
                if hover { 0xffd885 } else { 0xf7be5d },
                0xffdc89,
                0x30261c,
                0x925621,
                0xffe69e,
            ),
            Button::Active => (0x38515a, 0xe9b65f, GOLD, 0x0d1e28, 0x50707a),
            Button::Base => (
                if hover { 0x385969 } else { LITE },
                if hover { SOFT } else { LINE },
                TEXT,
                INK,
                0x446475,
            ),
            Button::Quiet => (
                if hover { LITE } else { DARK },
                if hover { MUTED } else { LINE },
                if hover { TEXT } else { SOFT },
                INK,
                0x273e49,
            ),
            Button::Danger => (
                if hover { 0xa4483b } else { 0x753730 },
                0xe4775f,
                TEXT,
                0x451f1c,
                0xbc6350,
            ),
            Button::Disabled => (0x233845, LINE, MUTED, DARK, 0x2e4853),
        };
        self.hit(r, a);
        if press && style != Button::Disabled {
            r.y += 2.;
            r.h -= 2.;
        }
        self.frame(r, shadow, INK, 4.);
        let top = rect(
            r.x,
            r.y,
            r.w,
            r.h - if press {
                0.
            } else if style == Button::Gold {
                4.
            } else {
                2.
            },
        );
        self.frame(top, bg, border, 3.);
        self.fill(rect(top.x + 3., top.y + 1., top.w - 6., 1.), highlight);
        self.center(s, top, pt, fg, Strong);
    }
    pub fn rule(&mut self, x: f32, y: f32, w: f32) {
        self.fill(rect(x, y, w, 1.), LINE);
    }
    pub fn costs(&mut self, cost: Cargo, available: Cargo, x: f32, y: f32, max_w: f32) {
        let count = cost.iter().filter(|&&v| v > 0).count().max(1);
        let stride = (max_w / count as f32).min(76.);
        let mut x = x;
        for (i, &n) in cost.iter().enumerate() {
            if n > 0 {
                self.icon(i, x + 10., y, 20.);
                self.left(
                    &n.to_string(),
                    x + 23.,
                    y,
                    stride - 21.,
                    14.,
                    if available[i] < n { RED } else { TEXT },
                    Mono,
                );
                x += stride;
            }
        }
    }
}
