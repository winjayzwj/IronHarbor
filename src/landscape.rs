//! Terrain is baked exactly once per seed/season, not per pan, zoom or frame.
//! Every field, track and tree comes from world coordinates.
use crate::draw::{Texture, load_png, texture};
use image::{
    Rgba, RgbaImage,
    imageops::{self, FilterType},
};
use iron_harbor::{
    terrain::*,
    world::{Point, SITES},
};

pub struct Prop {
    pub center: Point,
    pub icon: usize,
    pub size: f32,
}
pub struct Landscape {
    pub objects: Vec<Prop>,
    pub distant: Texture,
    pub key: (u32, bool),
    pub ground: Texture,
    pub radar: Texture,
}
const P: i32 = 12;
const W: i32 = COLS * P;
const H: i32 = ROWS * P;
const RES: f32 = P as f32 / CELL;
fn color(v: u32) -> Rgba<u8> {
    let [_, r, g, b] = v.to_be_bytes();
    Rgba([r, g, b, 255])
}
fn tint(v: u32, delta: i32) -> Rgba<u8> {
    let mut pixel = color(v);
    for c in &mut pixel.0[..3] {
        *c = (*c as i32 + delta).clamp(0, 255) as u8;
    }
    pixel
}
fn put(buf: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    if (0..W).contains(&x) && (0..H).contains(&y) {
        buf.put_pixel(x as u32, y as u32, c);
    }
}
fn disk(buf: &mut RgbaImage, cx: i32, cy: i32, w: i32, h: i32, c: Rgba<u8>) {
    for y in -h..=h {
        let dx = (w as f32 * (1. - (y as f32 / h as f32).powi(2)).max(0.).sqrt()) as i32;
        for x in -dx..=dx {
            put(buf, cx + x, cy + y, c);
        }
    }
}
fn local(p: Point) -> (i32, i32) {
    ((p.0 * RES) as i32, (p.1 * RES) as i32)
}

impl Landscape {
    pub fn bake(map: &Terrain, winter: bool) -> Self {
        let mut surface = land(map, winter);
        fields(&mut surface, map, winter);
        roads(&mut surface, map, winter);
        staging(&mut surface, map, winter);
        let (objects, ground) = details(&mut surface, map, winter);
        let radar = imageops::resize(&surface, 360, 240, FilterType::Triangle);
        let distant = texture(imageops::resize(&surface, 1680, 1120, FilterType::Triangle));
        Self {
            key: (map.seed, winter),
            objects,
            ground,
            distant,
            radar: texture(radar),
        }
    }
    pub fn release(&self, w: &mut gpui::Window) {
        let _ = w.drop_image(self.ground.clone());
        let _ = w.drop_image(self.radar.clone());
        let _ = w.drop_image(self.distant.clone());
    }
}

