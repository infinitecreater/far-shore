//! 能源工业（§12）：太阳能、沼气、电池链、铀矿/核能。
//! D10：辐射单位 μSv/h 为结算真值（工序表 mSv/h 是高估显示，差 1000 倍）。

use crate::rng::Weather;
use crate::types::EntityId;

/// 太阳能板（§12.1）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolarKind { Flexible, Rigid, Concentrating }

impl SolarKind {
    /// 峰值 W、晴天日发电 kWh、重量 kg（§2.2）
    pub fn spec(self) -> (f32, f32, f32) {
        match self {
            SolarKind::Flexible => (200.0, 1.2, 15.0),
            SolarKind::Rigid => (400.0, 2.4, 35.0),
            SolarKind::Concentrating => (600.0, 3.6, 50.0),
        }
    }
    pub fn daily_kwh(self, weather: Weather) -> f32 {
        self.spec().1 * weather.solar_factor()
    }
    /// 积尘：每 10 天效率 -10%，需清洁（§12.1）。
    pub fn dusty_efficiency(days_since_clean: u32) -> f32 {
        (1.0 - 0.10 * (days_since_clean / 10) as f32).max(0.3)
    }
}

/// 电池等级（§12.3）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryTier { LeadAcid, Lfp, HighDensity }

impl BatteryTier {
    /// 重量 kg、容量 kWh、循环次数、阶段（§12.3）
    pub fn spec(self) -> (f32, f32, u32, u8) {
        match self {
            BatteryTier::LeadAcid => (30.0, 2.0, 300, 3),
            BatteryTier::Lfp => (20.0, 2.0, 2000, 4),
            BatteryTier::HighDensity => (15.0, 3.0, 1000, 5),
        }
    }
    /// LFP 11 道工序（§12.3），化成 7—14 天。
    pub const LFP_STEPS: u32 = 11;
    pub const FORMATION_DAYS_MIN: f32 = 7.0;
    pub const FORMATION_DAYS_MAX: f32 = 14.0;
    /// 回收率 80%，丢弃污染 +20（§12.3）。
    pub const RECYCLE_RATE: f32 = 0.8;
    pub const DISCARD_POLLUTION: f32 = 20.0;
}

/// 辐射场（§15.2，D10 结算真值取 μSv/h）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadiationField {
    /// μSv/h（结算真值）。工序表 mSv/h 是高估显示，仅展示。
    pub usv_per_h: f32,
    /// 玩家累积 mSv = μSv × 暴露小时 / 1000。
    pub accumulated_msv: f32,
}

impl RadiationField {
    /// 铀矿 0.5—20 μSv/h（§15.2）。工序表显示 0.5—20 mSv/h（D10）。
    pub fn uranium_mine() -> Self {
        RadiationField { usv_per_h: 0.5, accumulated_msv: 0.0 }
    }
    pub fn yellowcake() -> Self { RadiationField { usv_per_h: 1.0, accumulated_msv: 0.0 } }
    pub fn reactor() -> Self { RadiationField { usv_per_h: 10.0, accumulated_msv: 0.0 } }
    pub fn spent_fuel_pool() -> Self { RadiationField { usv_per_h: 100.0, accumulated_msv: 0.0 } }

    /// 显示值（工序表）：mSv/h，比结算真值高 1000 倍（D10）。
    pub fn displayed_msv_per_h(&self) -> f32 { self.usv_per_h }

