//! 基础工业（§7 / §12 / 附录 A）：配方、电力网、水网、沼气。
//! 配方全部数据驱动（data/recipes.ron），改数值不改代码。

use crate::rng::Weather;
use crate::types::{ActionError, Effect, EntityId, ItemId};
use std::collections::BTreeMap;

/// 通用配方（附录 A）。hours_per_day/days 用于发酵类（§22.3 8h/天口径）。
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub id: String,
    pub device: String,
    pub inputs: Vec<(ItemId, f32)>,
    pub outputs: Vec<(ItemId, f32)>,
    pub hours: f32,
    pub power_kw: f32,
    pub hours_per_day: f32,
    pub days: f32,
    pub wear_cycles: u32,
    /// 未来填充：状态规则表达式（purity_out 等），由 data RON 提供。
    pub state_rules: BTreeMap<String, String>,
}


impl Recipe {
    /// 批次总耗电（kWh）。发酵按 8h/天 × 天数（D8），工业按 hours × power。
    pub fn energy_kwh(&self) -> f32 {
        if self.days > 0.0 && self.hours_per_day > 0.0 {
            self.power_kw * self.hours_per_day * self.days
        } else {
            self.power_kw * self.hours
        }
    }
    /// 标称功率展示值（D8/D9 由 UI 层并列显示）。
    pub fn nameplate_kw(&self) -> f32 { self.power_kw }

    pub fn builtin() -> Vec<Recipe> {
        vec![
            Recipe { id: "metal_smelting".into(), device: "metal_furnace".into(),
                inputs: vec![(ItemId::new("metal_ore"), 5.0), (ItemId::new("charcoal"), 2.0)],
                outputs: vec![(ItemId::new("metal"), 3.0)], hours: 8.0, power_kw: 0.75,
                hours_per_day: 0.0, days: 0.0, wear_cycles: 1000, state_rules: BTreeMap::new() },
            Recipe { id: "charcoal".into(), device: "charcoal_kiln".into(),
                inputs: vec![(ItemId::new("straw"), 20.0)],
                outputs: vec![(ItemId::new("charcoal"), 8.0)], hours: 4.0, power_kw: 0.5,
                hours_per_day: 0.0, days: 0.0, wear_cycles: 1000, state_rules: BTreeMap::new() },
            Recipe { id: "electronics_l1".into(), device: "electronics_bench".into(),
                inputs: vec![(ItemId::new("metal"), 1.0), (ItemId::new("mineral"), 1.0),
                             (ItemId::new("organic_acid"), 1.0)],
                outputs: vec![(ItemId::new("electronics_l1"), 1.0)], hours: 8.0, power_kw: 0.5,
                hours_per_day: 0.0, days: 0.0, wear_cycles: 1000, state_rules: BTreeMap::new() },
            Recipe { id: "spare_part".into(), device: "spare_part_machine".into(),
                inputs: vec![(ItemId::new("metal"), 2.0)],
                outputs: vec![(ItemId::new("spare_part"), 2.0)], hours: 8.0, power_kw: 1.5,
                hours_per_day: 0.0, days: 0.0, wear_cycles: 1000, state_rules: BTreeMap::new() },
            // D11：备件机产 1 kg/个（质量守恒）。初始款 0.5 kg/个见 data/items.ron。
            // D8：酶 6 天 × 1.5 kW × 8 h = 72 kWh（不是 ×24h）。
            Recipe { id: "enzyme".into(), device: "bio_reactor".into(),
                inputs: vec![(ItemId::new("straw"), 20.0), (ItemId::new("water"), 10.0),
                             (ItemId::new("strain_enzyme"), 1.0)],
                outputs: vec![(ItemId::new("enzyme"), 5.0)], hours: 0.0, power_kw: 1.5,
                hours_per_day: 8.0, days: 6.0, wear_cycles: 500, state_rules: BTreeMap::new() },
            Recipe { id: "organic_acid".into(), device: "bio_reactor".into(),
                inputs: vec![(ItemId::new("food"), 15.0), (ItemId::new("water"), 10.0),
                             (ItemId::new("strain_acid"), 1.0)],
                outputs: vec![(ItemId::new("organic_acid"), 8.0)], hours: 0.0, power_kw: 1.0,
                hours_per_day: 8.0, days: 4.0, wear_cycles: 500, state_rules: BTreeMap::new() },
            Recipe { id: "nutrient_solution".into(), device: "bio_reactor".into(),
                inputs: vec![(ItemId::new("water"), 10.0), (ItemId::new("probiotic"), 1.0),
                             (ItemId::new("mineral"), 0.5)],
                outputs: vec![(ItemId::new("nutrient_solution"), 10.0)], hours: 0.0, power_kw: 0.5,
                hours_per_day: 8.0, days: 0.08, wear_cycles: 500, state_rules: BTreeMap::new() },
            Recipe { id: "feed".into(), device: "feed_machine".into(),
                inputs: vec![(ItemId::new("food"), 15.0), (ItemId::new("straw"), 10.0)],
                outputs: vec![(ItemId::new("feed"), 25.0)], hours: 8.0, power_kw: 0.5,
                hours_per_day: 0.0, days: 0.0, wear_cycles: 1000, state_rules: BTreeMap::new() }]
    }
}

