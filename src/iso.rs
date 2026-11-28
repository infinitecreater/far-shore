/* ============================================================
 * FAR SHORE / 2.5D 等距核心（纯 std + Win32 GDI，零外部 crate）
 *
 * 设计文档 v5.2 §14.1 坐标与网格：
 *   GridPos { x: i32, y: i16, z: i32 }，1 格 = 1m，层高 4m，y = -3..8
 * §13.1 资源带梯度：近 0-80 / 中 80-250 / 远 250-800 / 极远 800-3000+
 *
 * 本模块负责：
 *   1. 世界格 <-> 屏幕像素的等距双向投影
 *   2. 确定性、无限的地形生成（无需预先生成整张地图，走到哪算到哪）
 *   3. 等距瓦片 / 立方体建筑的 GDI 绘制原语
 * ============================================================ */
use crate::win32::*;

// ---- 等距几何参数 -----------------------------------------------------------
pub const TW: i32 = 64;      // 菱形瓦片宽
pub const TH: i32 = 32;      // 菱形瓦片高（2:1 标准等距）
pub const LH: i32 = 48;      // 每层像素高度（层高 4m 的视觉比例）

/// 相机：cw = 相机中心所在的格坐标 (x, z)；layer = 当前切层 y；zoom 倍数。
#[derive(Clone, Copy)]
pub struct Camera {
    pub cx: f64,
    pub cz: f64,
    pub layer: i16,
    pub zoom: f64,
}

impl Camera {
    pub fn new() -> Self {
        Camera { cx: 0.0, cz: 0.0, layer: 0, zoom: 1.0 }
    }
}

/// 世界格 → 屏幕像素（相对视口中心 vx, vy）。z 越大越"靠前下"。
#[inline]
pub fn project(gx: i32, gz: i32, gy: i16, cam: &Camera, vx: i32, vy: i32) -> (i32, i32) {
    let z = cam.zoom;
    let dx = (gx as f64 - cam.cx) - (gz as f64 - cam.cz);
    let dy = (gx as f64 - cam.cx) + (gz as f64 - cam.cz);
    let sx = vx as f64 + dx * (TW as f64 / 2.0) * z;
    let sy = vy as f64 + dy * (TH as f64 / 2.0) * z - gy as f64 * LH as f64 * z;
    (sx as i32, sy as i32)
}

/// 浮点世界坐标 → 屏幕像素（动物等连续位置用）。
#[inline]
pub fn project_f(gx: f64, gz: f64, gy: i16, cam: &Camera, vx: i32, vy: i32) -> (i32, i32) {
    let z = cam.zoom;
    let dx = (gx - cam.cx) - (gz - cam.cz);
    let dy = (gx - cam.cx) + (gz - cam.cz);
    let sx = vx as f64 + dx * (TW as f64 / 2.0) * z;
    let sy = vy as f64 + dy * (TH as f64 / 2.0) * z - gy as f64 * LH as f64 * z;
    (sx as i32, sy as i32)
}

/// 屏幕像素 → 世界格（当前层平面 gy）。用于鼠标点选格子。
#[inline]
pub fn unproject(sx: i32, sy: i32, gy: i16, cam: &Camera, vx: i32, vy: i32) -> (i32, i32) {
    let z = cam.zoom;
    let dx = (sx - vx) as f64 / ((TW as f64 / 2.0) * z);
    let dy = ((sy - vy) as f64 + gy as f64 * LH as f64 * z) / ((TH as f64 / 2.0) * z);
    let gx = (dx + dy) / 2.0 + cam.cx;
    let gz = (dy - dx) / 2.0 + cam.cz;
    // 手写四舍五入，避免依赖 CRT 的 round 符号（自制 CRT 桩无此导出）
    let r = |v: f64| -> i32 { if v >= 0.0 { (v + 0.5) as i32 } else { (v - 0.5) as i32 } };
    (r(gx), r(gz))
}

// ---- 确定性噪声与无限地形 ---------------------------------------------------

#[inline]
fn hash2(x: i64, z: i64, seed: u64) -> u64 {
    let mut h = (x as u64).wrapping_mul(0x9E3779B97F4A7C15)
        ^ (z as u64).wrapping_mul(0xC2B2AE3D27D4EB4F)
        ^ seed.wrapping_mul(0x165667B19E3779F9);
    h ^= h >> 30; h = h.wrapping_mul(0xBF58476D1CE4E5B9);
    h ^= h >> 27; h = h.wrapping_mul(0x94D049BB133111EB);
    h ^ (h >> 31)
}

