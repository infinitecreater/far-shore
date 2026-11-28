//! 化学工业（§9）：硫酸链、碱氯链、氨/硝酸、精细化工、水泥/陶瓷/玻璃。
//! 关键约束：V₂O₅ 催化剂中毒 30 天报废；Cl₂ 高毒；炸药需防爆墙。

use crate::types::{ActionError, EntityId, ItemId};

/// 硫酸接触法（§9.1）：8 工序。
#[derive(Clone, Debug, PartialEq)]
pub struct SulfuricAcidPlant {
    pub id: EntityId,
    /// 一段入口温度 420—440°C（<400 不起燃，>600 烧结）
    pub converter_inlet_c: f32,
    /// SO₂ 浓度 8—10%（>12% 飞温）
    pub so2_pct: f32,
    /// 干燥后水分 g/Nm³（>0.5 催化剂粉化）
    pub moisture_g_nm3: f32,
    /// 吸收酸 98.0—98.5%
    pub absorption_acid_pct: f32,
    /// 催化剂已用天数（30 天报废）
    pub catalyst_days: u32,
    pub running: bool,
}

impl SulfuricAcidPlant {
    pub fn new(id: EntityId) -> Self {
        SulfuricAcidPlant {
            id, converter_inlet_c: 430.0, so2_pct: 9.0, moisture_g_nm3: 0.05,
            absorption_acid_pct: 98.2, catalyst_days: 0, running: false,
        }
    }
    pub fn issues(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.converter_inlet_c < 400.0 { v.push("不起燃".into()); }
        if self.converter_inlet_c > 600.0 { v.push("催化剂烧结".into()); }
        if self.so2_pct > 12.0 { v.push("飞温".into()); }
        if self.moisture_g_nm3 > 0.5 { v.push("催化剂粉化".into()); }
        if !(98.0..=98.5).contains(&self.absorption_acid_pct) { v.push("吸收率低".into()); }
        if self.catalyst_days >= 30 { v.push("催化剂中毒".into()); }
        v
    }
    /// 产出：硫磺 3 + 水 5 + 氧 2 → 硫酸 8（附录 A），4 h/3 kW。
    pub const RECIPE_INPUTS: &'static [(&'static str, f32)] = &[("sulfur", 3.0), ("water", 5.0), ("oxygen", 2.0)];
    pub const RECIPE_OUTPUT_KG: f32 = 8.0;

    pub fn advance_day(&mut self) -> Result<f32, ActionError> {
        if !self.running { return Ok(0.0); }
        if self.issues().iter().any(|s| s == "催化剂中毒") {
            return Err(ActionError::InvalidState { detail: "V₂O₅ 催化剂中毒，需更换".into() });
        }
        self.catalyst_days += 1;
        Ok(Self::RECIPE_OUTPUT_KG * 6.0) // 24h/4h = 6 批/天
    }
    pub fn replace_catalyst(&mut self) { self.catalyst_days = 0; }
}

/// 碱氯链（§9.2）：食盐电解 → NaOH + Cl₂ + H₂。
#[derive(Clone, Debug, PartialEq)]
pub struct ChlorAlkaliPlant {
    pub id: EntityId,
    pub running: bool,
    pub cl2_leak: bool,
}

impl ChlorAlkaliPlant {
    pub fn new(id: EntityId) -> Self { ChlorAlkaliPlant { id, running: false, cl2_leak: false } }
    /// Cl₂ 高毒：泄漏玩家 health -20/天（由 World 结算）。
    pub fn health_penalty(&self) -> f32 { if self.cl2_leak { 20.0 } else { 0.0 } }
}

/// 炸药安全（§9.4）：需防爆墙 + 静电接地，否则爆炸。
#[derive(Clone, Debug, PartialEq)]
pub struct ExplosiveWorkshop {
    pub id: EntityId,
    pub blast_wall: bool,
    pub static_grounding: bool,
}

impl ExplosiveWorkshop {
    pub fn will_explode(&self) -> bool { !self.blast_wall || !self.static_grounding }
    /// 爆炸后果：建筑损坏 + 玩家 health -50（由 World 结算）。
    pub const HEALTH_PENALTY: f32 = 50.0;
}

/// 水泥回转窑（§9.5）。
#[derive(Clone, Debug, PartialEq)]
pub struct CementKiln {
    pub id: EntityId,
    pub temperature_c: f32,
    pub free_cao_pct: f32,
    pub slag_ratio: f32,
    pub water_cement_ratio: f32,
}

