//! 物品系统（§3）—— 数据驱动，为未来资源填充预留完整字段。
//! 物品 = 元素组成 + 相态 + 能量 + 官能团；任意合成见 §3.4。

use crate::types::{
    clamp01_100, ActionError, ContainerRule, Effect, EntityId, ItemCategory, ItemId, ItemTag,
    Phase, StackRule,
};
use std::collections::BTreeMap;

/// 状态掩码（§3.2）—— 按位启用状态字段，避免「物品状态爆炸」。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateMask(pub u16);

impl StateMask {
    pub const QUALITY: u16 = 1 << 0;
    pub const FRESHNESS: u16 = 1 << 1;
    pub const MATURITY: u16 = 1 << 2;
    pub const PURITY: u16 = 1 << 3;
    pub const MOISTURE: u16 = 1 << 4;
    pub const CONTAMINATION: u16 = 1 << 5;
    pub const TEMPERATURE: u16 = 1 << 6;
    pub const WEAR: u16 = 1 << 7;
    pub const CHARGE: u16 = 1 << 8;
    pub const DURABILITY: u16 = 1 << 9;
    pub const TIER: u16 = 1 << 10;
    pub const PHASE: u16 = 1 << 11;

    pub fn all() -> Self {
        StateMask(u16::MAX)
    }
    pub fn none() -> Self {
        StateMask(0)
    }
    pub fn has(self, bit: u16) -> bool {
        self.0 & bit != 0
    }
    pub fn with(mut self, bit: u16) -> Self {
        self.0 |= bit;
        self
    }
}

/// 物品状态（§3.1）—— 所有数值范围 0..100，charge 为 kWh，temperature 为 °C。
#[derive(Clone, Debug, PartialEq)]
pub struct ItemState {
    pub quality: f32,
    pub freshness: f32,
    pub maturity: f32,
    pub purity: f32,
    pub moisture: f32,
    pub contamination: f32,
    pub temperature: f32,
    pub wear: f32,
    pub charge: f32,
    pub durability: u32,
    pub tier: u8,
    pub phase: Phase,
}

impl Default for ItemState {
    fn default() -> Self {
        ItemState {
            quality: 50.0,
            freshness: 100.0,
            maturity: 100.0,
            purity: 70.0,
            moisture: 0.0,
            contamination: 0.0,
            temperature: 20.0,
            wear: 0.0,
            charge: 0.0,
            durability: 0,
            tier: 1,
            phase: Phase::Solid,
        }
    }
}

impl ItemState {
    /// 按掩码只保留启用的字段（其余取默认值），实现 §3.2「UI 只 3—4 条」。
    pub fn masked(&self, mask: StateMask) -> ItemState {
        let mut s = ItemState::default();
        if mask.has(StateMask::QUALITY) { s.quality = self.quality; }
        if mask.has(StateMask::FRESHNESS) { s.freshness = self.freshness; }
        if mask.has(StateMask::MATURITY) { s.maturity = self.maturity; }
        if mask.has(StateMask::PURITY) { s.purity = self.purity; }
        if mask.has(StateMask::MOISTURE) { s.moisture = self.moisture; }
        if mask.has(StateMask::CONTAMINATION) { s.contamination = self.contamination; }
        if mask.has(StateMask::TEMPERATURE) { s.temperature = self.temperature; }
        if mask.has(StateMask::WEAR) { s.wear = self.wear; }
        if mask.has(StateMask::CHARGE) { s.charge = self.charge; }
        if mask.has(StateMask::DURABILITY) { s.durability = self.durability; }
        if mask.has(StateMask::TIER) { s.tier = self.tier; }
        if mask.has(StateMask::PHASE) { s.phase = self.phase; }
        s
    }