#[inline]
fn rand01(x: i64, z: i64, seed: u64) -> f64 {
    (hash2(x, z, seed) & 0x00FF_FFFF) as f64 / 0x00FF_FFFF as f64
}

/// 双线性插值 value noise。
fn value_noise(x: f64, z: f64, seed: u64) -> f64 {
    let xi = x.floor() as i64;
    let zi = z.floor() as i64;
    let xf = x - xi as f64;
    let zf = z - zi as f64;
    // smoothstep
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = zf * zf * (3.0 - 2.0 * zf);
    let a = rand01(xi, zi, seed);
    let b = rand01(xi + 1, zi, seed);
    let c = rand01(xi, zi + 1, seed);
    let d = rand01(xi + 1, zi + 1, seed);
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    top + (bot - top) * v
}

/// 分形叠加噪声（fBm），用于地形起伏。
fn fbm(x: f64, z: f64, seed: u64) -> f64 {
    let mut v = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    for _ in 0..4 {
        v += value_noise(x * freq, z * freq, seed) * amp;
        freq *= 2.0;
        amp *= 0.5;
    }
    v / 0.9375
}

/// 供诊断：返回原始 fbm 高度（调试地形阈值用）。
pub fn debug_height(gx: i32, gz: i32) -> f64 {
    fbm(gx as f64 * 0.012, gz as f64 * 0.012, SEED)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    DeepWater, Water, Sand, Grass, Forest, Rock, Snow, Ore,
}

impl Terrain {
    pub fn color(self) -> COLORREF {
        match self {
            Terrain::DeepWater => 0x0B_2A_3A,
            Terrain::Water      => 0x12_3D_52,
            Terrain::Sand       => 0x8A_7C_52,
            Terrain::Grass      => 0x2A_4A_34,
            Terrain::Forest     => 0x1E_3A_26,
            Terrain::Rock       => 0x4A_4E_4C,
            Terrain::Snow       => 0xB8_C6_C4,
            Terrain::Ore        => 0x5A_4A_3A,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Terrain::DeepWater => "深水", Terrain::Water => "浅水",
            Terrain::Sand => "沙地", Terrain::Grass => "草地",
            Terrain::Forest => "林地", Terrain::Rock => "岩地",
            Terrain::Snow => "雪原", Terrain::Ore => "矿脉",
        }
    }
}

/// 资源带（§13.1）：决定矿点密度与品位。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Zone { Near, Mid, Far, Extreme }

impl Zone {
    pub fn from_dist(d: f64) -> Self {
        if d < 80.0 { Zone::Near }
        else if d < 250.0 { Zone::Mid }
        else if d < 800.0 { Zone::Far }
        else { Zone::Extreme }
    }
    pub fn label(self) -> &'static str {
        match self { Zone::Near => "近带 0-80", Zone::Mid => "中带 80-250",
                     Zone::Far => "远带 250-800", Zone::Extreme => "极远带 800+" }
    }
}

// ---- 矿种（设计文档 §13.1 资源带梯度 + §3 物品表）--------------------------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OreKind {
    MetalOre, Mineral, Limestone, SilicaSand,       // 近带
    Coal, Sulfur, Phosphate,                        // 中带
    Bauxite, Lithium, Titanium, Chromite, Nickel,   // 远带
    RareEarth, Uranium,                             // 极远带
}