fn land(map: &Terrain, winter: bool) -> RgbaImage {
    let seed = map.seed;
    let mut surface = RgbaImage::new(W as u32, H as u32);
    let colors = if winter {
        [
            0x869fbb, 0x98b2cd, 0xabc8dd, 0xbad6e3, 0xd1e5e9, 0xdbebef, 0xe5f2f6, 0xf3f7f2,
            0xfffaf0,
        ]
    } else {
        [
            0x315e42, 0x417244, 0x55883e, 0x68993e, 0x7fa945, 0x95b54a, 0xa6bf51, 0xb4ca5e,
            0xb9c560,
        ]
    };
    for (x, y, pixel) in surface.enumerate_pixels_mut() {
        let (i, j) = (x as i32, y as i32);
        let (u, v) = (i as f32 / P as f32 - 0.5, j as f32 / P as f32 - 0.5);
        let a = (u.floor() as i32).clamp(0, COLS - 2);
        let b = (v.floor() as i32).clamp(0, ROWS - 2);
        let s = (u - a as f32).clamp(0., 1.);
        let t = (v - b as f32).clamp(0., 1.);
        let [nw, ne, sw, se] =
            [(a, b), (a + 1, b), (a, b + 1), (a + 1, b + 1)].map(|pt| map.tile(pt));
        let lerp =
            |a: f32, b: f32, c: f32, d: f32| (a + (b - a) * s) * (1. - t) + (c + (d - c) * s) * t;
        let hash = roll(i, j, seed);
        let small = noise(u * 2.2, v * 2.2, seed ^ 401);
        let a = lerp(nw.altitude, ne.altitude, sw.altitude, se.altitude) + (small - 0.5) * 0.42;
        let speckle = (hash % 7) as i32 - 3;
        if a < 0. {
            let wave = noise(u * 1.7, v * 5.2, seed ^ 673);
            let d = a + (wave - 0.5) * 0.48;
            let shade = if d > -0.13 {
                0xfbf6c9
            } else if d > -0.29 {
                0x91ecd2
            } else if d > -0.6 {
                0x32c9b4
            } else if d > -1.15 {
                0x129f99
            } else if d > -1.9 {
                0x118a90
            } else if d > -3.5 {
                0x0b6d81
            } else if d > -5.8 {
                0x0c5a73
            } else {
                0x0e4865
            };
            *pixel = tint(
                if wave > 0.91 {
                    0xc5f8ed
                } else if wave > 0.83 {
                    0x51c5c2
                } else {
                    shade
                },
                speckle + (wave * 11.) as i32 - 5,
            );
        } else if a < 1.12 {
            let shade = if a < 0.18 {
                0xf9df96
            } else if a < 0.5 {
                0xe3b973
            } else if a < 0.68 {
                0x80593e
            } else if a < 0.95 {
                0xab7c49
            } else {
                0xcda866
            };
            *pixel = tint(
                if winter && a < 0.5 { 0xb9dcea } else { shade },
                speckle + ((small - 0.5) * 29.) as i32,
            );
        } else {
            let forest = lerp(nw.forest, ne.forest, sw.forest, se.forest);
            let rock = lerp(nw.rock, ne.rock, sw.rock, se.rock);
            let cover = noise(u * 0.4, v * 0.4, seed ^ 932);
            let tier = (4.8 + (0.49 - forest) * 6. + (cover - 0.5) * 2.1 + (small - 0.5) * 1.4
                - (rock - 0.6).max(0.) * 9.)
                .clamp(0., 8.);
            let shade = if rock > 0.78 && !winter {
                0x859057
            } else {
                colors[tier as usize]
            };
            *pixel = tint(shade, speckle + if hash % 81 == 4 { 16 } else { 0 });
        }
    }
    for n in 0..46000 {
        let v = roll(n, 281, seed);
        let (x, y) = ((v % W as u32) as i32, ((v >> 15) % H as u32) as i32);
        let tile = map.tile((x / P, y / P));
        if tile.altitude > 1.4 {
            let tint = if winter {
                0xb3cadb
            } else if v.is_multiple_of(6) {
                0xecd669
            } else if v.is_multiple_of(3) {
                0x59883d
            } else {
                0xb9ca60
            };
            put(&mut surface, x, y, color(tint));
            put(&mut surface, x - 1, y - 1, color(tint));
            put(&mut surface, x + 2, y - 1, color(tint));
        } else if tile.altitude < -0.6 && v.is_multiple_of(4) {
            let c = color(if v.is_multiple_of(7) {
                0x9af3e4
            } else {
                0x2d98a5
            });
            for a in 0..2 + (v % 6) as i32 {
                put(&mut surface, x + a, y, c);
            }
        }
    }
    surface
}