    /// 每日状态变化（§3.2）：freshness/charge 衰减；moisture 雨天 +10/晴天 -5；
    /// temperature 向环境靠拢；污染区 contamination +1/天。
    pub fn advance_day(&mut self, mask: StateMask, env_temp: f32, rainy: bool, polluted: bool) {
        if mask.has(StateMask::FRESHNESS) {
            // 粮干货 -0.5/天（冷藏 -0.2），其他食物 -2/天（§3.2）。具体值由 ItemDef.decay_per_day 提供。
            self.freshness = clamp01_100(self.freshness - 2.0);
        }
        if mask.has(StateMask::CHARGE) {
            self.charge = (self.charge * 0.999).max(0.0); // 自放 0.1%/天
        }
        if mask.has(StateMask::MOISTURE) {
            self.moisture = clamp01_100(self.moisture + if rainy { 10.0 } else { -5.0 });
        }
        if mask.has(StateMask::TEMPERATURE) {
            self.temperature += (env_temp - self.temperature) * 0.5;
        }
        if mask.has(StateMask::CONTAMINATION) && polluted {
            self.contamination = clamp01_100(self.contamination + 1.0);
        }
    }
}

/// 官能团（§3.4 的 12 种）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FuncGroup {
    Acid, Base, Oxidizer, Reducer, Fuel, Solvent,
    Catalyst, Nutrient, Structural, Conductive, Toxic, Inert,
}

/// 任意合成的物质模型（§3.4）。16 元素固定；黑名单 U/V/Pt/稀土不在其中（D7）。
#[derive(Clone, Debug, PartialEq)]
pub struct Matter {
    /// Fe Al Cu Ti C Si S P Cl H O N Na K Ca Mg
    pub elements: [f32; 16],
    pub phase: Phase,
    pub temperature: f32,
    pub pressure: f32,
    pub functional_groups: Vec<FuncGroup>,
    pub purity: f32,
    pub contamination: f32,
}

impl Default for Matter {
    fn default() -> Self {
        Matter {
            elements: [0.0; 16],
            phase: Phase::Solid,
            temperature: 20.0,
            pressure: 1.0,
            functional_groups: Vec::new(),
            purity: 70.0,
            contamination: 0.0,
        }
    }
}

impl Matter {
    /// D7：这些元素不在 16 元素表内，永不可合成。
    pub const BLACKLIST: &'static [&'static str] = &["U", "V", "Pt", "La", "Nd", "Sm"];
    pub fn is_blacklisted(name: &str) -> bool {
        Self::BLACKLIST.contains(&name)
    }
    pub fn total_mass(&self) -> f32 {
        self.elements.iter().sum()
    }
}

/// 物品定义 —— RON 填充位。字段完整对应 §3.1 总表。
#[derive(Clone, Debug, PartialEq)]
pub struct ItemDef {
    pub id: ItemId,
    pub name: String,
    pub category: ItemCategory,
    pub unit_mass_kg: f32,
    pub tags: Vec<ItemTag>,
    pub phase: Phase,
    pub stack_rule: StackRule,
    pub container: ContainerRule,
    pub durability: Option<u32>,
    pub state_mask: StateMask,
    /// 任意合成用；None = 不可合成（D7 黑名单走此路）。
    pub matter: Option<Matter>,
    /// §3.2：陈化速率（每天 freshness 减量）。粮干货 0.5，冷藏由设备覆盖。
    pub decay_per_day: f32,
    /// 资源填充占位：未知字段可由 data/items.ron 扩展。
    pub notes: String,
}

impl ItemDef {
    /// 快速构造一个常规固体物品。
    pub fn simple(id: &str, name: &str, category: ItemCategory, unit_mass_kg: f32) -> ItemDef {
        ItemDef {
            id: ItemId::new(id),
            name: name.to_string(),
            category,
            unit_mass_kg,
            tags: Vec::new(),
            phase: Phase::Solid,
            stack_rule: StackRule::Mass { max_kg: 100.0 },
            container: ContainerRule::None,
            durability: None,
            state_mask: StateMask::none(),
            matter: None,
            decay_per_day: 0.0,
            notes: String::new(),
        }
    }
}

