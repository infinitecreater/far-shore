//! 物品/库存与状态维度（v5.2 §3.1—§3.2）。原型只启用 M0 相关状态字段。

use crate::types::{clamp, ActionError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemState {
    pub quality: f32,
    pub freshness: f32,
    pub purity: f32,
    pub moisture: f32,
    pub temperature: f32,
    pub charge: f32,
    pub wear: f32,
}

impl Default for ItemState {
    fn default() -> Self {
        Self {
            quality: 50.0,
            freshness: 100.0,
            purity: 70.0,
            moisture: 10.0,
            temperature: 18.0,
            charge: 0.0,
            wear: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemStack {
    pub kind: String,
    pub mass_kg: f32,
    pub state: ItemState,
    pub batch_id: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Inventory {
    pub items: HashMap<String, ItemStack>,
    pub capacity_kg: f32,
}

impl Inventory {
    pub fn new(capacity_kg: f32) -> Self {
        Self {
            items: HashMap::new(),
            capacity_kg,
        }
    }

    pub fn mass_of(&self, id: &str) -> f32 {
        self.items.get(id).map(|s| s.mass_kg).unwrap_or(0.0)
    }

    pub fn has(&self, id: &str, need: f32) -> bool {
        self.mass_of(id) + 1e-5 >= need
    }

    pub fn total_mass(&self) -> f32 {
        self.items.values().map(|s| s.mass_kg).sum()
    }

    /// 添加物品；超出容量时整批拒绝，保证守恒。
    pub fn add(&mut self, id: &str, mass: f32, batch_id: u32) -> Result<(), ActionError> {
        if mass <= 0.0 {
            return Err(ActionError::Invalid("添加质量必须为正".into()));
        }
        if self.total_mass() + mass > self.capacity_kg + 1e-4 {
            return Err(ActionError::NoSpace);
        }
        match self.items.get_mut(id) {
            Some(stack) => {
                let total = stack.mass_kg + mass;
                // 质量加权平均，保持批次状态可追踪。
                let w = mass / total;
                stack.state.freshness = stack.state.freshness * (1.0 - w) + 100.0 * w;
                stack.state.moisture = stack.state.moisture * (1.0 - w) + 10.0 * w;
                stack.state.quality = stack.state.quality * (1.0 - w) + 50.0 * w;
                stack.mass_kg = total;
            }
            None => {
                self.items.insert(
                    id.to_string(),
                    ItemStack {
                        kind: id.to_string(),
                        mass_kg: mass,
                        state: ItemState::default(),
                        batch_id,
                    },
                );
            }
        }
        Ok(())
    }

    /// 扣除物品；不足时整批拒绝。
    pub fn remove(&mut self, id: &str, mass: f32) -> Result<ItemStack, ActionError> {
        let have = self.mass_of(id);
        if mass < 0.0 {
            return Err(ActionError::Invalid("扣除质量不能为负".into()));
        }
        if have + 1e-5 < mass {
            return Err(ActionError::Insufficient {
                id: id.to_string(),
                have,
                need: mass,
            });
        }
        let stack = self.items.get_mut(id).unwrap();
        let taken = stack.clone();
        if (stack.mass_kg - mass).abs() < 1e-4 {
            self.items.remove(id);
        } else {
            stack.mass_kg -= mass;
        }
        Ok(taken)
    }

    /// 每日状态衰减：粮按干货 -0.5/天（冷藏 -0.2），其他新鲜物品 -2（冷藏 -0.5）。
    pub fn decay_day(&mut self, rainy: bool, cold_storage: bool) {
        for stack in self.items.values_mut() {
            let dry_grain = stack.kind == "food" || stack.kind == "seed_bean" || stack.kind == "feed";
            let decay = if dry_grain {
                if cold_storage { 0.2 } else { 0.5 }
            } else if cold_storage {
                0.5
            } else {
                2.0
            };
            stack.state.freshness = clamp(stack.state.freshness - decay, 0.0, 100.0);
            stack.state.moisture = clamp(
                stack.state.moisture + if rainy { 10.0 } else { -5.0 },
                0.0,
                100.0,
            );
            if stack.kind.starts_with("battery") {
                stack.state.charge *= 0.999;
            }
            stack.state.wear = clamp(stack.state.wear, 0.0, 100.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_remove_conserves_mass() {
        let mut inv = Inventory::new(100.0);
        inv.add("food", 60.0, 1).unwrap();
        assert_eq!(inv.mass_of("food"), 60.0);
        assert!(inv.add("metal", 50.0, 1).is_err());
        inv.remove("food", 20.0).unwrap();
        assert_eq!(inv.mass_of("food"), 40.0);
        assert!(inv.remove("food", 41.0).is_err());
        assert_eq!(inv.mass_of("food"), 40.0);
    }
}
