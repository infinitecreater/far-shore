//! 建筑实例、占地校验与着陆舱拆解表（v5.2 §14.1—§14.2 / §14.8）。

use crate::data::{BuildingDef, Defs};
use crate::types::{ActionError, EntityId, GridPos};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MIN_LAYER: i16 = -3;
pub const MAX_LAYER: i16 = 8;
/// 仅防止坐标溢出/浮点失真，实际地图无限延展。
pub const WORLD_LIMIT: i32 = 1_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildingInstance {
    pub id: EntityId,
    pub def_id: String,
    pub x: i32,
    pub z: i32,
    pub y: i16,
    pub w: u32,
    pub d: u32,
}

impl BuildingInstance {
    pub fn new(id: EntityId, def: &BuildingDef, pos: GridPos, rotation: u8) -> Self {
        let (w, d) = if rotation % 2 == 0 {
            (def.w, def.d)
        } else {
            (def.d, def.w)
        };
        Self {
            id,
            def_id: def.id.clone(),
            x: pos.x,
            z: pos.z,
            y: pos.y,
            w,
            d,
        }
    }

    /// 占地左下角为 (x, z)，向 +x / +z 延伸；层高按 def.height（原型统一按 1 层占位）。
    pub fn cells(&self) -> Vec<GridPos> {
        let mut out = Vec::with_capacity((self.w * self.d) as usize);
        for dx in 0..self.w as i32 {
            for dz in 0..self.d as i32 {
                out.push(GridPos::new(self.x + dx, self.y, self.z + dz));
            }
        }
        out
    }

    pub fn contains(&self, x: i32, z: i32, y: i16) -> bool {
        y == self.y
            && x >= self.x
            && x < self.x + self.w as i32
            && z >= self.z
            && z < self.z + self.d as i32
    }

    pub fn center(&self) -> (f32, f32) {
        (
            self.x as f32 + self.w as f32 / 2.0,
            self.z as f32 + self.d as f32 / 2.0,
        )
    }
}

/// 放置前校验：边界、重叠、承重、阶段解锁。写入口只在全部通过后落地。
pub fn validate_placement(
    def: &BuildingDef,
    pos: GridPos,
    rotation: u8,
    stage: u8,
    defs: &Defs,
    occupancy: &HashMap<(i32, i16, i32), EntityId>,
) -> Result<(), ActionError> {
    if def.stage > stage {
        return Err(ActionError::Locked(format!("{}（M{}）", def.name, def.stage)));
    }
    if pos.y < MIN_LAYER || pos.y > MAX_LAYER {
        return Err(ActionError::OutOfBounds);
    }
    let (w, d) = if rotation % 2 == 0 {
        (def.w, def.d)
    } else {
        (def.d, def.w)
    };
    let mut supported = false;
    for dx in 0..w as i32 {
        for dz in 0..d as i32 {
            let x = pos.x + dx;
            let z = pos.z + dz;
            if x.abs() > WORLD_LIMIT || z.abs() > WORLD_LIMIT {
                return Err(ActionError::OutOfBounds);
            }
            let key = (x, pos.y, z);
            if occupancy.contains_key(&key) {
                return Err(ActionError::Occupied);
            }
            if pos.y > 0 && occupancy.contains_key(&(x, pos.y - 1, z)) {
                supported = true;
            }
        }
    }
    if pos.y > 0 && !supported {
        return Err(ActionError::Unsupported);
    }
    if def.id == "field" {
        // 田块必须建在地面上，避免悬空根层。
        if pos.y != 0 {
            return Err(ActionError::Invalid("田块只能建在地面 y=0".into()));
        }
    }
    let _ = defs;
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LanderPart {
    pub id: &'static str,
    pub name: &'static str,
    pub hours: f32,
    pub yields: Vec<(&'static str, f32)>,
    pub note: &'static str,
}

/// 着陆舱拆解表：总计金属 260、纤维 20、塑料 15、玻璃 12、电子件 22（§14.8）。
pub fn lander_parts() -> Vec<LanderPart> {
    vec![
        LanderPart {
            id: "shield",
            name: "外层隔热板",
            hours: 2.0,
            yields: vec![("metal", 40.0), ("fiber", 20.0)],
            note: "无代价",
        },
        LanderPart {
            id: "service",
            name: "服务舱结构",
            hours: 6.0,
            yields: vec![("metal", 80.0), ("plastic", 15.0)],
            note: "失去备件存储",
        },
        LanderPart {
            id: "habitat",
            name: "居住模块",
            hours: 12.0,
            yields: vec![("metal", 90.0), ("glass", 8.0), ("electronics_l1", 6.0)],
            note: "失去保温，夜晚 -1°C/h",
        },
        LanderPart {
            id: "spare_blanket",
            name: "太阳能毯备用",
            hours: 1.0,
            yields: vec![("electronics_l1", 4.0), ("metal", 5.0)],
            note: "少 1 块备用毯",
        },
        LanderPart {
            id: "legs",
            name: "着陆支架",
            hours: 3.0,
            yields: vec![("metal", 30.0)],
            note: "无法再移动",
        },
        LanderPart {
            id: "control",
            name: "控制系统",
            hours: 8.0,
            yields: vec![("electronics_l1", 10.0), ("metal", 10.0)],
            note: "失去自动驾驶/通信中继",
        },
        LanderPart {
            id: "cooler",
            name: "冷藏箱",
            hours: 2.0,
            yields: vec![("glass", 4.0), ("electronics_l1", 2.0), ("metal", 5.0)],
            note: "菌种/胚胎失活（原型无菌种）",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lander_yields_match_design() {
        let parts = lander_parts();
        let metal: f32 = parts.iter().flat_map(|p| p.yields.iter()).filter(|(id, _)| *id == "metal").map(|(_, v)| *v).sum();
        assert_eq!(metal, 260.0);
        let elec: f32 = parts.iter().flat_map(|p| p.yields.iter()).filter(|(id, _)| *id == "electronics_l1").map(|(_, v)| *v).sum();
        assert_eq!(elec, 22.0);
    }
}
