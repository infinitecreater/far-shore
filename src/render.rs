//! 2.5D 等距渲染：全部用纯色几何图元，不加载任何美术资源。
//! 投影与分层可见性按 v5.2 §2.4 / §14.6。

use crate::data::Defs;
use crate::types::{terrain_at, terrain_height, GridPos};
use crate::world::World;
use macroquad::prelude::*;

pub const TILE_W: f32 = 64.0;
pub const TILE_H: f32 = 32.0;
pub const LAYER_H: f32 = 96.0;
/// 1 层 = 4 m（§2.4），高度以米为连续量参与投影。
pub const METERS_PER_LAYER: f32 = 4.0;
pub const PX_PER_METER: f32 = LAYER_H / METERS_PER_LAYER;
/// 高 DPI 屏幕上统一放大文字，提升可读性；draw_label 与 measure_label 同步缩放。
const FONT_SCALE: f32 = 1.18;

#[derive(Clone)]
pub struct Fonts {
    pub cjk: Option<Font>,
}

impl Fonts {
    pub async fn load() -> Self {
        let candidates = [
            "assets/NotoSansSC-VF.ttf",
            "C:/Windows/Fonts/NotoSansSC-VF.ttf",
            "C:/Windows/Fonts/Deng.ttf",
            "C:/Windows/Fonts/msyh.ttc",
        ];
        for path in candidates {
            if let Ok(font) = macroquad::text::load_ttf_font(path).await {
                return Self { cjk: Some(font) };
            }
        }
        Self { cjk: None }
    }
}

pub fn draw_label(fonts: &Fonts, text: &str, x: f32, y: f32, size: f32, color: Color) {
    let size = size * FONT_SCALE;
    match &fonts.cjk {
        Some(font) => {
            draw_text_ex(
                text,
                x,
                y,
                TextParams {
                    font: Some(font),
                    font_size: size as u16,
                    font_scale: 1.0,
                    color,
                    ..Default::default()
                },
            );
        }
        None => {
            draw_text(text, x, y, size, color);
        }
    }
}

pub fn measure_label(fonts: &Fonts, text: &str, size: f32) -> Vec2 {
    let size = size * FONT_SCALE;
    let d = match &fonts.cjk {
        Some(font) => measure_text(text, Some(font), size as u16, 1.0),
        None => measure_text(text, None, size as u16, 1.0),
    };
    Vec2::new(d.width, d.height)
}

/// 浅色方块上的标签可读性：先垫一块半透明深色底，再画文字。
pub fn draw_label_shadow(fonts: &Fonts, text: &str, x: f32, y: f32, size: f32, color: Color) {
    let m = measure_label(fonts, text, size);
    draw_rectangle(x - 4.0, y - size + 2.0, m.x + 8.0, m.y + 4.0, Color::new(0.04, 0.04, 0.04, 0.62));
    draw_label(fonts, text, x, y, size, color);
}

pub fn hex_color(v: u32) -> Color {
    Color::new(
        ((v >> 16) & 0xff) as f32 / 255.0,
        ((v >> 8) & 0xff) as f32 / 255.0,
        (v & 0xff) as f32 / 255.0,
        1.0,
    )
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub x: f32,
    pub z: f32,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            z: 0.0,
            zoom: 1.0,
        }
    }
}

impl Camera {
    /// 以米为单位投影；相机只跟随玩家水平位置，不控制高度。
    /// 地形起伏与跳跃高度直接体现为屏幕上的上下位移。
    pub fn project_m(&self, x: f32, z: f32, meters: f32, center: Vec2) -> Vec2 {
        let dx = x - self.x;
        let dz = z - self.z;
        Vec2::new(
            center.x + (dx - dz) * TILE_W * 0.5 * self.zoom,
            center.y + (dx + dz) * TILE_H * 0.5 * self.zoom
                - meters * PX_PER_METER * self.zoom,
        )
    }