/// 发电机（§7.1 / §2.2）
#[derive(Clone, Debug, PartialEq)]
pub struct Generator {
    pub id: EntityId,
    pub kind: GeneratorKind,
    pub peak_kw: f32,
    pub daily_kwh_clear: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratorKind {
    SolarFlex,    // 200 W / 1.2 kWh 晴
    SolarRigid,   // 400 W / 2.4 kWh 晴
    SolarConcentrator, // 600 W / 3.6 kWh 晴
    Biogas,       // 1 kW, 1 m³≈1.8 kWh
    Wind,         // 2 kW
    Nuclear,      // 3 MW, 72 MWh/天
}

impl Generator {
    pub fn solar_flex(id: EntityId) -> Self {
        Generator { id, kind: GeneratorKind::SolarFlex, peak_kw: 0.2, daily_kwh_clear: 1.2 }
    }
    pub fn solar_rigid(id: EntityId) -> Self {
        Generator { id, kind: GeneratorKind::SolarRigid, peak_kw: 0.4, daily_kwh_clear: 2.4 }
    }
    pub fn biogas(id: EntityId) -> Self {
        Generator { id, kind: GeneratorKind::Biogas, peak_kw: 1.0, daily_kwh_clear: 0.0 }
    }

    /// 日发电量。沼气走专门逻辑（由 PowerGrid 注入 gas_kwh）。
    pub fn daily_kwh(&self, weather: Weather, gas_kwh: f32) -> f32 {
        match self.kind {
            GeneratorKind::SolarFlex | GeneratorKind::SolarRigid | GeneratorKind::SolarConcentrator =>
                self.daily_kwh_clear * weather.solar_factor(),
            GeneratorKind::Biogas => gas_kwh,
            GeneratorKind::Nuclear => 72_000.0,
            GeneratorKind::Wind => self.peak_kw * 12.0 * weather.solar_factor(),
        }
    }
}

/// 电池（§2.2）：磷酸铁锂 2 kWh/块，自放 0.1%/天。
#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    pub id: EntityId,
    pub capacity_kwh: f32,
    pub stored_kwh: f32,
}

impl Battery {
    pub fn new(id: EntityId, capacity_kwh: f32) -> Self {
        Battery { id, capacity_kwh, stored_kwh: capacity_kwh }
    }
}

/// 耗电设备（§2.2）
#[derive(Clone, Debug, PartialEq)]
pub struct Consumer {
    pub id: EntityId,
    pub name: String,
    pub power_kw: f32,
    /// 每天运行小时数；0 表示由其他系统决定。
    pub hours_per_day: f32,
}

