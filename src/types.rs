//! 基础类型：网格坐标、确定性随机、地形方块。
//! 数值口径来自设计文档 v5.2 §2.4 / §13.1。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type EntityId = u32;

/// 所有写操作失败的统一错误。Command 执行失败时不产生任何副作用。
#[derive(Clone, Debug, PartialEq)]
pub enum ActionError {
    NotFound(String),
    NoSpace,
    Insufficient { id: String, have: f32, need: f32 },
    Occupied,
    Unsupported,
    OutOfBounds,
    Locked(String),
    Invalid(String),
    NoPower,
}

impl std::fmt::Display for ActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ActionError::NotFound(s) => write!(f, "找不到: {s}"),
            ActionError::NoSpace => write!(f, "库存/容量不足"),
            ActionError::Insufficient { id, have, need } => {
                write!(f, "{id} 不足：{have:.1}/{need:.1}")
            }
            ActionError::Occupied => write!(f, "目标格已被占用"),
            ActionError::Unsupported => write!(f, "缺少下层支撑"),
            ActionError::OutOfBounds => write!(f, "超出可建造范围"),
            ActionError::Locked(s) => write!(f, "阶段未解锁: {s}"),
            ActionError::Invalid(s) => write!(f, "无效操作: {s}"),
            ActionError::NoPower => write!(f, "电力不足"),
        }
    }
}

/// 1 格 = 1 m，层高 4 m，y=-3..8。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GridPos {
    pub x: i32,
    pub y: i16,
    pub z: i32,
}

impl GridPos {
    pub fn new(x: i32, y: i16, z: i32) -> Self {
        Self { x, y, z }
    }
    /// 扩展点：忽略楼层的平面键，用于寻路/地表查询。
    #[allow(dead_code)]
    pub fn cell_key(&self) -> (i32, i32) {
        (self.x, self.z)
    }
    pub fn full_key(&self) -> (i32, i16, i32) {
        (self.x, self.y, self.z)
    }
}

