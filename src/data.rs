//! 数据驱动定义：启动时解析 RON，改数值无需改代码（v5.2 §22.5 的最小版）。

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub mass: f32,
    pub color: u32,
    /// 扩展点：按类别分组显示物品栏。
    #[allow(dead_code)]
    pub category: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Cost {
    pub id: String,
    pub amount: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BuildingDef {
    pub id: String,
    pub name: String,
    pub w: u32,
    pub d: u32,
    /// 扩展点：立体建筑渲染的层高（当前统一按 LAYER_M 绘制）。
    #[allow(dead_code)]
    pub height: u32,
    pub stage: u8,
    pub color: u32,
    pub power_kw: f32,
    pub output_kwh: f32,
    pub desc: String,
    pub cost: Vec<Cost>,
}

#[derive(Deserialize)]
struct ItemsFile {
    items: Vec<ItemDef>,
}

#[derive(Deserialize)]
struct BuildingsFile {
    buildings: Vec<BuildingDef>,
}

pub struct Defs {
    pub items: HashMap<String, ItemDef>,
    pub buildings: HashMap<String, BuildingDef>,
    pub build_order: Vec<String>,
}

impl Defs {
    pub fn load() -> Result<Self, String> {
        let items: ItemsFile = ron::from_str(include_str!("../data/items.ron"))
            .map_err(|e| format!("items.ron 解析失败: {e}"))?;
        let buildings: BuildingsFile = ron::from_str(include_str!("../data/buildings.ron"))
            .map_err(|e| format!("buildings.ron 解析失败: {e}"))?;
        let build_order = buildings.buildings.iter().map(|b| b.id.clone()).collect();
        let items = items.items.into_iter().map(|i| (i.id.clone(), i)).collect();
        let buildings = buildings
            .buildings
            .into_iter()
            .map(|b| (b.id.clone(), b))
            .collect();
        Ok(Self {
            items,
            buildings,
            build_order,
        })
    }

    pub fn item_name(&self, id: &str) -> String {
        self.items
            .get(id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| id.to_string())
    }
}