impl OreKind {
    pub fn label(self) -> &'static str {
        match self {
            OreKind::MetalOre => "金属矿", OreKind::Mineral => "矿物",
            OreKind::Limestone => "石灰石", OreKind::SilicaSand => "硅砂",
            OreKind::Coal => "煤", OreKind::Sulfur => "硫磺", OreKind::Phosphate => "磷矿",
            OreKind::Bauxite => "铝土矿", OreKind::Lithium => "锂矿", OreKind::Titanium => "钛铁矿",
            OreKind::Chromite => "铬矿", OreKind::Nickel => "镍矿",
            OreKind::RareEarth => "稀土", OreKind::Uranium => "铀矿",
        }
    }
    /// 对应 data.rs 的物品 id（采矿入 cargo 用）。
    pub fn item_id(self) -> &'static str {
        match self {
            OreKind::MetalOre => "metal_ore", OreKind::Mineral => "mineral",
            OreKind::Limestone => "limestone", OreKind::SilicaSand => "silica_sand",
            OreKind::Coal => "coal", OreKind::Sulfur => "sulfur", OreKind::Phosphate => "phosphate",
            OreKind::Bauxite => "bauxite", OreKind::Lithium => "lithium_ore",
            OreKind::Titanium => "ilmenite", OreKind::Chromite => "chromite",
            OreKind::Nickel => "nickel_ore", OreKind::RareEarth => "rare_earth",
            OreKind::Uranium => "uranium_ore",
        }
    }
    pub fn color(self) -> COLORREF {
        match self {
            OreKind::MetalOre => 0x9A_8C_6A, OreKind::Mineral => 0x6A_8C_9A,
            OreKind::Limestone => 0xB0_AE_9E, OreKind::SilicaSand => 0xC2_B8_8A,
            OreKind::Coal => 0x3A_3A_3E, OreKind::Sulfur => 0xC8_B4_3A,
            OreKind::Phosphate => 0x7A_9A_5A, OreKind::Bauxite => 0x9A_6A_4A,
            OreKind::Lithium => 0xB8_A8_C8, OreKind::Titanium => 0x8A_9A_A8,
            OreKind::Chromite => 0x6A_7A_5A, OreKind::Nickel => 0x7A_A8_8A,
            OreKind::RareEarth => 0xC8_7A_B8, OreKind::Uranium => 0x4A_C8_5A,
        }
    }
    /// 按资源带确定性挑选矿种（§13.1：近带低品位常见矿，远带稀有矿）。
    pub fn pick(zone: Zone, gx: i32, gz: i32) -> OreKind {
        let r = rand01(gx as i64, gz as i64, SEED ^ 0x5EED_5EED);
        match zone {
            Zone::Near => {
                if r < 0.35 { OreKind::MetalOre } else if r < 0.60 { OreKind::Mineral }
                else if r < 0.80 { OreKind::Limestone } else { OreKind::SilicaSand }
            }
            Zone::Mid => {
                if r < 0.30 { OreKind::MetalOre } else if r < 0.50 { OreKind::Mineral }
                else if r < 0.65 { OreKind::Coal } else if r < 0.80 { OreKind::Sulfur }
                else { OreKind::Phosphate }
            }
            Zone::Far => {
                if r < 0.25 { OreKind::MetalOre } else if r < 0.40 { OreKind::Mineral }
                else if r < 0.52 { OreKind::Bauxite } else if r < 0.62 { OreKind::Lithium }
                else if r < 0.74 { OreKind::Titanium } else if r < 0.87 { OreKind::Chromite }
                else { OreKind::Nickel }
            }
            Zone::Extreme => {
                if r < 0.40 { OreKind::MetalOre } else if r < 0.65 { OreKind::RareEarth }
                else { OreKind::Uranium }
            }
        }
    }
}

/// 单个格子的静态信息（即时计算，无需存储整张地图 → 无限）。
#[derive(Clone, Copy)]
pub struct TileInfo {
    pub terrain: Terrain,
    pub height: i8,       // 地表所在层 y
    pub zone: Zone,
    pub ore_grade: u8,    // 0 = 非矿，1-5 品位等级（兼容旧绘制）
    pub ore_kind: Option<OreKind>, // 矿种
    pub ore_pct: u8,      // 品位百分比（Fe 45-72%，§13.1）
    pub ore_reserve: f32, // 该矿点初始储量 kg（运行时可被开采消耗）
}

const SEED: u64 = 0x4641_5253_484F_5245; // "FARSHORE"