    /// 暴露累积（§12.4 阈值：>50 健康 -2/天；>500 随机疾病；>1000 急性辐射病）。
    pub fn expose(&mut self, hours: f32, protection: f32) -> f32 {
        let dose_usv = self.usv_per_h * hours * (1.0 - protection).max(0.0);
        self.accumulated_msv += dose_usv / 1000.0;
        self.accumulated_msv
    }
    pub fn health_penalty_per_day(&self) -> f32 {
        if self.accumulated_msv > 1000.0 { 20.0 } // 急性辐射病（简化）
        else if self.accumulated_msv > 500.0 { 5.0 }
        else if self.accumulated_msv > 50.0 { 2.0 }
        else { 0.0 }
    }
    /// 防护削减：防尘口罩 10%、防化服 60%、辐射服 90%、重型辐射服 98%（§12.4）。
    pub fn protection(suit: Protection) -> f32 {
        match suit {
            Protection::None => 0.0,
            Protection::Mask => 0.10,
            Protection::ChemicalSuit => 0.60,
            Protection::RadiationSuit => 0.90,
            Protection::HeavySuit => 0.98,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection { None, Mask, ChemicalSuit, RadiationSuit, HeavySuit }

/// 离心机级联（§12.4）
#[derive(Clone, Debug, PartialEq)]
pub struct CentrifugeCascade {
    pub units: u32,
    pub power_kw: f32,
    pub lifetime_days: u32,
    pub elapsed_days: u32,
}

impl CentrifugeCascade {
    /// 50—200 台，50—100 kW；50,000—100,000 rpm；1 kg 3% 铀需 5 SWU = 250 kWh。
    pub const SWU_PER_KG: f32 = 5.0;
    pub const KWH_PER_SWU: f32 = 50.0;
    pub fn new(units: u32) -> Self {
        CentrifugeCascade { units, power_kw: 50.0 + units as f32 * 0.25,
            lifetime_days: 200, elapsed_days: 0 }
    }
    pub fn kwh_for_3pct_uranium(kg: f32) -> f32 { kg * Self::SWU_PER_KG * Self::KWH_PER_SWU }
}

/// 反应堆类型（§12.4）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactorType { Pwr, Bwr, Htgcr }

impl ReactorType {
    /// 热 MW、电 MW、效率（§12.4 表格）
    pub fn spec(self) -> (f32, f32, u8) {
        match self {
            ReactorType::Pwr => (10.0, 3.0, 6),
            ReactorType::Bwr => (20.0, 8.0, 6),
            ReactorType::Htgcr => (5.0, 1.5, 6),
        }
    }
    pub fn efficiency(self) -> f32 {
        let (thermal, electric, _) = self.spec();
        electric / thermal
    }
}

/// 核反应堆（§12.4）
#[derive(Clone, Debug, PartialEq)]
pub struct NuclearReactor {
    pub id: EntityId,
    pub type_: ReactorType,
    pub fuel_rods: u32,
    pub control_rods: f32,
    pub coolant_flow: f32,
    pub core_temp_c: f32,
    pub pressure_bar: f32,
    pub xenon_poisoning_h: f32,
    pub wear: f32,
}

impl NuclearReactor {
    pub fn new(id: EntityId, type_: ReactorType) -> Self {
        NuclearReactor { id, type_, fuel_rods: 0, control_rods: 50.0, coolant_flow: 100.0,
            core_temp_c: 320.0, pressure_bar: 150.0, xenon_poisoning_h: 0.0, wear: 0.0 }
    }
    pub fn issues(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.control_rods < 20.0 { v.push("临界事故风险".into()); }
        if self.coolant_flow < 50.0 { v.push("失冷".into()); }
        if !(300.0..=350.0).contains(&self.core_temp_c) { v.push("堆温异常".into()); }
        if self.xenon_poisoning_h > 0.0 { v.push("氙毒".into()); }
        v
    }
    /// 日发电 MWh = 电 MW × 24。
    pub fn daily_mwh(&self) -> f32 {
        if !self.issues().is_empty() { 0.0 } else { self.type_.spec().1 * 24.0 }
    }
    pub fn shutdown(&mut self) { self.xenon_poisoning_h = 48.0; }
    pub fn advance_day(&mut self) {
        if self.xenon_poisoning_h > 0.0 {
            self.xenon_poisoning_h = (self.xenon_poisoning_h - 24.0).max(0.0);
        }
        self.wear = (self.wear + 0.1).min(100.0);
    }
}

/// 能源系统容器。
#[derive(Clone, Debug, PartialEq)]
pub struct Energy {
    pub reactors: Vec<NuclearReactor>,
    pub cascades: Vec<CentrifugeCascade>,
    pub radiation: Vec<RadiationField>,
}

impl Energy {
    pub fn new() -> Self { Energy { reactors: Vec::new(), cascades: Vec::new(), radiation: Vec::new() } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn d10_radiation_unit() {
        let mut r = RadiationField::uranium_mine();
        // 工序表显示 0.5 mSv/h，结算真值 0.5 μSv/h
        assert_eq!(r.displayed_msv_per_h(), 0.5);
        assert_eq!(r.usv_per_h, 0.5);
        // 暴露 1000 小时无防护 = 500 μSv = 0.5 mSv
        r.expose(1000.0, 0.0);
        assert!((r.accumulated_msv - 0.5).abs() < 1e-6);
    }
    #[test]
    fn solar_dust() {
        assert_eq!(SolarKind::dusty_efficiency(0), 1.0);
        assert_eq!(SolarKind::dusty_efficiency(10), 0.9);
    }
    #[test]
    fn reactor_xenon_poisoning() {
        let mut r = NuclearReactor::new(EntityId(1), ReactorType::Pwr);
        r.shutdown();
        assert_eq!(r.daily_mwh(), 0.0);
        r.advance_day(); r.advance_day();
        assert_eq!(r.xenon_poisoning_h, 0.0);
        assert!(r.daily_mwh() > 0.0);
    }
    #[test]
    fn centrifuge_swu() {
        assert_eq!(CentrifugeCascade::kwh_for_3pct_uranium(1.0), 250.0);
    }
}