/// SplitMix64：用于按 (day, id, action_seq) 生成确定性随机，不用全局 RNG。
pub fn hash64(seed: u64, a: u64, b: u64) -> u64 {
    let mut x = seed
        .wrapping_add(a.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(b.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub fn hash_coord(seed: u64, x: i32, z: i32) -> u64 {
    hash64(seed, (x as i64) as u64, (z as i64) as u64)
}

pub fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TerrainKind {
    Regolith,
    Rock,
    /// 水域：不可通行、不可建造，岸边可用 F 取水。
    Water,
    MetalOre,
    MineralOre,
    Limestone,
    SilicaSand,
    Coal,
}

impl TerrainKind {
    pub fn label(self) -> &'static str {
        match self {
            TerrainKind::Regolith => "风化层",
            TerrainKind::Rock => "裸岩",
            TerrainKind::Water => "水域",
            TerrainKind::MetalOre => "金属矿脉",
            TerrainKind::MineralOre => "矿物矿脉",
            TerrainKind::Limestone => "石灰石矿脉",
            TerrainKind::SilicaSand => "硅砂矿床",
            TerrainKind::Coal => "煤层",
        }
    }
    pub fn item_id(self) -> Option<&'static str> {
        match self {
            TerrainKind::MetalOre => Some("metal_ore"),
            TerrainKind::MineralOre => Some("mineral"),
            TerrainKind::Limestone => Some("limestone"),
            TerrainKind::SilicaSand => Some("silica_sand"),
            TerrainKind::Coal => Some("coal"),
            _ => None,
        }
    }
    pub fn color(self) -> (f32, f32, f32) {
        match self {
            TerrainKind::Regolith => (0.28, 0.25, 0.22),
            TerrainKind::Rock => (0.36, 0.34, 0.31),
            TerrainKind::Water => (0.10, 0.34, 0.46),
            TerrainKind::MetalOre => (0.48, 0.36, 0.30),
            TerrainKind::MineralOre => (0.31, 0.41, 0.48),
            TerrainKind::Limestone => (0.62, 0.60, 0.54),
            TerrainKind::SilicaSand => (0.60, 0.54, 0.38),
            TerrainKind::Coal => (0.19, 0.18, 0.17),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainCell {
    pub kind: TerrainKind,
    /// 剩余可采质量 kg。0 表示已采空（视觉上退化为风化层）。
    pub remaining_kg: f32,
}

/// 近带（0—80 格）固定矿点：3 金属 + 2 矿物 + 2 石灰石 + 2 硅砂（§13.1）。
pub fn near_band_node(seed: u64, x: i32, z: i32) -> Option<TerrainCell> {
    let nodes: &[(i32, i32, TerrainKind, f32)] = &[
        (12, -6, TerrainKind::MetalOre, 70.0),
        (-11, 14, TerrainKind::MetalOre, 64.0),
        (18, 20, TerrainKind::MetalOre, 68.0),
        (8, 12, TerrainKind::MineralOre, 48.0),
        (-15, -8, TerrainKind::MineralOre, 44.0),
        (21, -18, TerrainKind::Limestone, 52.0),
        (-22, 10, TerrainKind::Limestone, 46.0),
        (-6, -20, TerrainKind::SilicaSand, 50.0),
        (24, 4, TerrainKind::SilicaSand, 44.0),
        (30, 12, TerrainKind::Coal, 40.0),
    ];
    for &(nx, nz, kind, amount) in nodes {
        if nx == x && nz == z {
            // 储量随种子微调，但保底口径不变。
            let jitter = (hash_coord(seed, x, z) % 7) as f32 - 3.0;
            return Some(TerrainCell {
                kind,
                remaining_kg: amount + jitter,
            });
        }
    }
    None
}

/// 远带（>80 格）程序化矿脉：按距离带提升品位，保证无限地图处处可采。
/// 与近带固定矿点互不重叠，采空后由 World.terrain_cache 记录。
pub fn far_band_node(seed: u64, x: i32, z: i32) -> Option<TerrainCell> {
    let dist = x.abs().max(z.abs());
    if dist <= 80 {
        return None;
    }
    let h = hash_coord(seed, x, z);
    // 每格约 1/12 概率成矿，避免整片地图都是矿。
    if h % 12 != 0 {
        return None;
    }
    let band = if dist <= 250 { 0 } else if dist <= 800 { 1 } else { 2 };
    let kinds_mid: &[TerrainKind] = &[
        TerrainKind::MetalOre,
        TerrainKind::MineralOre,
        TerrainKind::Limestone,
        TerrainKind::SilicaSand,
        TerrainKind::Coal,
    ];
    let kind = match band {
        0 => kinds_mid[((h >> 8) as usize) % kinds_mid.len()],
        // 远带提高金属/矿物占比。
        _ => {
            let r = (h >> 8) % 10;
            if r < 5 {
                TerrainKind::MetalOre
            } else if r < 8 {
                TerrainKind::MineralOre
            } else {
                kinds_mid[((h >> 16) as usize) % kinds_mid.len()]
            }
        }
    };
    let base = match band {
        0 => 60.0,
        1 => 150.0,
        _ => 300.0,
    };
    let jitter = ((h >> 24) % 60) as f32;
    Some(TerrainCell {
        kind,
        remaining_kg: base + jitter,
    })
}

/// 水域判定：着陆区 12 格内保持干燥（保证出生与建造安全），
/// 外围按种子生成确定性湖泊——用低频噪声阈值成片，越远水域越密。
/// 单个水格高度固定为 0，水面在渲染时略低于地面。
pub fn water_at(seed: u64, x: i32, z: i32) -> bool {
    if x.abs() <= 12 && z.abs() <= 12 {
        return false;
    }
    // 用 6 格步长采样低频噪声，让水域成片而非随机散点。
    let wx = (x as f32 * 0.08).sin() + ((x + z) as f32 * 0.05).cos();
    let wz = (z as f32 * 0.09).cos() + ((x - z) as f32 * 0.04).sin();
    let field = wx + wz;
    // 距离越远越容易成水，近带只保留少量湖泊。
    let dist = x.abs().max(z.abs());
    let threshold = if dist <= 40 { 1.55 } else if dist <= 120 { 1.25 } else { 1.05 };
    if field < threshold {
        return false;
    }
    // 用坐标哈希补充细节，打散过于规则的边界。
    (hash_coord(seed, x, z) % 5) != 0
}

/// 地表高度（米，0..3）。着陆舱周边 5 格平坦，外围按种子平滑起伏；
/// 1 格 = 1 m，层高 4 m（§2.4）。高度不缓存，始终由种子确定性生成。
pub fn terrain_height(seed: u64, x: i32, z: i32) -> i32 {
    // 水面固定为 0 米，岸边与陆地自然形成高差。
    if water_at(seed, x, z) && near_band_node(seed, x, z).is_none() && far_band_node(seed, x, z).is_none() {
        return 0;
    }
    let edge = (x.abs() - 5).max(z.abs() - 5);
    if edge <= 0 {
        return 0;
    }
    // 距基地越远起伏越明显，避免平坦区边缘出现陡崖。
    let t = (edge as f32 / 8.0).clamp(0.0, 1.0);
    let fx = x as f32;
    let fz = z as f32;
    let wave = (fx * 0.31).sin() * 1.7
        + (fz * 0.27).cos() * 1.4
        + ((fx + fz) * 0.14).sin() * 1.2
        + 1.3;
    let jitter = ((hash_coord(seed, x, z) % 1000) as f32 / 1000.0 - 0.5) * 0.7;
    (((wave + jitter) * t).round() as i32).clamp(0, 3)
}

/// 地形查询：先查已修改缓存（采空），再查固定矿点，最后按种子生成背景地形。
pub fn terrain_at(seed: u64, cache: &HashMap<(i32, i32), TerrainCell>, x: i32, z: i32) -> TerrainCell {
    if let Some(cell) = cache.get(&(x, z)) {
        return cell.clone();
    }
    if let Some(cell) = near_band_node(seed, x, z) {
        return cell;
    }
    if let Some(cell) = far_band_node(seed, x, z) {
        return cell;
    }
    // 矿脉优先于水域，避免采矿点被水覆盖；其余格子按水位判定。
    if water_at(seed, x, z) {
        return TerrainCell {
            kind: TerrainKind::Water,
            remaining_kg: 0.0,
        };
    }
    let h = hash_coord(seed, x, z);
    let kind = match h % 100 {
        0..=6 => TerrainKind::Rock,
        7..=9 => TerrainKind::SilicaSand,
        _ => TerrainKind::Regolith,
    };
    TerrainCell {
        kind,
        remaining_kg: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_hash() {
        assert_eq!(hash64(7, 3, 9), hash64(7, 3, 9));
        assert_ne!(hash64(7, 3, 9), hash64(8, 3, 9));
    }

    #[test]
    fn near_band_has_expected_ore() {
        let c = terrain_at(42, &HashMap::new(), 12, -6);
        assert_eq!(c.kind, TerrainKind::MetalOre);
        assert!(c.remaining_kg >= 67.0);
    }

    #[test]
    fn far_band_generates_ores_deterministically() {
        let mut count = 0;
        for x in 100..140 {
            for z in -20..20 {
                if let Some(cell) = far_band_node(42, x, z) {
                    assert!(cell.remaining_kg > 0.0);
                    assert_eq!(cell.kind.item_id().is_some(), true);
                    count += 1;
                }
            }
        }
        assert!(count > 0, "远带应能生成矿脉");
        assert_eq!(
            far_band_node(42, 120, 3).map(|c| c.remaining_kg),
            far_band_node(42, 120, 3).map(|c| c.remaining_kg)
        );
        assert!(far_band_node(42, 3, 3).is_none(), "近带不使用程序化矿脉");
    }

    #[test]
    fn water_is_deterministic_and_keeps_base_dry() {
        // 出生与着陆区 12 格内不应有水。
        for x in -12..=12 {
            for z in -12..=12 {
                assert!(!water_at(42, x, z), "着陆区应保持干燥: ({x},{z})");
            }
        }
        // 外围应能生成确定性水域，且同种子两次一致。
        let mut count = 0;
        for x in 20..80 {
            for z in -60..60 {
                if water_at(42, x, z) {
                    count += 1;
                    assert_eq!(water_at(42, x, z), water_at(42, x, z));
                }
            }
        }
        assert!(count > 0, "外围应生成水域");
        // water_at 只依赖坐标与种子。
        assert_eq!(water_at(42, 50, 30), water_at(42, 50, 30));
    }

    #[test]
    fn terrain_at_marks_water_cells() {
        let mut found = false;
        for x in 20..80 {
            for z in -60..60 {
                let ore = near_band_node(42, x, z).is_some() || far_band_node(42, x, z).is_some();
                if water_at(42, x, z) && !ore {
                    let cell = terrain_at(42, &HashMap::new(), x, z);
                    assert_eq!(cell.kind, TerrainKind::Water);
                    assert_eq!(terrain_height(42, x, z), 0, "水面应为 0 米");
                    found = true;
                }
            }
        }
        assert!(found, "应存在水域格");
    }

    #[test]
    fn terrain_height_flat_at_base_and_varied_outside() {
        for x in -5..=5 {
            for z in -5..=5 {
                assert_eq!(terrain_height(42, x, z), 0);
            }
        }
        assert_eq!(terrain_height(42, 12, 9), terrain_height(42, 12, 9));
        let mut distinct = std::collections::BTreeSet::new();
        for x in 8..24 {
            for z in -20..20 {
                distinct.insert(terrain_height(42, x, z));
            }
        }
        assert!(distinct.len() >= 3, "外围应有多种高度: {distinct:?}");
        assert!(distinct.iter().all(|h| (0..=3).contains(h)));
    }
}
