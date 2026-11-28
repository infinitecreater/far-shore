//! 生物工业（§11）：菌种、反应器、发酵配方、染菌、反哺闭环。
//! D8：功率 × 8h × 天数（不是 ×24h）；D6：抗萎缩组合硬编码。

use crate::rng::{hash_contamination, Weather};
use crate::types::{ActionError, EntityId, ItemId};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StrainKind { Enzyme, OrganicAcid, Probiotic }

impl StrainKind {
    pub fn id(self) -> ItemId {
        ItemId::new(match self {
            StrainKind::Enzyme => "strain_enzyme",
            StrainKind::OrganicAcid => "strain_acid",
            StrainKind::Probiotic => "strain_probiotic",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strain {
    pub kind: StrainKind,
    pub durability: u32,
    pub degeneracy: u32,
}

impl Strain {
    pub fn new(kind: StrainKind) -> Self {
        Strain { kind, durability: 3, degeneracy: 0 }
    }
    /// 每批 -1；扩培恢复 3 并重置退化（§11.1）。
    pub fn consume(&mut self) -> Result<(), ActionError> {
        if self.durability == 0 {
            return Err(ActionError::NoMaterial { item: self.kind.id().to_string(), need: 1.0, have: 0.0 });
        }
        self.durability -= 1;
        self.degeneracy += 1;
        if self.degeneracy % 5 == 0 {
            // 每 5 批效率 -5%（§11.4），记录在 degeneracy 中由配方效率查询
        }
        Ok(())
    }
    pub fn expand(&mut self) {
        self.durability = 3;
        self.degeneracy = 0;
    }
    /// 效率：每 5 批 -5%。
    pub fn efficiency(&self) -> f32 {
        (1.0 - 0.05 * (self.degeneracy / 5) as f32).max(0.5)
    }
}

/// 发酵配方表（§11.3）：产品、输入、输出、天、功率、温控、染菌率。
#[derive(Clone, Debug, PartialEq)]
pub struct BioRecipe {
    pub id: String,
    pub product: ItemId,
    pub inputs: Vec<(ItemId, f32)>,
    pub output_kg: f32,
    pub days: f32,
    pub power_kw: f32,
    pub target_temp_c: f32,
    pub contamination_chance: f32,
    pub strain: Option<StrainKind>,
}

impl BioRecipe {
    /// D8：批次总耗电 = 功率 × 8 h/天 × 天数。
    pub fn batch_kwh(&self) -> f32 { self.power_kw * 8.0 * self.days }
    /// 玩家可见标称功率（D8 显示值）。
    pub fn nameplate_kw(&self) -> f32 { self.power_kw }

    pub fn builtin() -> Vec<BioRecipe> {
        vec![
            BioRecipe { id: "enzyme".into(), product: ItemId::new("enzyme"),
                inputs: vec![(ItemId::new("straw"), 20.0), (ItemId::new("water"), 10.0)],
                output_kg: 5.0, days: 6.0, power_kw: 1.5, target_temp_c: 30.0,
                contamination_chance: 0.10, strain: Some(StrainKind::Enzyme) },
            BioRecipe { id: "organic_acid".into(), product: ItemId::new("organic_acid"),
                inputs: vec![(ItemId::new("food"), 15.0), (ItemId::new("water"), 10.0)],
                output_kg: 8.0, days: 4.0, power_kw: 1.0, target_temp_c: 35.0,
                contamination_chance: 0.08, strain: Some(StrainKind::OrganicAcid) },
            BioRecipe { id: "probiotic".into(), product: ItemId::new("probiotic"),
                inputs: vec![(ItemId::new("food"), 10.0), (ItemId::new("water"), 5.0)],
                output_kg: 6.0, days: 3.0, power_kw: 0.8, target_temp_c: 37.0,
                contamination_chance: 0.05, strain: Some(StrainKind::Probiotic) },
            BioRecipe { id: "bt_powder".into(), product: ItemId::new("bt_powder"),
                inputs: vec![(ItemId::new("herb"), 8.0), (ItemId::new("water"), 10.0)],
                output_kg: 5.0, days: 8.0, power_kw: 1.2, target_temp_c: 25.0,
                contamination_chance: 0.12, strain: Some(StrainKind::Enzyme) },
            BioRecipe { id: "bio_fertilizer".into(), product: ItemId::new("bio_fertilizer"),
                inputs: vec![(ItemId::new("manure"), 10.0), (ItemId::new("straw"), 5.0)],
                output_kg: 8.0, days: 8.0, power_kw: 1.0, target_temp_c: 30.0,
                contamination_chance: 0.10, strain: Some(StrainKind::Enzyme) },
            BioRecipe { id: "feed_additive".into(), product: ItemId::new("feed_additive"),
                inputs: vec![(ItemId::new("organic_acid"), 2.0), (ItemId::new("probiotic"), 2.0)],
                output_kg: 4.0, days: 2.0, power_kw: 0.5, target_temp_c: 20.0,
                contamination_chance: 0.03, strain: None },
            BioRecipe { id: "drug_intermediate".into(), product: ItemId::new("drug_intermediate"),
                inputs: vec![(ItemId::new("enzyme"), 2.0), (ItemId::new("organic_acid"), 2.0),
                             (ItemId::new("herb"), 4.0)],
                output_kg: 2.0, days: 5.0, power_kw: 2.0, target_temp_c: 28.0,
                contamination_chance: 0.15, strain: Some(StrainKind::Enzyme) },
            BioRecipe { id: "nutrient_solution".into(), product: ItemId::new("nutrient_solution"),
                inputs: vec![(ItemId::new("water"), 10.0), (ItemId::new("mineral"), 0.5)],
                output_kg: 10.0, days: 0.08, power_kw: 0.5, target_temp_c: 20.0,
                contamination_chance: 0.02, strain: Some(StrainKind::Probiotic) },
            BioRecipe { id: "bcaa".into(), product: ItemId::new("bcaa"),
                inputs: vec![(ItemId::new("food"), 10.0)],
                output_kg: 1.0, days: 2.0, power_kw: 1.0, target_temp_c: 30.0,
                contamination_chance: 0.10, strain: Some(StrainKind::Enzyme) }]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reactor {
    pub id: EntityId,
    pub recipe: Option<String>,
    pub progress_days: f32,
    pub contamination: f32,
    pub wear: f32,
    pub temperature: f32,
    pub strain_slots: [Option<usize>; 3],
    pub batch_id: u32,
    pub running: bool,
}

impl Reactor {
    pub fn new(id: EntityId) -> Self {
        Reactor {
            id, recipe: None, progress_days: 0.0, contamination: 0.0, wear: 0.0,
            temperature: 20.0, strain_slots: [None; 3], batch_id: 0, running: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BioIndustry {
    pub reactors: Vec<Reactor>,
    pub strains: Vec<Strain>,
    pub recipes: BTreeMap<String, BioRecipe>,
}

impl BioIndustry {
    pub fn new() -> Self {
        let mut recipes = BTreeMap::new();
        for r in BioRecipe::builtin() { recipes.insert(r.id.clone(), r); }
        BioIndustry {
            reactors: vec![Reactor::new(EntityId(1))],
            strains: vec![
                Strain::new(StrainKind::Enzyme),
                Strain::new(StrainKind::OrganicAcid),
                Strain::new(StrainKind::Probiotic)],
            recipes,
        }
    }

    pub fn strain(&self, kind: StrainKind) -> Result<&Strain, ActionError> {
        self.strains.iter().find(|s| s.kind == kind)
            .ok_or(ActionError::NotFound { what: format!("strain {kind:?}") })
    }
    pub fn strain_mut(&mut self, kind: StrainKind) -> Result<&mut Strain, ActionError> {
        self.strains.iter_mut().find(|s| s.kind == kind)
            .ok_or(ActionError::NotFound { what: format!("strain {kind:?}") })
    }
    pub fn recipe(&self, id: &str) -> Result<&BioRecipe, ActionError> {
        self.recipes.get(id).ok_or(ActionError::NotFound { what: format!("recipe {id}") })
    }

    /// 装料启动批次。
    pub fn start(&mut self, reactor_id: EntityId, recipe_id: &str, input: &mut crate::inventory::Inventory,
                 day: u32, seed: u64) -> Result<(), ActionError> {
        let recipe = self.recipe(recipe_id)?.clone();
        let reactor = self.reactors.iter_mut().find(|r| r.id == reactor_id)
            .ok_or(ActionError::NotFound { what: format!("reactor {reactor_id}") })?;
        for (item, need) in &recipe.inputs {
            if input.amount(item) + 1e-6 < *need {
                return Err(ActionError::NoMaterial { item: item.to_string(), need: *need, have: input.amount(item) });
            }
        }
        if let Some(sk) = recipe.strain {
            let strain = self.strains.iter_mut().find(|s| s.kind == sk)
                .ok_or(ActionError::NoTool)?;
            strain.consume()?;
        }
        for (item, need) in &recipe.inputs { input.remove(item, *need)?; }
        reactor.recipe = Some(recipe_id.to_string());
        reactor.progress_days = 0.0;
        reactor.running = true;
        reactor.batch_id += 1;
        // 温控偏离 ±5°C 染菌 +10%
        let deviation = (reactor.temperature - recipe.target_temp_c).abs();
        if deviation > 5.0 { reactor.contamination += 10.0; }
        // 染菌判定（§11.4）
        let h = hash_contamination(seed, day, reactor.id.0, reactor.batch_id);
        let p = ((h >> 16) as f32 / u32::MAX as f32) * 100.0;
        let mut chance = recipe.contamination_chance * 100.0;
        if reactor.contamination > 50.0 { chance += 20.0; }
        if p < chance { reactor.contamination += 25.0; }
        Ok(())
    }

    /// 每日结算：推进所有运行中反应器；产出到 output 库存。
    pub fn advance_day(&mut self, output: &mut crate::inventory::Inventory, weather: Weather) -> Vec<String> {
        let mut events = Vec::new();
        for r in &mut self.reactors {
            if !r.running { continue; }
            let recipe_id = r.recipe.clone().unwrap();
            let recipe = self.recipes.get(&recipe_id).unwrap().clone();
            r.progress_days += 1.0;
            // 温度向环境靠拢（§3.2）
            let env = match weather { Weather::Storm => 6.5, Weather::Rain => 8.0, _ => 11.0 };
            r.temperature += (env - r.temperature) * 0.1;
            r.wear = (r.wear + 100.0 / 500.0).min(100.0);
            if r.progress_days >= recipe.days {
                let eff = if let Some(sk) = recipe.strain {
                    self.strains.iter().find(|s| s.kind == sk).map(|s| s.efficiency()).unwrap_or(1.0)
                } else { 1.0 };
                let mut qty = recipe.output_kg * eff;
                if r.contamination > 50.0 { qty *= 0.5; } // 染菌产出减半
                let _ = output.add(recipe.product.clone(), qty, Default::default());
                events.push(format!("reactor {} batch {} -> {} {:.2} kg (contam {:.0})",
                    r.id, r.batch_id, recipe.product, qty, r.contamination));
                r.running = false;
                r.recipe = None;
                r.progress_days = 0.0;
            }
        }
        events
    }

    /// 反应器清洁（水 15 + 2 h）。
    pub fn clean_reactor(&mut self, id: EntityId, water: &mut crate::inventory::Inventory) -> Result<(), ActionError> {
        water.remove(&ItemId::new("water"), 15.0)?;
        let r = self.reactors.iter_mut().find(|r| r.id == id)
            .ok_or(ActionError::NotFound { what: format!("reactor {id}") })?;
        r.contamination = 0.0;
        Ok(())
    }

    /// 菌种扩培：粮 10 + 水 5 + 3 天 + 12 kWh，恢复 3 耐久、重置退化。
    pub fn expand_strain(&mut self, kind: StrainKind, input: &mut crate::inventory::Inventory) -> Result<(), ActionError> {
        input.remove(&ItemId::new("food"), 10.0)?;
        input.remove(&ItemId::new("water"), 5.0)?;
        let s = self.strain_mut(kind)?;
        s.expand();
        Ok(())
    }

    /// 反哺验收：关闭生物后农业肥力 -40%、畜牧 -8%（标志位由 World 使用）。
    pub fn closure_multipliers(enabled: bool) -> (f32, f32) {
        if enabled { (1.0, 1.0) } else { (0.6, 0.92) }
    }
}

/// §11.6 抗肌肉萎缩组合（D6 硬编码，禁止通用乘算覆盖）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtrophyCombo { pub bcaa: bool, pub creatine: bool, pub hmb: bool, pub stim: bool }

impl AtrophyCombo {
    /// 单次 60 天休眠肌肉损失率（正值）。
    pub fn loss_rate(self) -> f32 {
        match (self.bcaa, self.creatine, self.hmb, self.stim) {
            (false, false, false, false) => 0.15,
            (true, false, false, false) => 0.105,
            (false, true, false, false) => 0.12,
            (false, false, true, false) => 0.075,
            (false, false, false, true) => 0.09,
            (true, false, false, true) => 0.06,   // D6：显示取整，真值 6.3%
            (false, false, true, true) => 0.0375, // D6：隐藏协同，优于公式 4.5%
            _ => 0.15,
        }
    }
    /// 公式预期（用于休眠报告对比栏，D6 可发现途径）。
    pub fn formula_expectation(self) -> f32 {
        let mut r = 0.15;
        if self.bcaa { r *= 0.7; }
        if self.creatine { r *= 0.8; }
        if self.hmb { r *= 0.5; }
        if self.stim { r *= 0.6; }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enzyme_batch_72_kwh_not_216() {
        let r = BioRecipe::builtin().into_iter().find(|r| r.id == "enzyme").unwrap();
        assert_eq!(r.batch_kwh(), 72.0);
        assert_eq!(r.nameplate_kw(), 1.5);
    }
    #[test]
    fn strain_durability_and_expansion() {
        let mut s = Strain::new(StrainKind::Enzyme);
        assert_eq!(s.durability, 3);
        s.consume().unwrap(); s.consume().unwrap(); s.consume().unwrap();
        assert!(s.consume().is_err());
        s.expand();
        assert_eq!(s.durability, 3);
        assert_eq!(s.degeneracy, 0);
    }
    #[test]
    fn d6_hidden_synergy() {
        let c = AtrophyCombo { bcaa: false, creatine: false, hmb: true, stim: true };
        assert_eq!(c.loss_rate(), 0.0375);
        assert!((c.formula_expectation() - 0.045).abs() < 1e-6);
        assert!(c.loss_rate() < c.formula_expectation());
    }
}