impl Consumer {
    pub fn daily_kwh(&self) -> f32 { self.power_kw * self.hours_per_day }
}

/// 电力网（§7.1）。每天 06:00 结算；电池缓冲；不足 → 降级/停机。
#[derive(Clone, Debug, PartialEq)]
pub struct PowerGrid {
    pub generators: Vec<Generator>,
    pub batteries: Vec<Battery>,
    pub consumers: Vec<Consumer>,
    pub demand_kw: f32,
    pub supply_kw: f32,
    pub stored_kwh: f32,
    pub capacity_kwh: f32,
    pub brownout: bool,
}

impl PowerGrid {
    pub fn new() -> Self {
        PowerGrid {
            generators: Vec::new(), batteries: Vec::new(), consumers: Vec::new(),
            demand_kw: 0.0, supply_kw: 0.0, stored_kwh: 0.0, capacity_kwh: 0.0,
            brownout: false,
        }
    }

    pub fn add_battery(&mut self, b: Battery) {
        self.capacity_kwh += b.capacity_kwh;
        self.stored_kwh += b.stored_kwh;
        self.batteries.push(b);
    }

    /// 休眠前 10 项检查之一：电池覆盖累计净缺口 + 2 天阴雨。
    /// 返回可支撑天数（按给定日缺口）。
    pub fn buffer_days(&self, daily_deficit_kwh: f32) -> f32 {
        if daily_deficit_kwh <= 0.0 { f32::INFINITY } else { self.stored_kwh / daily_deficit_kwh }
    }

    /// 每日结算（§22.3 第 2 步）：发电 + 电池缓冲 - 耗电。
    pub fn settle_day(&mut self, weather: Weather, gas_kwh: f32, extra_demand_kwh: f32) -> Effect {
        let gen: f32 = self.generators.iter().map(|g| g.daily_kwh(weather, gas_kwh)).sum();
        let demand: f32 = self.consumers.iter().map(|c| c.daily_kwh()).sum::<f32>() + extra_demand_kwh;
        self.supply_kw = gen / 24.0;
        self.demand_kw = demand / 24.0;

        // 自放 0.1%/天
        for b in &mut self.batteries {
            b.stored_kwh *= 0.999;
        }
        self.stored_kwh = self.batteries.iter().map(|b| b.stored_kwh).sum();

        let mut eff = Effect::default();
        eff.energy_delta_kwh += gen;
        if gen >= demand {
            let surplus = gen - demand;
            let mut left = surplus;
            for b in &mut self.batteries {
                let room = (b.capacity_kwh - b.stored_kwh).min(left);
                b.stored_kwh += room;
                left -= room;
            }
            self.stored_kwh = self.batteries.iter().map(|b| b.stored_kwh).sum();
            eff.energy_delta_kwh -= surplus - left; // 实际存入
            self.brownout = false;
        } else {
            let deficit = demand - gen;
            let mut left = deficit;
            for b in &mut self.batteries {
                let take = b.stored_kwh.min(left);
                b.stored_kwh -= take;
                left -= take;
            }
            self.stored_kwh = self.batteries.iter().map(|b| b.stored_kwh).sum();
            self.brownout = left > 1e-3;
            eff.energy_delta_kwh += deficit - left;
        }
        eff
    }
}

/// 水源（§7.2）
#[derive(Clone, Debug, PartialEq)]
pub enum WaterSourceKind { Pump, FarmTank, StorageTank, Surface }

#[derive(Clone, Debug, PartialEq)]
pub struct WaterSource {
    pub id: EntityId,
    pub kind: WaterSourceKind,
    pub capacity_l: f32,
    pub stored_l: f32,
}

/// 水网（§7.2）。泵 500 W / 10 L/min；从罐取水不耗泵电。
#[derive(Clone, Debug, PartialEq)]
pub struct WaterGrid {
    pub sources: Vec<WaterSource>,
    pub demand_lpd: f32,
    pub tank_capacity_l: f32,
}

