//! 碰撞检测：玩家体积（半径 + 身高）与建筑、地形、世界边界的相交判定。
//! 坐标约定：格子 (x,z) 的中心在整数坐标，水平占地 [x-0.5, x+0.5]。

use crate::build::{BuildingInstance, WORLD_LIMIT};
use crate::types::{terrain_at, terrain_height, EntityId};
use crate::world::World;

/// 玩家水平半径（格）；1 格 = 1 m，直径约 0.56 m。
pub const PLAYER_RADIUS: f32 = 0.28;
/// 玩家身体高度（米）。
pub const PLAYER_BODY_H: f32 = 1.7;
/// 每层高度（米，§2.4）。
pub const LAYER_M: f32 = 4.0;
/// 可自动跨越的台阶高度（米）。
pub const STEP_HEIGHT: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    Boundary,
    Terrain,
    Building,
    /// 水域：不可涉水通行。
    Water,
}

impl Blocker {
    pub fn label(self) -> &'static str {
        match self {
            Blocker::Boundary => "世界边界",
            Blocker::Terrain => "地形陡坎",
            Blocker::Building => "建筑体积",
            Blocker::Water => "水域",
        }
    }
}

#[inline]
fn overlaps1(a0: f32, a1: f32, b0: f32, b1: f32) -> bool {
    a0 < b1 && b0 < a1
}

pub fn player_aabb(x: f32, z: f32, r: f32) -> (f32, f32, f32, f32) {
    (x - r, x + r, z - r, z + r)
}

pub fn building_aabb(b: &BuildingInstance) -> (f32, f32, f32, f32) {
    (
        b.x as f32 - 0.5,
        b.x as f32 + b.w as f32 - 0.5,
        b.z as f32 - 0.5,
        b.z as f32 + b.d as f32 - 0.5,
    )
}

/// 建筑垂直占位（米），底面含地形抬升，与渲染口径一致。
pub fn building_span(seed: u64, b: &BuildingInstance) -> (f32, f32) {
    let ground = terrain_height(seed, b.x + b.w as i32 / 2, b.z + b.d as i32 / 2) as f32;
    let bottom = b.y as f32 * LAYER_M + ground;
    (bottom, bottom + LAYER_M)
}

/// 玩家体积是否与指定建筑相交（水平 AABB + 垂直区间）。
pub fn overlaps_instance(
    seed: u64,
    b: &BuildingInstance,
    x: f32,
    z: f32,
    feet_m: f32,
    body_h: f32,
) -> bool {
    let (px0, px1, pz0, pz1) = player_aabb(x, z, PLAYER_RADIUS);
    let (bx0, bx1, bz0, bz1) = building_aabb(b);
    if !overlaps1(px0, px1, bx0, bx1) || !overlaps1(pz0, pz1, bz0, bz1) {
        return false;
    }
    let (by0, by1) = building_span(seed, b);
    overlaps1(feet_m, feet_m + body_h, by0, by1)
}

/// 玩家当前是否与任意建筑相交，返回首个建筑 id。
pub fn hits_building(world: &World, x: f32, z: f32, feet_m: f32, body_h: f32) -> Option<EntityId> {
    world
        .buildings
        .iter()
        .find(|b| overlaps_instance(world.seed, b, x, z, feet_m, body_h))
        .map(|b| b.id)
}

/// 判断玩家能否占据该位置。综合世界边界、地形台阶与建筑体积。
pub fn can_stand(
    world: &World,
    x: f32,
    z: f32,
    feet_m: f32,
    body_h: f32,
) -> Result<(), Blocker> {
    // 地图无限延展；仅拦截非有限值与极端坐标，避免浮点/整数转换失真。
    let lim = WORLD_LIMIT as f32 - PLAYER_RADIUS;
    if !x.is_finite() || !z.is_finite() || x < -lim || x > lim || z < -lim || z > lim {
        return Err(Blocker::Boundary);
    }
    let (px0, px1, pz0, pz1) = player_aabb(x, z, PLAYER_RADIUS);
    let gx0 = px0.round() as i32;
    let gx1 = px1.round() as i32;
    let gz0 = pz0.round() as i32;
    let gz1 = pz1.round() as i32;
    // 玩家体积覆盖的每一格地形都不能高过脚底 + 台阶高度，且不能踩进水里。
    for gx in gx0..=gx1 {
        for gz in gz0..=gz1 {
            if terrain_at(world.seed, &world.terrain_cache, gx, gz).kind
                == crate::types::TerrainKind::Water
            {
                return Err(Blocker::Water);
            }
            let h = terrain_height(world.seed, gx, gz) as f32;
            if h > feet_m + STEP_HEIGHT + 1e-4 {
                return Err(Blocker::Terrain);
            }
        }
    }
    if hits_building(world, x, z, feet_m, body_h).is_some() {
        return Err(Blocker::Building);
    }
    Ok(())
}

/// 从上方下降时的支撑高度：玩家体积覆盖的建筑顶面中，不高于当前脚底的最高者。
/// 没有支撑时返回 0；调用方应与地形高度取最大值。
pub fn support_height(world: &World, x: f32, z: f32, feet_m: f32) -> f32 {
    let (px0, px1, pz0, pz1) = player_aabb(x, z, PLAYER_RADIUS);
    let mut support = 0.0_f32;
    for b in &world.buildings {
        let (bx0, bx1, bz0, bz1) = building_aabb(b);
        if !overlaps1(px0, px1, bx0, bx1) || !overlaps1(pz0, pz1, bz0, bz1) {
            continue;
        }
        let (_, top) = building_span(world.seed, b);
        if top <= feet_m + 0.12 && top > support {
            support = top;
        }
    }
    support
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_b() -> BuildingInstance {
        BuildingInstance {
            id: 9,
            def_id: "field".into(),
            x: 5,
            z: 5,
            y: 0,
            w: 4,
            d: 4,
        }
    }

    #[test]
    fn horizontal_volume_blocks_at_edge() {
        let b = sample_b();
        // 建筑 x 范围 [4.5, 8.5]，玩家半径 0.28，故中心 > 4.22 才算相交。
        let (_, roof) = building_span(42, &b);
        assert!(overlaps_instance(42, &b, 4.25, 6.0, 0.0, PLAYER_BODY_H));
        assert!(!overlaps_instance(42, &b, 4.25, 6.0, roof, PLAYER_BODY_H));
        assert!(!overlaps_instance(42, &b, 4.15, 6.0, 0.0, PLAYER_BODY_H));
        assert!(!overlaps_instance(42, &b, 6.0, 3.9, 0.0, PLAYER_BODY_H));
    }

    #[test]
    fn aabb_helpers_match_cell_convention() {
        assert_eq!(building_aabb(&sample_b()), (4.5, 8.5, 4.5, 8.5));
        assert_eq!(player_aabb(0.0, 0.0, 0.25), (-0.25, 0.25, -0.25, 0.25));
    }
}
