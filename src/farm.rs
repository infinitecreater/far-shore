//! 农业（§5）：地块、作物、每日结算、虫害、种子留种、传感器。
//! 数值全部锚定文档，堆肥 35 天、lection 等故意难度不修正。

use crate::inventory::Inventory;
use crate::rng::{hash_contamination, Weather};
use crate::types::{clamp01_100, ActionError, EntityId, ItemId};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CropKind { Bean, Wheat, Oil, Fiber, Herb, Pyrethrum, GreenManure }

impl CropKind {
    /// 生长天、日耗水 L、收获耗肥、主产 kg、副产秸秆 kg（§5.2）
    pub fn spec(self) -> (f32, f32, f32, f32, f32) {
        match self {
            CropKind::Bean => (60.0, 4.0, 15.0, 40.0, 20.0),
            CropKind::Wheat => (100.0, 5.0, 25.0, 60.0, 35.0),
            CropKind::Oil => (90.0, 4.0, 20.0, 25.0, 25.0),
            CropKind::Fiber => (100.0, 3.0, 18.0, 30.0, 30.0),
            CropKind::Herb => (150.0, 3.0, 22.0, 15.0, 15.0),
            CropKind::Pyrethrum => (90.0, 3.0, 15.0, 10.0, 15.0),
            CropKind::GreenManure => (50.0, 3.0, 5.0, 0.0, 40.0),
        }
    }
    pub fn seed_id(self) -> ItemId {
        ItemId::new(match self {
            CropKind::Bean => "seed_bean", CropKind::Wheat => "seed_wheat",
            CropKind::Oil => "seed_oil", CropKind::Fiber => "seed_fiber",
            CropKind::Herb => "seed_herb", CropKind::Pyrethrum => "seed_pyrethrum",
            CropKind::GreenManure => "seed_green",
        })
    }
    pub fn product_id(self) -> ItemId {
        ItemId::new(match self {
            CropKind::Bean | CropKind::Wheat => "food",
            CropKind::Oil => "oil", CropKind::Fiber => "fiber",
            CropKind::Herb => "herb", CropKind::Pyrethrum => "pyrethrum",
            CropKind::GreenManure => "green_manure",
        })
    }
    /// §5.6 种子留种：初始、正常返还、health 20-50、<20。
    pub fn seed_return(self) -> (u32, u32, u32, u32) {
        match self {
            CropKind::Bean => (6, 3, 1, 0),
            CropKind::Wheat => (4, 4, 2, 0),
            CropKind::Oil => (4, 4, 2, 0),
            CropKind::Fiber => (4, 3, 1, 0),
            CropKind::Herb => (2, 2, 1, 0),
            CropKind::Pyrethrum => (3, 2, 1, 0),
            CropKind::GreenManure => (6, 3, 1, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Seed, Growing, Mature, Dead }

#[derive(Clone, Debug, PartialEq)]
pub struct CropInstance {
    pub kind: CropKind,
    pub days_grown: f32,
    pub health: f32,
    pub stage: Stage,
    pub vigor: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PestKind { Aphid, Mite, Caterpillar, Fungus, Bacteria, Virus }

#[derive(Clone, Debug, PartialEq)]
pub struct PestPressure {
    pub plot_id: EntityId,
    pub pest_kind: PestKind,
    pub pressure: f32,
    pub resistance: f32,
    pub last_treatment: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    pub id: EntityId,
    pub internal_id: usize,
    pub moisture: f32,
    pub fertility: f32,
    pub contamination: f32,
    pub crop: Option<CropInstance>,
    pub last_crop: Option<CropKind>,
    pub pest: Option<PestPressure>,
    /// 成熟后未收天数（产量每天 -10%）
    pub days_overripe: u32,
    /// moisture>90% 连续天数（烂根）
    pub days_waterlogged: u32,
}

impl Plot {
    pub fn new(id: EntityId, internal_id: usize) -> Self {
        Plot {
            id, internal_id, moisture: 0.0, fertility: 30.0, contamination: 0.0,
            crop: None, last_crop: None, pest: None, days_overripe: 0, days_waterlogged: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingKind { Compost, BioFertilizer, Fertilizer, BioPesticide }

#[derive(Clone, Debug, PartialEq)]
pub struct PendingEffect {
    pub plot_id: EntityId,
    pub kind: PendingKind,
    pub due_day: u32,
    pub fertility_delta: f32,
    pub contamination_delta: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Farm {
    pub plots: Vec<Plot>,
    pub water_tank: f32,
    pub compost: f32,
    pub seeds: BTreeMap<CropKind, u32>,
    pub pending_effects: Vec<PendingEffect>,
}

impl Farm {
    /// M0：初始 40 堆肥建 4 块田（每块 10 kg，肥力 30）。
    pub fn new() -> Self {
        let mut seeds = BTreeMap::new();
        for (k, s) in [
            (CropKind::Bean, 6), (CropKind::Wheat, 4), (CropKind::Oil, 4),
            (CropKind::Fiber, 4), (CropKind::Herb, 2), (CropKind::Pyrethrum, 3),
            (CropKind::GreenManure, 6)] { seeds.insert(k, s); }
        Farm {
            plots: (0..4).map(|i| Plot::new(EntityId::new((i + 1) as u32), i)).collect(),
            water_tank: 0.0,
            compost: 40.0,
            seeds,
            pending_effects: Vec::new(),
        }
    }

    fn plot_mut(&mut self, id: EntityId) -> Result<&mut Plot, ActionError> {
        self.plots.iter_mut().find(|p| p.id == id).ok_or(ActionError::NotFound { what: format!("plot {id}") })
    }
    fn plot(&self, id: EntityId) -> Result<&Plot, ActionError> {
        self.plots.iter().find(|p| p.id == id).ok_or(ActionError::NotFound { what: format!("plot {id}") })
    }

    pub fn plant(&mut self, id: EntityId, kind: CropKind) -> Result<(), ActionError> {
        let have = *self.seeds.get(&kind).unwrap_or(&0);
        if have == 0 { return Err(ActionError::NoSeed); }
        let p = self.plot_mut(id)?;
        if p.crop.is_some() {
            return Err(ActionError::InvalidState { detail: "地块已有作物".into() });
        }
        p.crop = Some(CropInstance { kind, days_grown: 0.0, health: 100.0, stage: Stage::Seed, vigor: 100.0 });
        self.seeds.insert(kind, have - 1);
        Ok(())
    }

    pub fn till(&mut self, id: EntityId) -> Result<(), ActionError> {
        let p = self.plot_mut(id)?;
        if p.crop.is_some() {
            return Err(ActionError::InvalidState { detail: "需先清理作物".into() });
        }
        p.fertility = clamp01_100(p.fertility + 5.0);
        Ok(())
    }

    pub fn remove_dead(&mut self, id: EntityId) -> Result<(), ActionError> {
        let p = self.plot_mut(id)?;
        match &p.crop {
            Some(c) if c.stage == Stage::Dead => {
                p.crop = None;
                p.fertility = (p.fertility - 10.0).max(0.0);
                Ok(())
            }
            _ => Err(ActionError::InvalidState { detail: "无枯死作物".into() }),
        }
    }

    /// 水换算（§5.1）：16 m² 根层 40 L = 100%。20 L = +50%；日蒸发 2 L = -5%；作物耗 4 L = -10%。
    pub fn water_plot(&mut self, id: EntityId, liters: f32) -> Result<(), ActionError> {
        if self.water_tank + 1e-6 < liters { return Err(ActionError::NoWater); }
        let p = self.plot_mut(id)?;
        p.moisture = clamp01_100(p.moisture + liters * 2.5); // 40 L=100% → 2.5%/L
        self.water_tank -= liters;
        Ok(())
    }

    fn schedule(&mut self, id: EntityId, kind: PendingKind, delay: u32, fert: f32, contam: f32, today: u32) {
        self.pending_effects.push(PendingEffect {
            plot_id: id, kind, due_day: today + delay, fertility_delta: fert, contamination_delta: contam,
        });
    }

    /// 施用数值（§5.4）。堆肥需从库存扣除，由 World::execute 统一处理；此处只登记效果。
    pub fn apply_compost(&mut self, id: EntityId, today: u32) -> Result<(), ActionError> {
        let _ = self.plot(id)?;
        self.schedule(id, PendingKind::Compost, 35, 15.0, -5.0, today);
        Ok(())
    }
    pub fn apply_bio_fertilizer(&mut self, id: EntityId, today: u32) -> Result<(), ActionError> {
        let _ = self.plot(id)?;
        self.schedule(id, PendingKind::BioFertilizer, 8, 8.0, -10.0, today);
        Ok(())
    }
    pub fn apply_fertilizer(&mut self, id: EntityId, today: u32) -> Result<(), ActionError> {
        let p = self.plot_mut(id)?;
        p.fertility = clamp01_100(p.fertility + 20.0);
        p.contamination = clamp01_100(p.contamination + 8.0);
        let _ = today;
        Ok(())
    }
    pub fn apply_bio_pesticide(&mut self, id: EntityId, today: u32) -> Result<(), ActionError> {
        let p = self.plot_mut(id)?;
        p.contamination = clamp01_100(p.contamination - 15.0);
        if let Some(pe) = &mut p.pest {
            pe.pressure = clamp01_100(pe.pressure - 15.0);
            pe.resistance = clamp01_100(pe.resistance + 5.0);
            pe.last_treatment = today;
        }
        Ok(())
    }
    pub fn apply_pesticide(&mut self, id: EntityId, kind: PesticideKind, today: u32) -> Result<(), ActionError> {
        let p = self.plot_mut(id)?;
        if let Some(pe) = &mut p.pest {
            let (drop, res) = match kind {
                PesticideKind::Pyrethrin => (15.0, 5.0),
                PesticideKind::Organophosphate => (25.0, 15.0),
            };
            pe.pressure = clamp01_100(pe.pressure - drop);
            pe.resistance = clamp01_100(pe.resistance + res);
            pe.last_treatment = today;
        }
        if kind == PesticideKind::Organophosphate {
            p.contamination = clamp01_100(p.contamination + 5.0);
        }
        Ok(())
    }

    /// 收获（§5.3 / §5.6）：产出 = 主产 × 肥力/成熟度修正 × 连作 × 虫害 × 过熟。
    pub fn harvest(&mut self, id: EntityId, cargo: &mut Inventory, storage: &mut Inventory,
                   day: u32, seed: u64) -> Result<HarvestYield, ActionError> {
        // 一次性把只读数据取出为局部值，避免 p 的可变借用与 self.seeds 冲突。
        let (kind, health, stage, fertility, last_crop, days_overripe, pest_factor, plot_idx) = {
            let p = self.plot(id)?;
            let c = p.crop.as_ref().ok_or(ActionError::InvalidState { detail: "无作物".into() })?;
            let pf = if let Some(pe) = &p.pest {
                let factor = match pe.pest_kind {
                    PestKind::Aphid => 0.10, PestKind::Mite => 0.08,
                    PestKind::Caterpillar => 0.15, PestKind::Virus => 0.20,
                    _ => 0.0,
                };
                factor * (pe.pressure / 10.0).floor()
            } else { 0.0 };
            (c.kind, c.health, c.stage, p.fertility, p.last_crop, p.days_overripe, pf,
             self.plots.iter().position(|x| x.id == id).unwrap())
        };
        if stage != Stage::Mature {
            return Err(ActionError::InvalidState { detail: "未成熟".into() });
        }
        let (grow_days, _water, _fert_cost, main, straw) = kind.spec();
        let mut qty = main;
        if fertility < 15.0 { qty *= 0.5; }
        if last_crop == Some(kind) { qty *= 0.85; } // 连作 -15%
        qty *= (1.0 - pest_factor).max(0.0);
        qty *= (1.0 - 0.10 * days_overripe as f32).max(0.0);
        if qty > 0.0 { qty *= 0.5 + 0.5 * (fertility / 100.0).min(1.5); }
        let _ = grow_days;

        // 扣收获耗肥（固氮 +5）
        let (_, _, fert_cost, _, _) = kind.spec();
        let mut new_fert = (fertility - fert_cost).max(0.0);
        if kind == CropKind::Bean { new_fert = clamp01_100(new_fert + 5.0); }

        // 种子返还（§5.6）
        let (_, normal, weak, dead) = kind.seed_return();
        let mut seeds_back = if health >= 50.0 { normal }
            else if health >= 20.0 { weak } else { dead };
        if last_crop == Some(kind) { seeds_back = (seeds_back / 2).max(if seeds_back > 0 { 1 } else { 0 }); }
        *self.seeds.entry(kind).or_insert(0) += seeds_back;

        // 产物入 cargo ≤40 kg，超出入仓库；秸秆自动入仓
        let mut into_cargo = 0.0;
        if qty > 0.0 {
            let room = (40.0 - cargo.total_kg()).max(0.0);
            into_cargo = qty.min(room);
            if into_cargo > 0.0 {
                let _ = cargo.add(kind.product_id(), into_cargo, Default::default());
            }
            let rest = qty - into_cargo;
            if rest > 0.0 { let _ = storage.add(kind.product_id(), rest, Default::default()); }
        }
        if straw > 0.0 {
            let _ = storage.add(ItemId::new("straw"), straw, Default::default());
        }

        // 最后再取可变借用写回地块。
        {
            let p = &mut self.plots[plot_idx];
            p.fertility = new_fert;
            p.last_crop = Some(kind);
            p.crop = None;
            p.days_overripe = 0;
            // 染菌确定性（用于日志/未来状态），不影响本结算数值
            let _rng_h = hash_contamination(seed, day, p.id.0, 0);
        }

        Ok(HarvestYield { product: kind.product_id(), mass_kg: qty, into_cargo_kg: into_cargo,
            straw_kg: straw, seeds_back })
    }

    /// 每日结算（§5.3），顺序固定。
    pub fn advance_day(&mut self, day: u32, weather: Weather, temp_c: f32, seed: u64) {
        // 1. pending_effects
        let due: Vec<usize> = (0..self.pending_effects.len())
            .filter(|&i| self.pending_effects[i].due_day <= day).collect();
        for i in due.into_iter().rev() {
            let e = self.pending_effects.remove(i);
            if let Ok(p) = self.plot_mut(e.plot_id) {
                p.fertility = clamp01_100(p.fertility + e.fertility_delta);
                p.contamination = clamp01_100(p.contamination + e.contamination_delta);
            }
        }

        let rainy = weather.is_rainy();
        for p in &mut self.plots {
            // 水分：蒸发 -5% + 作物日耗
            let crop_water = p.crop.as_ref().map(|c| c.kind.spec().1 / 4.0 * 10.0).unwrap_or(0.0);
            p.moisture = clamp01_100(p.moisture - 5.0 - crop_water);
            if p.moisture < 20.0 {
                if let Some(c) = &mut p.crop { c.health -= 8.0; }
            }
            if p.moisture > 90.0 {
                p.days_waterlogged += 1;
                if p.days_waterlogged >= 3 {
                    if let Some(c) = &mut p.crop { c.health -= 12.0; }
                }
            } else { p.days_waterlogged = 0; }

            if p.fertility < 5.0 {
                // 停止生长（days_grown 不加）
            } else if p.fertility < 15.0 {
                // 产量在 harvest 中 -50%
            }

            if p.contamination > 50.0 {
                if let Some(c) = &mut p.crop { c.health -= 5.0; }
            }

            // 温度：日均 <5°C 停长；<0°C health -20
            let growth_ok = temp_c >= 5.0 && p.fertility >= 5.0 && p.moisture >= 20.0;
            if temp_c < 0.0 {
                if let Some(c) = &mut p.crop { c.health -= 20.0; }
            }

            // 虫害每日结算
            if let Some(pe) = &mut p.pest {
                pe.pressure = clamp01_100(pe.pressure + if p.last_crop.is_some() { 5.0 } else { 0.0 }
                    + if p.contamination > 40.0 { 3.0 } else { 0.0 }
                    + if p.moisture > 70.0 && temp_c > 15.0 { 2.0 } else { 0.0 }
                    - 5.0); // 轮作/基础防治
                if pe.pest_kind == PestKind::Fungus || pe.pest_kind == PestKind::Bacteria {
                    if let Some(c) = &mut p.crop {
                        c.health -= if pe.pest_kind == PestKind::Fungus { 3.0 } else { 5.0 };
                    }
                }
            }

            // 作物生长
            if let Some(c) = &mut p.crop {
                c.health = clamp01_100(c.health);
                if c.health <= 0.0 {
                    c.stage = Stage::Dead;
                } else if growth_ok {
                    c.days_grown += 1.0;
                    let (grow_days, _, _, _, _) = c.kind.spec();
                    c.stage = if c.days_grown >= grow_days { Stage::Mature }
                        else if c.days_grown > 0.0 { Stage::Growing } else { Stage::Seed };
                    if c.stage == Stage::Mature { p.days_overripe += 1; }
                }
            }
            let _ = rainy;
        }

        // 种子不腐烂（§5.6 v5.2 修正）； abiotic seed 从初始拆解/收获获得
        let _ = seed;
    }

    pub fn sensor(&self, id: EntityId) -> PlotSensor {
        let p = self.plot(id).unwrap();
        PlotSensor {
            moisture: p.moisture, fertility: p.fertility, contamination: p.contamination,
            stage: p.crop.as_ref().map(|c| c.stage).unwrap_or(Stage::Dead),
            health: p.crop.as_ref().map(|c| c.health).unwrap_or(0.0),
            days_grown: p.crop.as_ref().map(|c| c.days_grown).unwrap_or(0.0),
            pest_pressure: p.pest.as_ref().map(|p| p.pressure).unwrap_or(0.0),
            resistance: p.pest.as_ref().map(|p| p.resistance).unwrap_or(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PesticideKind { Pyrethrin, Organophosphate }

#[derive(Clone, Debug, PartialEq)]
pub struct HarvestYield {
    pub product: ItemId,
    pub mass_kg: f32,
    pub into_cargo_kg: f32,
    pub straw_kg: f32,
    pub seeds_back: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlotSensor {
    pub moisture: f32, pub fertility: f32, pub contamination: f32,
    pub stage: Stage, pub health: f32, pub days_grown: f32,
    pub pest_pressure: f32, pub resistance: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bean_60_days_and_seed_return() {
        let mut f = Farm::new();
        f.plant(EntityId(1), CropKind::Bean).unwrap();
        for _ in 0..60 { f.advance_day(1, Weather::Clear, 15.0, 42); }
        let s = f.sensor(EntityId(1));
        assert_eq!(s.stage, Stage::Mature);
        let mut cargo = Inventory::new(40.0);
        let mut storage = Inventory::new(500.0);
        let y = f.harvest(EntityId(1), &mut cargo, &mut storage, 61, 42).unwrap();
        assert!(y.mass_kg > 0.0);
        assert_eq!(y.seeds_back, 3); // health=100 → 正常返还 3
        assert_eq!(storage.amount(&ItemId::new("straw")), 20.0);
    }
    #[test]
    fn compost_delayed_35_days() {
        let mut f = Farm::new();
        let before = f.plots[0].fertility;
        f.apply_compost(EntityId(1), 10).unwrap();
        for d in 11..44 { f.advance_day(d, Weather::Clear, 15.0, 1); }
        // 到期后 +15（期间无作物，不扣肥）
        assert_eq!(f.plots[0].fertility, before + 15.0);
    }
    #[test]
    fn no_negative_moisture() {
        let mut f = Farm::new();
        for _ in 0..100 { f.advance_day(1, Weather::Storm, 1.0, 1); }
        assert!(f.plots[0].moisture >= 0.0);
    }
}