impl WaterGrid {
    pub fn new() -> Self {
        WaterGrid { sources: Vec::new(), demand_lpd: 0.0, tank_capacity_l: 500.0 }
    }
    pub fn total_l(&self) -> f32 {
        self.sources.iter().map(|s| s.stored_l).sum()
    }
    pub fn withdraw(&mut self, liters: f32) -> Result<f32, ActionError> {
        let mut left = liters;
        for s in &mut self.sources {
            if s.kind == WaterSourceKind::Pump && left > 0.0 { continue; }
            let take = s.stored_l.min(left);
            s.stored_l -= take;
            left -= take;
            if left <= 1e-6 { break; }
        }
        if left > 1e-3 {
            return Err(ActionError::NoWater);
        }
        Ok(liters)
    }
    pub fn refill(&mut self, liters: f32) -> f32 {
        let mut left = liters;
        for s in &mut self.sources {
            if s.kind == WaterSourceKind::Pump {
                let room = (s.capacity_l - s.stored_l).min(left);
                s.stored_l += room;
                left -= room;
            }
        }
        liters - left
    }
}

/// 沼气状态（§12.2）：启动 20 天不投料不产气；第 21 天起连续产气。
#[derive(Clone, Debug, PartialEq)]
pub struct BiogasState {
    pub id: EntityId,
    pub days_running: f32,
    pub manure_input_kg: f32,
    /// ready 传感器：休眠前必须读。连续产气时 gas_stock 恒 0（气体直接计入电网）。
    pub ready: bool,
    pub gas_stock_m3: f32,
}

impl BiogasState {
    pub fn new(id: EntityId) -> Self {
        BiogasState { id, days_running: 0.0, manure_input_kg: 0.0, ready: false, gas_stock_m3: 0.0 }
    }
    pub fn days_to_ready(&self) -> u32 {
        20u32.saturating_sub(self.days_running.floor() as u32)
    }
    /// 日产气：2 m³ × min(1, 粪肥/3)；1 m³≈1.8 kWh。
    pub fn daily_gas_m3(&self) -> f32 {
        if !self.ready { 0.0 } else { 2.0 * (self.manure_input_kg / 3.0).min(1.0) }
    }
    pub fn daily_kwh(&self) -> f32 { self.daily_gas_m3() * 1.8 }
    pub fn advance_day(&mut self, manure_available: f32) {
        self.days_running += 1.0;
        if self.days_running >= 20.0 { self.ready = true; }
        self.manure_input_kg = self.manure_input_kg.max(0.0) + manure_available.min(3.0);
        // 7 天维护批次：简化为消耗当日粪肥
        self.manure_input_kg = self.manure_input_kg.min(3.0);
        self.gas_stock_m3 = 0.0; // 连续产气
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fermentation_energy_uses_8h_window() {
        let r = Recipe::builtin().into_iter().find(|r| r.id == "enzyme").unwrap();
        assert_eq!(r.energy_kwh(), 72.0); // 1.5 kW × 8 h × 6 天 = 72
        assert_eq!(r.nameplate_kw(), 1.5);
        assert_eq!(r.energy_kwh() / (r.power_kw * r.days), 8.0); // 不是 24
    }
    #[test]
    fn biogas_20_day_startup() {
        let mut b = BiogasState::new(EntityId(1));
        for _ in 0..19 { b.advance_day(3.0); }
        assert!(!b.ready);
        assert_eq!(b.days_to_ready(), 1);
        b.advance_day(3.0);
        assert!(b.ready);
        assert_eq!(b.daily_kwh(), 3.6); // 2 m³ × 1.8
    }
    #[test]
    fn power_grid_brownout() {
        let mut g = PowerGrid::new();
        g.add_battery(Battery::new(EntityId(1), 2.0));
        g.consumers.push(Consumer { id: EntityId(2), name: "test".into(), power_kw: 5.0, hours_per_day: 1.0 });
        g.settle_day(Weather::Storm, 0.0, 0.0);
        assert!(g.brownout);
    }
}