fn fields(buf: &mut RgbaImage, map: &Terrain, winter: bool) {
    let mut farms = vec![(CAMP[1], 39, 30)];
    for (i, &c) in map.spots.iter().enumerate() {
        if SITES[i].card == 2 {
            farms.push((c, 64, 46));
        }
    }
    for (cell, w, h) in farms {
        let (cx, cy) = local(center(cell));
        for y in -h..=h {
            for x in -w..=w {
                let a = x + cx;
                let b = y + cy;
                let q = (a / P, b / P);
                if !inside(q) || map.tile(q).altitude < 1. {
                    continue;
                }
                let seed = roll(a, b, map.seed);
                let edge = x.abs() == w || y.abs() == h;
                let farm = ((x + w) / 22 + (y + h) / 27) % 4;
                let mut c = match farm {
                    0 => 0xe8ac35,
                    1 => 0xf6c94a,
                    2 => 0xacbf48,
                    _ => 0xc29338,
                };
                if x % 23 == 0 || y % 28 == 0 {
                    c = 0x8a752f;
                } else if winter && !seed.is_multiple_of(4) {
                    c = 0xe2e8de;
                }
                let shade = if (x + y / 5).rem_euclid(4) == 1 {
                    -34
                } else {
                    6
                };
                put(buf, a, b, tint(c, shade + (seed % 29) as i32 - 12));
                if edge {
                    put(buf, a, b, color(0x785233));
                    if (x + y) % 6 == 0 {
                        for dy in 1..=3 {
                            put(
                                buf,
                                a,
                                b - dy,
                                color(if dy == 3 { 0xf4c97f } else { 0x985d37 }),
                            );
                        }
                    }
                }
            }
        }
    }
}

fn roads(buf: &mut RgbaImage, map: &Terrain, winter: bool) {
    let mut pixels = vec![false; (W * H) as usize];
    let mut path = Vec::new();
    let mut connect = |start: Point, finish: Point| {
        let (x, y) = local(start);
        let (ex, ey) = local(finish);
        let steps = (ex - x).abs().max((ey - y).abs()).max(1);
        for k in 0..=steps {
            let a = x + k * (ex - x) / steps;
            let b = y + k * (ey - y) / steps;
            let idx = (b * W + a) as usize;
            if !pixels[idx] {
                pixels[idx] = true;
                path.push((a, b));
            }
        }
    };
    for route in &map.routes {
        for edge in route.nodes.windows(2) {
            connect(edge[0], edge[1]);
        }
    }
    for (i, j) in [
        (1, 2),
        (2, 6),
        (6, 5),
        (5, 4),
        (4, 3),
        (3, 1),
        (0, 3),
        (0, 6),
    ] {
        connect(center(CAMP[i]), center(CAMP[j]));
    }
    let palette = if winter {
        [0x8499aa, 0xaaacb4, 0xd9cab3, 0xe8ded1]
    } else {
        [0x756233, 0xb28a46, 0xdcb471, 0xe9c78a]
    };
    for (r, &shade) in [6, 5, 4, 3].iter().zip(&palette) {
        for &(x, y) in &path {
            disk(buf, x, y, *r, *r, color(shade));
        }
    }
    for &(x, y) in &path {
        let n = roll(x, y, map.seed);
        for q in [-2, 2] {
            put(buf, x + q, y, tint(palette[2], (n % 29) as i32 - 11));
            if n.is_multiple_of(7) {
                put(buf, x, y + q, tint(palette[1], 22));
            }
        }
    }
    let (x, y) = local(center(CAMP[0]));
    for v in -29..=24 {
        for u in -34..=34 {
            let rock = roll((u + v / 4 % 2 * 4) / 8, v / 4, map.seed);
            put(
                buf,
                x + u,
                y + v,
                tint(
                    if u.abs() == 34 || v % 4 == 0 {
                        0x968e73
                    } else {
                        0xbcb598
                    },
                    (rock % 18) as i32 - 9,
                ),
            );
        }
    }
}