/// 查询任意格（无限地图核心：纯函数，坐标任意大都可以）。
pub fn tile_at(gx: i32, gz: i32) -> TileInfo {
    let h0 = fbm(gx as f64 * 0.012, gz as f64 * 0.012, SEED);
    // 出生地隆起：以原点为中心的平滑陆地台地（半径 ~14 格），保证开局是陆地、有动物。
    // 用多项式衰减替代 exp，避免依赖自制 CRT 未导出的数学符号。
    let bd = ((gx as f64).powi(2) + (gz as f64).powi(2)).sqrt();
    let bump = if bd < 16.0 { 0.26 * (1.0 - bd / 16.0) } else { 0.0 };
    let h = h0 + bump;
    let detail = value_noise(gx as f64 * 0.09, gz as f64 * 0.09, SEED ^ 0x1234);
    let dist = bd;
    let zone = Zone::from_dist(dist);

    // 阈值按 fbm 真实分位数校准（min .18 / p25 .31 / p50 .40 / p75 .49 / max .72）。
    let terrain = if h < 0.26 { Terrain::DeepWater }
        else if h < 0.32 { Terrain::Water }
        else if h < 0.37 { Terrain::Sand }
        else if h < 0.55 { if detail > 0.62 { Terrain::Forest } else { Terrain::Grass } }
        else if h < 0.63 { Terrain::Rock }
        else { Terrain::Snow };

    let height = if terrain == Terrain::DeepWater { -1 }
        else if terrain == Terrain::Water { 0 }
        else { ((h - 0.32) * 10.0).clamp(0.0, 3.0) as i8 };

    // 矿点：地表非水，且 hash 命中，密度随资源带提升。
    let ore_chance = match zone { Zone::Near => 0.06, Zone::Mid => 0.10,
                                  Zone::Far => 0.15, Zone::Extreme => 0.22 };
    let can_ore = matches!(terrain, Terrain::Rock | Terrain::Grass | Terrain::Forest | Terrain::Snow);
    let hit = rand01(gx as i64, gz as i64, SEED ^ 0xABCDEF) < ore_chance;
    let (ore_grade, ore_kind, ore_pct, ore_reserve) = if can_ore && hit {
        let kind = OreKind::pick(zone, gx, gz);
        let base = match zone { Zone::Near => 1, Zone::Mid => 2, Zone::Far => 3, Zone::Extreme => 4 };
        // 品位百分比：近带 Fe 45-50% → 极远带 68-72%（§13.1）
        let pct: u8 = match zone {
            Zone::Near => 45 + (rand01(gx as i64, gz as i64, SEED ^ 0x31) * 6.0) as u8,
            Zone::Mid  => 55 + (rand01(gx as i64, gz as i64, SEED ^ 0x32) * 6.0) as u8,
            Zone::Far  => 62 + (rand01(gx as i64, gz as i64, SEED ^ 0x33) * 7.0) as u8,
            Zone::Extreme => 68 + (rand01(gx as i64, gz as i64, SEED ^ 0x34) * 5.0) as u8,
        };
        // 储量：金属近带 60-70 → 极远 300-500（§13.1），矿物约为金属 2/3
        let metal_base: f32 = match zone {
            Zone::Near => 65.0, Zone::Mid => 90.0, Zone::Far => 175.0, Zone::Extreme => 400.0,
        };
        let jitter = (1.0 + (rand01(gx as i64, gz as i64, SEED ^ 0x77) - 0.5) * 0.3) as f32;
        let reserve = if matches!(kind, OreKind::MetalOre) { metal_base }
                      else { metal_base * 0.65 } * jitter;
        (base + (rand01(gx as i64, gz as i64, SEED ^ 0x42) * 2.0) as u8,
         Some(kind), pct, reserve)
    } else { (0, None, 0, 0.0) };

    TileInfo { terrain, height, zone, ore_grade, ore_kind, ore_pct, ore_reserve }
}

/// 开矿消耗：返回该矿点新的剩余储量（不会低于 0）。矿点储量存在客户端运行时 BTreeMap 中，
/// 这里给出一次性采出量：每单位 30s / 5 kg（§20 mine 动作简化）。
pub fn mine_yield(reserve: f32, grade_pct: u8) -> (f32, f32) {
    let take = 5.0_f32.min(reserve);
    // 金属矿按品位折算纯金属提示，矿物原样；返回（采出原矿 kg，剩余储量 kg）
    let _ = grade_pct;
    (take, reserve - take)
}

// ---- GDI 绘制原语 -----------------------------------------------------------

#[inline]
fn mid(a: i32, b: i32) -> i32 { (a + b) / 2 }

fn shade(c: COLORREF, f: f64) -> COLORREF {
    let r = (((c & 0xFF) as f64) * f).clamp(0.0, 255.0) as u32;
    let g = ((((c >> 8) & 0xFF) as f64) * f).clamp(0.0, 255.0) as u32;
    let b = ((((c >> 16) & 0xFF) as f64) * f).clamp(0.0, 255.0) as u32;
    r | (g << 8) | (b << 16)
}

