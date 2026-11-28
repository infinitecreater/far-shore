//! 冶金工业（§8）：高炉、转炉、连铸/轧制/热处理、钢铁等级、电解铝、硅。
//! D9：电解铝理论/实际单耗并列，禁止统一换算。

use crate::types::{ActionError, EntityId, ItemId};

/// 高炉（§8.2）
#[derive(Clone, Debug, PartialEq)]
pub struct BlastFurnace {
    pub id: EntityId,
    pub temperature: f32,
    pub blast_volume: f32,
    pub blast_temp: f32,
    pub coke_ratio: f32,
    pub slag_basicity: f32,
    pub stock_level: f32,
    pub wear: f32,
    pub running: bool,
}

impl BlastFurnace {
    pub fn new(id: EntityId) -> Self {
        BlastFurnace {
            id, temperature: 1450.0, blast_volume: 100.0, blast_temp: 1100.0,
            coke_ratio: 450.0, slag_basicity: 1.1, stock_level: 0.0, wear: 0.0, running: false,
        }
    }
    /// 参数健康度；返回失效原因列表。
    pub fn issues(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.temperature < 1400.0 { v.push("炉凉".into()); }
        if self.temperature > 1550.0 { v.push("炉热".into()); }
        if self.coke_ratio > 550.0 { v.push("焦比过高".into()); }
        if self.coke_ratio < 350.0 { v.push("焦比不足".into()); }
        if self.slag_basicity < 0.9 { v.push("脱硫差".into()); }
        if self.slag_basicity > 1.3 { v.push("渣稠".into()); }
        if self.wear > 80.0 { v.push("炉衬侵蚀".into()); }
        v
    }
    /// 出铁：1 t 铁水 / 1.6 t 烧结矿；每批 4—6 h。
    pub fn tap(&mut self, sinter_kg: f32) -> TapYield {
        let hot_metal = sinter_kg / 1.6;
        self.wear = (self.wear + 0.1).min(100.0);
        TapYield {
            hot_metal_kg: hot_metal,
            slag_kg: hot_metal * 0.325,
            gas_nm3: hot_metal * 1.65,
            dust_kg: hot_metal * 0.025,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TapYield { pub hot_metal_kg: f32, pub slag_kg: f32, pub gas_nm3: f32, pub dust_kg: f32 }

/// 转炉（§8.3）
#[derive(Clone, Debug, PartialEq)]
pub struct Converter {
    pub id: EntityId,
    pub hot_metal_kg: f32,
    pub scrap_ratio: f32,
    pub oxygen_flow: f32,
    pub lance_height: f32,
    pub blow_time_min: f32,
    pub endpoint_c: f32,
    pub endpoint_temp: f32,
}

impl Converter {
    pub fn new(id: EntityId) -> Self {
        Converter { id, hot_metal_kg: 0.0, scrap_ratio: 0.1, oxygen_flow: 100.0,
            lance_height: 1.2, blow_time_min: 16.0, endpoint_c: 0.15, endpoint_temp: 1620.0 }
    }
    /// 吹炼 3 阶段：点火 0-3 / 脱碳 3-12 / 终点 12-16。
    pub fn stage(&self) -> &'static str {
        if self.blow_time_min < 3.0 { "点火" }
        else if self.blow_time_min < 12.0 { "脱碳" }
        else { "终点" }
    }
    /// 产出：钢水 90—92%；转炉渣 80—120 kg/t。
    pub fn blow(&mut self) -> Result<ConverterYield, ActionError> {
        if self.hot_metal_kg <= 0.0 {
            return Err(ActionError::NoMaterial { item: "hot_metal".into(), need: 1.0, have: 0.0 });
        }
        let steel = self.hot_metal_kg * 0.91;
        let slag = self.hot_metal_kg * 0.10;
        let gas = self.hot_metal_kg * 0.08;
        self.hot_metal_kg = 0.0;
        Ok(ConverterYield { steel_kg: steel, slag_kg: slag, gas_nm3: gas })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConverterYield { pub steel_kg: f32, pub slag_kg: f32, pub gas_nm3: f32 }

/// 钢铁等级（§8.5）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteelGrade { L0PigIron, L1LowCarbon, L2MediumCarbon, L3Alloy, L4Special }

impl SteelGrade {
    pub fn id(self) -> ItemId {
        ItemId::new(match self {
            SteelGrade::L0PigIron => "iron",
            SteelGrade::L1LowCarbon => "steel_l1",
            SteelGrade::L2MediumCarbon => "steel_l2",
            SteelGrade::L3Alloy => "steel_l3",
            SteelGrade::L4Special => "steel_l4",
        })
    }
    /// 碳含量 %、硫磷上限、阶段（§8.5）
    pub fn spec(self) -> (f32, f32, u8) {
        match self {
            SteelGrade::L0PigIron => (4.0, 0.10, 3),
            SteelGrade::L1LowCarbon => (0.15, 0.05, 3),
            SteelGrade::L2MediumCarbon => (0.4, 0.035, 4),
            SteelGrade::L3Alloy => (0.9, 0.025, 5),
            SteelGrade::L4Special => (0.3, 0.02, 6),
        }
    }
}

/// 电解铝槽（§8.7）。D9 三数并列。
#[derive(Clone, Debug, PartialEq)]
pub struct AluminumPot {
    pub id: EntityId,
    pub current_ka: f32,
    pub voltage_v: f32,
    pub pot_temp_c: f32,
    pub alumina_pct: f32,
    pub wear: f32,
    pub running: bool,
}

impl AluminumPot {
    /// D9：电网按 840 kW 扣；产出按 60 kg/天；理论单耗 13.5 kWh/kg 仅展示。
    pub const THEORETICAL_KWH_PER_KG: f32 = 13.5;
    pub const GRID_KW: f32 = 840.0;
    pub const OUTPUT_KG_PER_DAY: f32 = 60.0;

    pub fn new(id: EntityId) -> Self {
        AluminumPot { id, current_ka: 200.0, voltage_v: 4.2, pot_temp_c: 960.0,
            alumina_pct: 3.0, wear: 0.0, running: false }
    }
    /// D9 实际单耗 = 840×24÷60 = 336 kWh/kg（约为理论 25 倍）。
    pub fn actual_kwh_per_kg() -> f32 { Self::GRID_KW * 24.0 / Self::OUTPUT_KG_PER_DAY }
    pub fn multiplier() -> f32 { Self::actual_kwh_per_kg() / Self::THEORETICAL_KWH_PER_KG }

    pub fn issues(&self) -> Vec<String> {
        let mut v = Vec::new();
        if (150.0..=300.0).contains(&self.current_ka) == false { v.push("电流异常".into()); }
        if !(4.0..=4.5).contains(&self.voltage_v) { v.push("电压异常".into()); }
        if !(950.0..=970.0).contains(&self.pot_temp_c) { v.push("槽温异常".into()); }
        if self.alumina_pct < 1.5 { v.push("阳极效应".into()); }
        if self.wear > 80.0 { v.push("槽衬侵蚀".into()); }
        v
    }
    pub fn advance_day(&mut self) -> f32 {
        if self.running {
            self.wear = (self.wear + 0.3).min(100.0);
            Self::OUTPUT_KG_PER_DAY
        } else { 0.0 }
    }
}

/// 硅等级（§8.8）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiliconGrade { MG, Solar6N, Electronic9N, Zone11N }

impl SiliconGrade {
    pub fn purity_nines(self) -> u8 {
        match self { SiliconGrade::MG => 0, SiliconGrade::Solar6N => 6,
            SiliconGrade::Electronic9N => 9, SiliconGrade::Zone11N => 11 }
    }
    /// 电弧炉 12—15 kWh/kg MG-Si（§8.8）
    pub const MG_KWH_PER_KG: f32 = 13.5;
}

/// 冶金系统容器（M3+）。
#[derive(Clone, Debug, PartialEq)]
pub struct Metallurgy {
    pub blast_furnaces: Vec<BlastFurnace>,
    pub converters: Vec<Converter>,
    pub pots: Vec<AluminumPot>,
}

impl Metallurgy {
    pub fn new() -> Self {
        Metallurgy { blast_furnaces: Vec::new(), converters: Vec::new(), pots: Vec::new() }
    }
    pub fn add_blast_furnace(&mut self, id: EntityId) {
        self.blast_furnaces.push(BlastFurnace::new(id));
    }
    pub fn add_pot(&mut self, id: EntityId) {
        self.pots.push(AluminumPot::new(id));
    }
    /// 每日结算：电解铝产出（耗电由电网结算）。
    pub fn advance_day(&mut self) -> f32 {
        let mut aluminum = 0.0;
        for pot in &mut self.pots { aluminum += pot.advance_day(); }
        aluminum
    }
}

/// 副产物循环（§8.6）：高炉渣→水泥、煤气→发电/温室、氧化铁皮→回高炉。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByproductLoop {
    /// 高炉渣 → 水泥/路基
    BfSlagToCement,
    /// 转炉煤气 → 发电/加热
    BofGasToPower,
    /// 氧化铁皮 → 回高炉
    MillScaleToBf,
    /// 余热 → 温室
    WasteHeatToGreenhouse,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn d9_aluminum_triple_contradiction() {
        assert_eq!(AluminumPot::actual_kwh_per_kg(), 336.0);
        assert!((AluminumPot::multiplier() - 24.888).abs() < 0.01);
        assert_eq!(AluminumPot::THEORETICAL_KWH_PER_KG, 13.5);
        assert_eq!(AluminumPot::OUTPUT_KG_PER_DAY, 60.0);
    }
    #[test]
    fn blast_furnace_yield() {
        let mut bf = BlastFurnace::new(EntityId(1));
        let y = bf.tap(1600.0);
        assert_eq!(y.hot_metal_kg, 1000.0);
        assert_eq!(y.slag_kg, 325.0);
    }
    #[test]
    fn converter_stages() {
        let mut c = Converter::new(EntityId(1));
        c.blow_time_min = 2.0; assert_eq!(c.stage(), "点火");
        c.blow_time_min = 8.0; assert_eq!(c.stage(), "脱碳");
        c.blow_time_min = 14.0; assert_eq!(c.stage(), "终点");
    }
}