impl CementKiln {
    pub fn new(id: EntityId) -> Self {
        CementKiln { id, temperature_c: 1450.0, free_cao_pct: 1.0, slag_ratio: 0.2, water_cement_ratio: 0.5 }
    }
    pub fn issues(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.temperature_c < 1350.0 { v.push("欠烧".into()); }
        if self.temperature_c > 1550.0 { v.push("窑衬侵蚀".into()); }
        if self.free_cao_pct > 2.0 { v.push("膨胀开裂".into()); }
        if self.slag_ratio > 0.5 { v.push("早强低".into()); }
        if self.water_cement_ratio > 0.6 { v.push("强度低".into()); }
        v
    }
}

/// 玻璃类型（§9.5）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassKind { SodaLime, Borosilicate, Tempered, Optical, Quartz }

impl GlassKind {
    pub fn id(self) -> ItemId {
        ItemId::new(match self {
            GlassKind::SodaLime => "glass",
            GlassKind::Borosilicate => "glass",
            GlassKind::Tempered => "tempered_glass",
            GlassKind::Optical => "quartz_glass",
            GlassKind::Quartz => "quartz_glass",
        })
    }
    /// 钢化自爆 0.3% 随机事件（§9.5）。
    pub fn spontaneous_break_chance(self) -> f32 {
        if self == GlassKind::Tempered { 0.003 } else { 0.0 }
    }
}

/// 精细化工配方（§9.4）：产品、输入、阶段。
pub struct FineChemical;

impl FineChemical {
    pub const RECIPES: &'static [(&'static str, &'static [(&'static str, f32)], u8)] = &[
        ("surfactant", &[("oil", 1.0), ("sulfuric_acid", 1.0)], 3),
        ("sodium_hydroxide", &[("mineral", 1.0), ("water", 1.0)], 3),
        ("chlorine", &[("mineral", 1.0)], 3),
        ("ammonia", &[("nitrogen", 1.0), ("hydrogen", 3.0)], 4),
        ("nitric_acid", &[("ammonia", 1.0), ("oxygen", 2.0)], 4),
        ("explosive_anfo", &[("ammonium_nitrate", 1.0), ("fuel_oil", 0.06)], 3),
        ("refrigerant_nh3", &[("ammonia", 1.0)], 3),
        ("catalyst_v2o5", &[("vanadium_ore", 1.0)], 3), // D7：钒不可合成，只能勘探
        ("catalyst_iron", &[("iron", 1.0)], 4),
        ("catalyst_pt", &[("platinum", 1.0)], 5),       // D7：铂不可合成
    ];
    /// D7 黑名单物品：只能勘探/拆解/任务获得，不可由任意合成或普通配方产出。
    pub fn is_exploration_only(item: &str) -> bool {
        matches!(item, "vanadium_ore" | "catalyst_v2o5" | "uranium_ore" | "platinum" | "catalyst_pt" | "rare_earth")
    }
}

/// 化工系统容器。
#[derive(Clone, Debug, PartialEq)]
pub struct Chemical {
    pub sulfuric: Vec<SulfuricAcidPlant>,
    pub chlor_alkali: Vec<ChlorAlkaliPlant>,
    pub cement_kilns: Vec<CementKiln>,
}

impl Chemical {
    pub fn new() -> Self {
        Chemical { sulfuric: Vec::new(), chlor_alkali: Vec::new(), cement_kilns: Vec::new() }
    }
    pub fn pollution_per_day(&self) -> f32 {
        // §24：污染工业 +2/天/设备
        2.0 * (self.sulfuric.len() + self.chlor_alkali.len() + self.cement_kilns.len()) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sulfuric_catalyst_poisoning_30_days() {
        let mut p = SulfuricAcidPlant::new(EntityId(1));
        p.running = true;
        p.catalyst_days = 29;
        assert!(p.advance_day().is_ok());
        assert!(p.advance_day().is_err());
        p.replace_catalyst();
        assert!(p.advance_day().is_ok());
    }
    #[test]
    fn d7_exploration_only() {
        assert!(FineChemical::is_exploration_only("catalyst_v2o5"));
        assert!(FineChemical::is_exploration_only("uranium_ore"));
        assert!(!FineChemical::is_exploration_only("iron"));
    }
    #[test]
    fn explosive_needs_safety() {
        let w = ExplosiveWorkshop { id: EntityId(1), blast_wall: true, static_grounding: false };
        assert!(w.will_explode());
    }
}