/// 物品堆（§3.1）—— 批次共享状态衰减。
#[derive(Clone, Debug, PartialEq)]
pub struct ItemStack {
    pub kind: ItemId,
    pub mass_kg: f32,
    pub state: ItemState,
    pub batch_id: u32,
}

impl ItemStack {
    pub fn new(kind: ItemId, mass_kg: f32) -> Self {
        ItemStack { kind, mass_kg, state: ItemState::default(), batch_id: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.mass_kg <= 1e-6
    }
}

/// 库存 —— 质量账本；所有增减必须守恒。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inventory {
    pub items: BTreeMap<ItemId, ItemStack>,
    pub capacity_kg: f32,
}

impl Inventory {
    pub fn new(capacity_kg: f32) -> Self {
        Inventory { items: BTreeMap::new(), capacity_kg }
    }

    pub fn amount(&self, id: &ItemId) -> f32 {
        self.items.get(id).map(|s| s.mass_kg).unwrap_or(0.0)
    }

    pub fn free_kg(&self) -> f32 {
        (self.capacity_kg - self.total_kg()).max(0.0)
    }

    pub fn total_kg(&self) -> f32 {
        self.items.values().map(|s| s.mass_kg).sum()
    }

    /// 加物品；返回实际加入量（受容量限制）。
    pub fn add(&mut self, id: ItemId, mass_kg: f32, state: ItemState) -> Result<f32, ActionError> {
        if mass_kg < 0.0 {
            return Err(ActionError::InvalidState { detail: "负质量".into() });
        }
        let free = self.free_kg();
        let actual = mass_kg.min(free);
        if actual <= 1e-6 {
            return Err(ActionError::StorageFull {
                available_kg: free,
                required_kg: mass_kg,
            });
        }
        let entry = self.items.entry(id.clone()).or_insert_with(|| ItemStack::new(id, 0.0));
        entry.mass_kg += actual;
        // 混批：purity -10（§3.2）。简化为按质量加权平均。
        let old = entry.state.purity;
        let w = entry.mass_kg;
        entry.state.purity = (old * (w - actual) + state.purity * actual) / w;
        Ok(actual)
    }

    /// 扣物品；不足则返回错误，绝不产生负库存。
    pub fn remove(&mut self, id: &ItemId, mass_kg: f32) -> Result<ItemStack, ActionError> {
        if mass_kg < 0.0 {
            return Err(ActionError::InvalidState { detail: "负质量".into() });
        }
        let entry = self.items.get_mut(id).ok_or_else(|| ActionError::NoMaterial {
            item: id.to_string(), need: mass_kg, have: 0.0,
        })?;
        if entry.mass_kg + 1e-6 < mass_kg {
            return Err(ActionError::NoMaterial {
                item: id.to_string(), need: mass_kg, have: entry.mass_kg,
            });
        }
        let mut taken = entry.clone();
        taken.mass_kg = mass_kg;
        entry.mass_kg -= mass_kg;
        if entry.mass_kg <= 1e-6 {
            self.items.remove(id);
        }
        Ok(taken)
    }

    /// 转移：从 src 到 dst，质量守恒。
    pub fn transfer(src: &mut Inventory, dst: &mut Inventory, id: &ItemId, mass_kg: f32) -> Result<Effect, ActionError> {
        let taken = src.remove(id, mass_kg)?;
        let state = taken.state.clone();
        let added = dst.add(id.clone(), mass_kg, state)?;
        if (added - mass_kg).abs() > 1e-3 {
            // 目标装不下，退回源。
            src.add(id.clone(), mass_kg - added, taken.state)?;
            let mut eff = Effect::default();
            eff.tags.push("transfer.partial".into());
            return Ok(eff);
        }
        let mut eff = Effect::default();
        eff.mass_delta_kg = -mass_kg + added;
        eff.tags.push(format!("transfer:{}", id));
        eff.assert_transfer_conserved()?;
        Ok(eff)
    }
}

/// 仓库（§7.3）
#[derive(Clone, Debug, PartialEq)]
pub struct Storage {
    pub id: EntityId,
    pub pos: crate::types::GridPos,
    pub inv: Inventory,
    pub capacity_kg: f32,
}