// Worn paving, apron paint and inset curbs put the muster lanes on the
// terrain layer; ray positions and surface texture stay aligned at any zoom.
fn staging(buf: &mut RgbaImage, map: &Terrain, winter: bool) {
    for (slot, (cell, width, height)) in
        [((51, 93), 53, 24), ((51, 81), 47, 13), ((61, 89), 26, 41)]
            .into_iter()
            .enumerate()
    {
        let (x, y) = local(center(cell));
        for row in -height..=height {
            for col in -width..=width {
                let (ax, ay) = (x + col, y + row);
                let spot = (ax / P, ay / P);
                if !map.reachable(spot) {
                    continue;
                }
                let edge = (width - col.abs()).min(height - row.abs());
                if (width - col.abs()) + (height - row.abs()) < 5 {
                    continue;
                }
                let n = roll(ax / 2, ay / 2, map.seed);
                let seam = ay % 9 == 0 || (ax + ay / 9 % 2 * 6) % 14 == 0;
                let paint = if slot == 2 {
                    (col.abs() == 12 && row.abs() % 24 < 9) || (row.abs() == 12 && col.abs() < 19)
                } else {
                    (row.abs() == height - 4 && col.abs() % 10 < 6)
                        || ((col + width - 5) % 12 == 0 && row.abs() >= height - 7)
                };
                let shade = if edge == 0 {
                    0x4f5039
                } else if edge == 1 {
                    0xd0c19f
                } else if paint && !n.is_multiple_of(10) {
                    0xf8d98c
                } else if seam {
                    if winter { 0x8493a1 } else { 0x88826e }
                } else if winter {
                    0xb3c0ca
                } else {
                    0xa69e85
                };
                put(buf, ax, ay, tint(shade, (n % 19) as i32 - 9));
            }
        }
    }
}
fn details(buf: &mut RgbaImage, map: &Terrain, winter: bool) -> (Vec<Prop>, Texture) {
    let sheet = load_png(include_bytes!("../assets/nature.png"));
    let mut sprites = vec![];
    for (i, width) in [
        28, 42, 28, 19, 23, 60, 90, 126, 28, 43, 26, 22, 49, 43, 61, 118,
    ]
    .iter()
    .enumerate()
    {
        let x = i as u32 % 4 * sheet.width() / 4;
        let y = i as u32 / 4 * sheet.height() / 4;
        let size = sheet.width() / 4 - 8;
        let cell = imageops::crop_imm(&sheet, x + 4, y + 4, size, size).to_image();
        sprites.push(imageops::resize(
            &cell,
            *width,
            *width,
            FilterType::Triangle,
        ));
    }
    let mut masks = vec![false; (COLS * ROWS) as usize];
    for y in 0..ROWS {
        for x in 0..COLS {
            let c = (x, y);
            let blocked = map.tile(c).road || map.spots.contains(&c) || CAMP.contains(&c);
            if blocked {
                let r = if map.spots.contains(&c) || CAMP.contains(&c) {
                    2
                } else {
                    1
                };
                for v in -r..=r {
                    for u in -r..=r {
                        let next = (x + u, y + v);
                        if inside(next) {
                            masks[index(next)] = true;
                        }
                    }
                }
            }
        }
    }
    let mut items = vec![];
    for y in 0..ROWS {
        for x in 0..COLS {
            let tile = map.tile((x, y));
            if (x - 51).abs() <= 5 && ((y - 93).abs() <= 3 || (y - 81).abs() <= 2)
                || (x - 61).abs() <= 3 && (y - 89).abs() <= 4
            {
                continue;
            }
            if tile.altitude < 0.3 || masks[index((x, y))] {
                continue;
            }
            let hash = roll(x, y, map.seed ^ 723);
            let (ax, ay) = (
                x * P + (hash % 12) as i32,
                y * P + ((hash >> 8) % 12) as i32,
            );
            let f = tile.forest;
            let n = hash % 100;
            let camp = (x - 51).abs() < 15 && (y - 88).abs() < 15;
            if camp && (x - 51).abs() < 10 && (y - 88).abs() < 9 && (x % 6 == 0 || y % 6 == 4) {
                continue;
            }
            let rocky = tile.rock > 0.74 && !camp;
            let clear = |rx: i32, ry: i32| {
                (-(ry - 1)..=1).all(|d| {
                    (-rx..=rx).all(|k| {
                        let q = (x + k, y + d);
                        inside(q) && !masks[index(q)] && map.tile(q).altitude > 0.
                    })
                })
            };
            let kind = if rocky && n < 9 && clear(5, 9) {
                if tile.rock > 0.81 { 7 } else { 6 }
            } else if tile.rock > 0.68 && n < 14 && !camp {
                if winter {
                    11
                } else if n < 5 && clear(2, 4) {
                    5
                } else {
                    4
                }
            } else if (f > 0.64 && n < 47) || (f > 0.50 && n < 27) || (f > 0.34 && n < 9) || n < 2 {
                let k = if hash % 11 == 1 {
                    2
                } else if hash.is_multiple_of(4) {
                    1
                } else {
                    0
                };
                if winter { k + 8 } else { k }
            } else if n < 16 {
                if winter { 11 } else { 3 }
            } else {
                continue;
            };
            if matches!(kind, 0 | 1 | 2 | 8 | 9 | 10) && !clear(1, 2) {
                continue;
            }
            items.push((ay, ax, kind));
        }
    }
    items.sort_unstable();
    let mut objects = Vec::with_capacity(items.len());
    for &(y, x, i) in &items {
        let s = sprites[i].width() as i32;
        objects.push(Prop {
            center: (x as f32 / RES, y as f32 / RES),
            size: s as f32 / RES,
            icon: i,
        });
    }
    for &c in &map.bridges {
        let (x, y) = local(center(c));
        let bridge = imageops::resize(&sprites[15], 144, 105, FilterType::Triangle);
        imageops::overlay(buf, &bridge, (x - 72) as i64, (y - 63) as i64);
    }
    for (x, y) in [(200, 139), (12, 69), (10, 126)] {
        if map.tile((x, y)).altitude < 0. {
            let (a, b) = local(center((x, y)));
            imageops::overlay(buf, &sprites[14], (a - 30) as i64, (b - 31) as i64);
        }
    }
    // A quay extends into the bay to the west of the port.
    let pier_y = 96 * P;
    let shore = (22..42)
        .find(|&x| map.tile((x, 96)).altitude > 0.3)
        .unwrap_or(37)
        * P;
    for y in pier_y - 10..=pier_y + 10 {
        for x in (shore - 68)..=(shore + 9) {
            let c = if y <= pier_y + 6 {
                if x % 5 == 0 { 0x754525 } else { 0xbf874b }
            } else {
                0x533626
            };
            put(
                buf,
                x,
                y,
                tint(c, (roll(x / 5, y, map.seed) % 21) as i32 - 10),
            );
        }
    }
    for k in 0..6 {
        for y in [pier_y - 10, pier_y + 7] {
            disk(buf, shore - 65 + k * 14, y, 2, 3, color(0x402b23));
            disk(buf, shore - 65 + k * 14, y - 3, 2, 1, color(0xf3ca78));
        }
    }
    imageops::overlay(buf, &sprites[14], (shore - 77) as i64, (pier_y - 38) as i64);
    // Group all static shadows in the ground layer to avoid alternating
    // thousands of colored quads and transparent sprites on every frame.
    for &(y, x, i) in &items {
        let s = sprites[i].width() as i32;
        let shade = if winter { 0x8ca3b8 } else { 0x456738 };
        disk(buf, x + 1, y, s * 3 / 10, (s / 11).max(1), color(shade));
    }
    let ground = texture(buf.clone());
    for (y, x, i) in items {
        let sprite = &sprites[i];
        let s = sprite.width() as i32;
        imageops::overlay(buf, sprite, (x - s / 2) as i64, (y - s * 9 / 10) as i64);
    }
    (objects, ground)
}