/// 画一个菱形瓦片顶面 + 可选左侧厚度（伪 3D 地块）。
pub unsafe fn draw_tile(hdc: HDC, gx: i32, gz: i32, gy: i16, cam: &Camera,
                        vx: i32, vy: i32, top: COLORREF, thickness: i32, outline: bool) {
    let (cx, cy) = project(gx, gz, gy, cam, vx, vy);
    let hw = ((TW as f64 / 2.0) * cam.zoom) as i32;
    let hh = ((TH as f64 / 2.0) * cam.zoom) as i32;
    let th = (thickness as f64 * cam.zoom) as i32;

    // 左右两个侧面（用暗色），营造地块厚度
    if th > 0 {
        let left = [POINT { x: cx - hw, y: cy }, POINT { x: cx, y: cy + hh },
                    POINT { x: cx, y: cy + hh + th }, POINT { x: cx - hw, y: cy + th }];
        let right = [POINT { x: cx, y: cy + hh }, POINT { x: cx + hw, y: cy },
                     POINT { x: cx + hw, y: cy + th }, POINT { x: cx, y: cy + hh + th }];
        let bl = CreateSolidBrush(shade(top, 0.62));
        let br = CreateSolidBrush(shade(top, 0.78));
        let old = SelectObject(hdc, bl as HGDIOBJ);
        Polygon(hdc, left.as_ptr(), 4);
        SelectObject(hdc, br as HGDIOBJ);
        Polygon(hdc, right.as_ptr(), 4);
        SelectObject(hdc, old);
        DeleteObject(bl as HGDIOBJ);
        DeleteObject(br as HGDIOBJ);
    }

    let pts = [POINT { x: cx, y: cy - hh }, POINT { x: cx + hw, y: cy },
               POINT { x: cx, y: cy + hh }, POINT { x: cx - hw, y: cy }];
    let br = CreateSolidBrush(top);
    let old = SelectObject(hdc, br as HGDIOBJ);
    Polygon(hdc, pts.as_ptr(), 4);
    SelectObject(hdc, old);
    DeleteObject(br as HGDIOBJ);

    if outline {
        let pen = CreatePen(0, 1, shade(top, 1.25));
        let oldp = SelectObject(hdc, pen as HGDIOBJ);
        MoveToEx(hdc, cx, cy - hh, core::ptr::null_mut());
        LineTo(hdc, cx + hw, cy); LineTo(hdc, cx, cy + hh);
        LineTo(hdc, cx - hw, cy); LineTo(hdc, cx, cy - hh);
        SelectObject(hdc, oldp);
        DeleteObject(pen as HGDIOBJ);
    }
}

/// 画一个立方体建筑（顶 + 两侧）。base_y 为底面所在层。
pub unsafe fn draw_cube(hdc: HDC, gx: i32, gz: i32, base_y: i16, h_levels: i32,
                        cam: &Camera, vx: i32, vy: i32, color: COLORREF, highlight: bool) {
    let (cx, cy_base) = project(gx, gz, base_y, cam, vx, vy);
    let (_, cy_top) = project(gx, gz, (base_y + h_levels as i16).saturating_sub(0), cam, vx, vy);
    let hw = ((TW as f64 / 2.0) * cam.zoom * 0.86) as i32;
    let hh = ((TH as f64 / 2.0) * cam.zoom * 0.86) as i32;
    let ct = if highlight { shade(color, 1.3) } else { color };
    let c = (cx, cy_top);

    // 侧面（下探到 cy_base）
    let bottom = cy_base;
    let top_l = [POINT { x: c.0 - hw, y: c.1 }, POINT { x: c.0, y: c.1 + hh },
                 POINT { x: c.0, y: bottom + hh }, POINT { x: c.0 - hw, y: bottom }];
    let top_r = [POINT { x: c.0, y: c.1 + hh }, POINT { x: c.0 + hw, y: c.1 },
                 POINT { x: c.0 + hw, y: bottom }, POINT { x: c.0, y: bottom + hh }];
    let bl = CreateSolidBrush(shade(ct, 0.55));
    let br = CreateSolidBrush(shade(ct, 0.72));
    let old = SelectObject(hdc, bl as HGDIOBJ);
    Polygon(hdc, top_l.as_ptr(), 4);
    SelectObject(hdc, br as HGDIOBJ);
    Polygon(hdc, top_r.as_ptr(), 4);
    SelectObject(hdc, old);
    DeleteObject(bl as HGDIOBJ); DeleteObject(br as HGDIOBJ);

    // 顶面
    let pts = [POINT { x: c.0, y: c.1 - hh }, POINT { x: c.0 + hw, y: c.1 },
               POINT { x: c.0, y: c.1 + hh }, POINT { x: c.0 - hw, y: c.1 }];
    let b = CreateSolidBrush(ct);
    let old = SelectObject(hdc, b as HGDIOBJ);
    Polygon(hdc, pts.as_ptr(), 4);
    SelectObject(hdc, old);
    DeleteObject(b as HGDIOBJ);

    if highlight {
        let pen = CreatePen(0, 2, 0x52_D1_A8);
        let oldp = SelectObject(hdc, pen as HGDIOBJ);
        MoveToEx(hdc, c.0, c.1 - hh, core::ptr::null_mut());
        LineTo(hdc, c.0 + hw, c.1); LineTo(hdc, c.0, c.1 + hh);
        LineTo(hdc, c.0 - hw, c.1); LineTo(hdc, c.0, c.1 - hh);
        SelectObject(hdc, oldp); DeleteObject(pen as HGDIOBJ);
    }
}