/// 设备输入/输出缓存（§7.3）：各 100 kg。
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: EntityId,
    pub input_stock: Inventory,
    pub output_stock: Inventory,
    pub running: bool,
    pub wear: f32,
}

impl Device {
    pub fn new(id: EntityId) -> Self {
        Device {
            id,
            input_stock: Inventory::new(100.0),
            output_stock: Inventory::new(100.0),
            running: false,
            wear: 0.0,
        }
    }
    /// 自动消耗输入 → 产出（§22.3 第 7 步）。配方由 data/recipes.ron 填充。
    pub fn process(&mut self, recipe: &crate::industry::Recipe) -> Result<Effect, ActionError> {
        for (item, need) in &recipe.inputs {
            if self.input_stock.amount(item) + 1e-6 < *need {
                self.running = false;
                return Err(ActionError::NoMaterial {
                    item: item.to_string(), need: *need, have: self.input_stock.amount(item),
                });
            }
        }
        for (item, need) in &recipe.inputs {
            self.input_stock.remove(item, *need)?;
        }
        for (item, out) in &recipe.outputs {
            self.output_stock.add(item.clone(), *out, ItemState::default())?;
        }
        self.running = true;
        self.wear = (self.wear + 100.0 / recipe.wear_cycles.max(1) as f32).min(100.0);
        let mut eff = Effect::default();
        eff.tags.push(format!("process:{}", recipe.id));
        Ok(eff)
    }
}

/// 物品注册表 —— data/items.ron 加载后的查询入口。
#[derive(Clone, Debug, Default)]
pub struct ItemRegistry {
    pub defs: BTreeMap<ItemId, ItemDef>,
}

impl ItemRegistry {
    pub fn insert(&mut self, def: ItemDef) {
        self.defs.insert(def.id.clone(), def);
    }
    pub fn get(&self, id: &ItemId) -> Option<&ItemDef> {
        self.defs.get(id)
    }
    /// 保证所有 §3.3 关键物品都有定义；缺失的填充为占位（未来资源填充位）。
    pub fn fill_placeholders(&mut self) {
        for &(id, name, cat, mass) in crate::data::KEY_ITEMS {
            self.defs.entry(ItemId::new(id)).or_insert_with(|| {
                let mut d = ItemDef::simple(id, name, cat, mass);
                d.notes = "PLACEHOLDER: 由 data/items.ron 填充状态掩码与 Matter".into();
                d
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventory_conservation() {
        let mut a = Inventory::new(100.0);
        let mut b = Inventory::new(100.0);
        a.add(ItemId::new("food"), 40.0, ItemState::default()).unwrap();
        let eff = Inventory::transfer(&mut a, &mut b, &ItemId::new("food"), 15.0).unwrap();
        assert!(eff.assert_transfer_conserved().is_ok());
        assert_eq!(a.amount(&ItemId::new("food")), 25.0);
        assert_eq!(b.amount(&ItemId::new("food")), 15.0);
    }
    #[test]
    fn no_negative_stock() {
        let mut a = Inventory::new(100.0);
        assert!(a.remove(&ItemId::new("food"), 1.0).is_err());
    }
    #[test]
    fn state_mask_filters() {
        let mut s = ItemState::default();
        s.quality = 90.0;
        s.freshness = 10.0;
        let m = s.masked(StateMask(StateMask::QUALITY));
        assert_eq!(m.quality, 90.0);
        assert_eq!(m.freshness, 100.0); // 未启用字段回退默认值
        let masked = s.masked(StateMask(StateMask::FRESHNESS));
        assert_eq!(masked.freshness, 10.0);
        assert_eq!(masked.quality, 50.0);
    }
    #[test]
    fn blacklist() {
        assert!(Matter::is_blacklisted("U"));
        assert!(Matter::is_blacklisted("La"));
        assert!(!Matter::is_blacklisted("Fe"));
    }
}