    /// 扩展点：建筑层投影，层 y 的底面等于 y * 4 m。
    #[allow(dead_code)]
    pub fn project(&self, x: f32, z: f32, y: i16, center: Vec2) -> Vec2 {
        self.project_m(x, z, y as f32 * METERS_PER_LAYER, center)
    }

    /// 屏幕点反投影到地面平面（y = 0 层）。
    pub fn unproject(&self, screen: Vec2, center: Vec2) -> (f32, f32) {
        let sx = (screen.x - center.x) / (TILE_W * 0.5 * self.zoom);
        let sy = (screen.y - center.y) / (TILE_H * 0.5 * self.zoom);
        ((sx + sy) * 0.5 + self.x, (sy - sx) * 0.5 + self.z)
    }

    fn alpha_for(&self, y: i16, cross_section: bool) -> Option<f32> {
        match y {
            0 => Some(1.0),
            1 => Some(if cross_section { 0.28 } else { 0.5 }),
            _ if cross_section => None,
            _ => Some(0.35),
        }
    }
}

fn tri(a: Vec2, b: Vec2, c: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
}

fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    tri(a, b, c, color);
    tri(a, c, d, color);
}

/// 绘制完整世界。screen_center 通常为可视区中心（留出右侧面板）。
pub fn draw_world(
    world: &World,
    defs: &Defs,
    fonts: &Fonts,
    cam: &Camera,
    screen_center: Vec2,
    hover: Option<GridPos>,
    selected: Option<GridPos>,
    preview: Option<(&str, GridPos, u8, bool)>,
    cross_section: bool,
    night: bool,
) {
    // 无限地图：以玩家为中心的滚动窗口，走到哪里地形渲染到哪里。
    let radius = 22_i32;
    let cx = cam.x.round() as i32;
    let cz = cam.z.round() as i32;
    // 地形：按 x+z 顺序绘制，每格是一根带侧壁的柱子，高度按米投影。
    for sum in (cx + cz - radius * 2)..=(cx + cz + radius * 2) {
        for x in (cx - radius)..=(cx + radius) {
            let z = sum - x;
            if z < cz - radius || z > cz + radius {
                continue;
            }
            let alpha = match cam.alpha_for(0, cross_section) {
                Some(a) => a,
                None => continue,
            };
            let h = terrain_height(world.seed, x, z) as f32;
            let center = cam.project_m(x as f32, z as f32, h, screen_center);
            if center.x < -120.0 || center.x > screen_max_x() + 120.0 || center.y < -160.0 || center.y > screen_max_y() + 160.0 {
                continue;
            }
            let cell = terrain_at(world.seed, &world.terrain_cache, x, z);
            let is_water = cell.kind == crate::types::TerrainKind::Water;
            let (r, g, b) = cell.kind.color();
            let mut shade = 1.0;
            if night {
                shade *= 0.55;
            }
            if (x + z) % 7 == 0 {
                shade *= 0.94;
            }
            let corners = [
                (x as f32 - 0.5, z as f32 - 0.5),
                (x as f32 + 0.5, z as f32 - 0.5),
                (x as f32 + 0.5, z as f32 + 0.5),
                (x as f32 - 0.5, z as f32 + 0.5),
            ];
            // 水面下沉 0.35 m，露出岸边侧壁，形成可见水位。
            let surface = if is_water { h - 0.35 } else { h };
            let top: Vec<Vec2> = corners
                .iter()
                .map(|(cx, cz)| cam.project_m(*cx, *cz, surface, screen_center))
                .collect();

            // 相邻较低时露出侧壁；较高的一侧由邻格自己覆盖。
            // 水格相邻按水位高度比较，让陆地一侧露出岸壁。
            let hx = neighbor_surface(world.seed, &world.terrain_cache, x + 1, z);
            let hz = neighbor_surface(world.seed, &world.terrain_cache, x, z + 1);
            if hx < h {
                let low = hx;
                let b1 = cam.project_m(corners[1].0, corners[1].1, low, screen_center);
                let b2 = cam.project_m(corners[2].0, corners[2].1, low, screen_center);
                quad(top[1], top[2], b2, b1, Color::new(r * shade * 0.62, g * shade * 0.62, b * shade * 0.62, alpha));
            }
            if hz < h {
                let low = hz;
                let b2 = cam.project_m(corners[2].0, corners[2].1, low, screen_center);
                let b3 = cam.project_m(corners[3].0, corners[3].1, low, screen_center);
                quad(top[2], top[3], b3, b2, Color::new(r * shade * 0.43, g * shade * 0.43, b * shade * 0.43, alpha));
            }
            let face = Color::new(r * shade, g * shade, b * shade, alpha);
            quad(top[0], top[1], top[2], top[3], face);
            for i in 0..4 {
                draw_line(top[i].x, top[i].y, top[(i + 1) % 4].x, top[(i + 1) % 4].y, 1.0, with_alpha(Color::new(0.02, 0.02, 0.02, 1.0), alpha * 0.6));
            }

            // 水面波纹：两条随时间起伏的浅色短线，纯几何无贴图。
            if is_water && alpha > 0.5 {
                let t = get_time() as f32;
                for k in 0..2 {
                    let phase = (t * 0.6 + x as f32 * 0.3 + z as f32 * 0.2 + k as f32 * 1.7).sin();
                    let off = phase * 0.16;
                    let a = cam.project_m(x as f32 - 0.28 + off, z as f32 - 0.12, surface, screen_center);
                    let b = cam.project_m(x as f32 + 0.22 + off, z as f32 - 0.12, surface, screen_center);
                    draw_line(a.x, a.y, b.x, b.y, 1.5, with_alpha(Color::new(0.55, 0.82, 0.92, 1.0), 0.45));
                }
            }

            if cell.remaining_kg > 0.0 {
                let mark = hex_color(match cell.kind {
                    crate::types::TerrainKind::MetalOre => 0xb08a6a,
                    crate::types::TerrainKind::MineralOre => 0x7fb6d8,
                    crate::types::TerrainKind::Limestone => 0xe6e1d2,
                    crate::types::TerrainKind::SilicaSand => 0xf0dca0,
                    crate::types::TerrainKind::Coal => 0x6e6a66,
                    _ => 0xffffff,
                });
                draw_circle(center.x - 8.0, center.y - 2.0, 3.0, with_alpha(mark, alpha));
                draw_circle(center.x + 7.0, center.y + 2.0, 2.5, with_alpha(mark, alpha));
                draw_circle(center.x + 2.0, center.y - 6.0, 2.0, with_alpha(mark, alpha));
            }
        }
    }

    // 建筑：按 (x+z, y) 排序，先远后近。
    let mut buildings: Vec<_> = world.buildings.iter().collect();
    buildings.sort_by_key(|b| (b.x + b.z + b.w as i32 + b.d as i32, b.y));
    for b in buildings {
        let alpha = match cam.alpha_for(b.y, cross_section) {
            Some(a) => a,
            None => continue,
        };
        let def = defs.buildings.get(&b.def_id);
        let color = def.map(|d| hex_color(d.color)).unwrap_or(hex_color(0x888888));
        let mut shade = if night { 0.65 } else { 1.0 };
        if b.def_id == "lander" && world.dismantled_parts.iter().any(|s| s == "shield") {
            shade *= 0.85;
        }
        // 建筑坐落在地形高度之上，地面层的建筑随起伏一起抬升。
        let ground = terrain_height(world.seed, b.x + b.w as i32 / 2, b.z + b.d as i32 / 2) as f32;
        let base_m = b.y as f32 * METERS_PER_LAYER + ground;
        let top_m = base_m + METERS_PER_LAYER;
        let corners = [
            (b.x as f32 - 0.5, b.z as f32 - 0.5),
            ((b.x + b.w as i32) as f32 - 0.5, b.z as f32 - 0.5),
            ((b.x + b.w as i32) as f32 - 0.5, (b.z + b.d as i32) as f32 - 0.5),
            (b.x as f32 - 0.5, (b.z + b.d as i32) as f32 - 0.5),
        ];
        let base: Vec<Vec2> = corners.iter().map(|(x, z)| cam.project_m(*x, *z, base_m, screen_center)).collect();
        let top: Vec<Vec2> = corners
            .iter()
            .map(|(x, z)| cam.project_m(*x, *z, top_m, screen_center))
            .collect();
        let side = Color::new(color.r * shade * 0.6, color.g * shade * 0.6, color.b * shade * 0.6, alpha);
        quad(base[1], base[2], top[2], top[1], side);
        quad(base[2], base[3], top[3], top[2], Color::new(color.r * shade * 0.42, color.g * shade * 0.42, color.b * shade * 0.42, alpha));
        quad(top[0], top[1], top[2], top[3], Color::new(color.r * shade, color.g * shade, color.b * shade, alpha));
        for i in 0..4 {
            draw_line(top[i].x, top[i].y, top[(i + 1) % 4].x, top[(i + 1) % 4].y, 1.5, with_alpha(BLACK, alpha * 0.7));
        }

        // 田块/太阳能的简易纹理，避免纯色块难以辨认。
        if b.def_id == "field" {
            for i in 1..b.w {
                let p = cam.project_m((b.x + i as i32) as f32, b.z as f32, top_m, screen_center);
                let q = cam.project_m((b.x + i as i32) as f32, (b.z + b.d as i32) as f32, top_m, screen_center);
                draw_line(p.x, p.y, q.x, q.y, 1.0, with_alpha(DARKGRAY, alpha * 0.6));
            }
            if let Some(plot) = world.plot_for(b.id) {
                if let Some(crop) = &plot.crop {
                    let c = cam.project_m(b.x as f32 + 2.0, b.z as f32 + 2.0, top_m, screen_center);
                    let ratio = (crop.days_grown / crop.kind.grow_days()).min(1.0);
                    draw_circle(c.x, c.y - 3.0, 2.0 + ratio * 5.0, with_alpha(LIME, alpha));
                }
            }
        } else if b.def_id.starts_with("solar") {
            for i in 0..3 {
                let p = cam.project_m(b.x as f32 + 0.4 + i as f32 * 0.5, b.z as f32 + 0.5, top_m, screen_center);
                draw_line(p.x, p.y, p.x + 6.0, p.y - 2.0, 1.0, with_alpha(Color::new(0.5, 0.8, 1.0, 1.0), alpha));
            }
        }
        let (cx, cz) = b.center();
        let label = cam.project_m(cx, cz, top_m, screen_center);
        let label_text = def.map(|d| d.name.as_str()).unwrap_or(&b.def_id);
        let label_size = 14.0 * cam.zoom;
        let label_x = label.x - measure_label(fonts, label_text, label_size).x * 0.5;
        draw_label_shadow(
            fonts,
            label_text,
            label_x,
            label.y - 10.0,
            label_size,
            with_alpha(hex_color(0xffd166), alpha),
        );
    }

    // 玩家标记：脚底站在连续高度上，升降时屏幕上真实上下移动。
    let p = &world.player;
    let ppos = cam.project_m(p.x, p.z, p.height, screen_center);
    draw_circle(ppos.x, ppos.y, 10.0 * cam.zoom, with_alpha(BLACK, 0.35));
    draw_circle(ppos.x, ppos.y - 14.0 * cam.zoom, 7.0 * cam.zoom, hex_color(0xffb000));
    draw_rectangle(ppos.x - 2.0 * cam.zoom, ppos.y - 30.0 * cam.zoom, 4.0 * cam.zoom, 16.0 * cam.zoom, hex_color(0xd9d2c4));

    // 悬停/选中高亮。
    if let Some(h) = hover {
        let hm = if h.y == 0 {
            terrain_height(world.seed, h.x, h.z) as f32
        } else {
            h.y as f32 * METERS_PER_LAYER
        };
        let pts = [
            cam.project_m(h.x as f32 - 0.5, h.z as f32 - 0.5, hm, screen_center),
            cam.project_m(h.x as f32 + 0.5, h.z as f32 - 0.5, hm, screen_center),
            cam.project_m(h.x as f32 + 0.5, h.z as f32 + 0.5, hm, screen_center),
            cam.project_m(h.x as f32 - 0.5, h.z as f32 + 0.5, hm, screen_center),
        ];
        for i in 0..4 {
            draw_line(pts[i].x, pts[i].y, pts[(i + 1) % 4].x, pts[(i + 1) % 4].y, 2.0, hex_color(0xffb000));
        }
    }
    if let Some(s) = selected {
        if let Some(b) = world.building_at(s) {
            let ground = terrain_height(world.seed, b.x + b.w as i32 / 2, b.z + b.d as i32 / 2) as f32;
            let top_m = b.y as f32 * METERS_PER_LAYER + ground + METERS_PER_LAYER;
            let corners = [
                cam.project_m(b.x as f32, b.z as f32, top_m, screen_center),
                cam.project_m((b.x + b.w as i32) as f32, b.z as f32, top_m, screen_center),
                cam.project_m((b.x + b.w as i32) as f32, (b.z + b.d as i32) as f32, top_m, screen_center),
                cam.project_m(b.x as f32, (b.z + b.d as i32) as f32, top_m, screen_center),
            ];
            for p in corners {
                draw_line(p.x - 6.0, p.y, p.x + 6.0, p.y, 2.0, hex_color(0xffb000));
                draw_line(p.x, p.y - 6.0, p.x, p.y + 6.0, 2.0, hex_color(0xffb000));
            }
        }
    }
    if let Some((def_id, pos, rot, valid)) = preview {
        if let Some(def) = defs.buildings.get(def_id) {
            let (w, d) = if rot % 2 == 0 { (def.w, def.d) } else { (def.d, def.w) };
            let col = if valid { hex_color(0x5fd3a6) } else { hex_color(0xb33a2b) };
            let pm = if pos.y == 0 {
                terrain_height(world.seed, pos.x, pos.z) as f32
            } else {
                pos.y as f32 * METERS_PER_LAYER
            };
            for dx in 0..w as i32 {
                for dz in 0..d as i32 {
                    let pts = [
                        cam.project_m(pos.x as f32 + dx as f32 - 0.5, pos.z as f32 + dz as f32 - 0.5, pm, screen_center),
                        cam.project_m(pos.x as f32 + dx as f32 + 0.5, pos.z as f32 + dz as f32 - 0.5, pm, screen_center),
                        cam.project_m(pos.x as f32 + dx as f32 + 0.5, pos.z as f32 + dz as f32 + 0.5, pm, screen_center),
                        cam.project_m(pos.x as f32 + dx as f32 - 0.5, pos.z as f32 + dz as f32 + 0.5, pm, screen_center),
                    ];
                    quad(pts[0], pts[1], pts[2], pts[3], with_alpha(col, 0.35));
                    for i in 0..4 {
                        draw_line(pts[i].x, pts[i].y, pts[(i + 1) % 4].x, pts[(i + 1) % 4].y, 1.5, col);
                    }
                }
            }
        }
    }
}

/// 邻格的可视高度：水格取下沉后的水位，陆地取地形高度。
fn neighbor_surface(
    seed: u64,
    cache: &std::collections::HashMap<(i32, i32), crate::types::TerrainCell>,
    x: i32,
    z: i32,
) -> f32 {
    let h = terrain_height(seed, x, z) as f32;
    if terrain_at(seed, cache, x, z).kind == crate::types::TerrainKind::Water {
        h - 0.35
    } else {
        h
    }
}

fn screen_max_x() -> f32 {
    screen_width()
}
fn screen_max_y() -> f32 {
    screen_height()
}
