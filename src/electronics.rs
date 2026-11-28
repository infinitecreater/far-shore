//! 电子工业（§10）：PCB 链、蚀刻、光刻机、超净车间、芯片。
//! D13：蚀刻液结算 0.5 L/块（工序表「5」是批量标签，不参与扣减）。

use crate::types::{EntityId, ItemId};

/// 蚀刻液路线（§10.2）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EtchantKind { FeCl3, SulfuricPeroxide, CopperAmmonia }

impl EtchantKind {
    /// 基础速率 μm/min @ 工作温度；侧蚀系数；阶段（§10.2）
    pub fn spec(self) -> (f32, f32, u8) {
        match self {
            EtchantKind::FeCl3 => (1.0, 1.0, 3),
            EtchantKind::SulfuricPeroxide => (1.5, 0.7, 4),
            EtchantKind::CopperAmmonia => (2.0, 0.4, 5),
        }
    }
    pub fn id(self) -> ItemId {
        ItemId::new(match self {
            EtchantKind::FeCl3 => "fecl3",
            EtchantKind::SulfuricPeroxide => "sulfuric_acid",
            EtchantKind::CopperAmmonia => "ammonia",
        })
    }
}

/// 蚀刻工艺（§10.2）
#[derive(Clone, Debug, PartialEq)]
pub struct EtchProcess {
    pub etchant: EtchantKind,
    pub concentration: f32,      // 0..100，<30 速率减半，>90 过蚀
    pub temperature: f32,        // 40—55°C，偏离 ±5°C 速率 -20%
    pub spray_pressure: f32,     // 0.5—3 bar
    pub line_width_um: f32,
    pub copper_thickness_um: f32, // 18/35/70
}

impl EtchProcess {
    /// D13：结算真值 —— 0.5 L/块（§10.2 耗材段 5 L/10 块）。
    pub const ETCHANT_L_PER_BOARD: f32 = 0.5;
    /// 工序表显示的批量标签「5」——仅展示，不参与扣减。
    pub const DISPLAY_BATCH_LABEL: f32 = 5.0;

    pub fn etch_rate(&self) -> f32 {
        let (base, _, _) = self.etchant.spec();
        let conc = if self.concentration < 30.0 { 0.5 } else if self.concentration > 90.0 { 1.1 } else { 1.0 };
        let temp = if (40.0..=55.0).contains(&self.temperature) { 1.0 } else { 0.8 };
        let spray = (self.spray_pressure / 1.5).clamp(0.7, 1.3);
        base * conc * temp * spray
    }
    pub fn etch_time_min(&self) -> f32 {
        self.copper_thickness_um / self.etch_rate()
    }
    /// 结果计算（§10.2）。
    pub fn evaluate(&self) -> EtchResult {
        let time = self.etch_time_min();
        let (_, coeff, _) = self.etchant.spec();
        let side = time * coeff * if self.line_width_um < 200.0 { 1.5 } else { 1.0 };
        let actual = self.line_width_um - 2.0 * side;
        let required = self.copper_thickness_um / self.etch_rate();
        let mut faults = Vec::new();
        if actual <= 0.0 { faults.push("断路（整板报废）".to_string()); }
        else if actual < 0.7 * self.line_width_um { faults.push("线路过细，电阻+50%".to_string()); }
        if time < 0.9 * required { faults.push("欠蚀（短路）".to_string()); }
        if self.concentration > 90.0 { faults.push("过蚀".to_string()); }
        let width_dev = (actual - self.line_width_um).abs() / self.line_width_um;
        let quality = 50.0
            + if width_dev > 0.2 { -30.0 } else { 20.0 }
            + if (40.0..=55.0).contains(&self.temperature) { 10.0 } else { -10.0 };
        EtchResult { time_min: time, side_etch_um: side, actual_width_um: actual,
            quality: (quality as f64).clamp(0.0, 100.0) as f32, faults, etchant_l: Self::ETCHANT_L_PER_BOARD }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EtchResult {
    pub time_min: f32,
    pub side_etch_um: f32,
    pub actual_width_um: f32,
    pub quality: f32,
    pub faults: Vec<String>,
    /// D13：日志逐板打印 etchant_used: 0.5L
    pub etchant_l: f32,
}

/// PCB 等级（§10.4）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PcbGrade { L1, L2, L3, L4 }

impl PcbGrade {
    /// 线宽 mm、层数、蚀刻液、1 板→电子件数（§10.4）
    pub fn spec(self) -> (f32, u8, EtchantKind, u32) {
        match self {
            PcbGrade::L1 => (0.3, 1, EtchantKind::FeCl3, 1),
            PcbGrade::L2 => (0.2, 2, EtchantKind::SulfuricPeroxide, 2),
            PcbGrade::L3 => (0.1, 6, EtchantKind::CopperAmmonia, 4),
            PcbGrade::L4 => (0.05, 8, EtchantKind::CopperAmmonia, 8),
        }
    }
    pub fn product_id(self) -> ItemId {
        ItemId::new(match self {
            PcbGrade::L1 => "electronics_l1", PcbGrade::L2 => "electronics_l2",
            PcbGrade::L3 => "electronics_l3", PcbGrade::L4 => "electronics_l4",
        })
    }
}

/// 光刻机（§10.5）
#[derive(Clone, Debug, PartialEq)]
pub struct LithographyMachine {
    pub id: EntityId,
    pub grade: LithoGrade,
    pub numerical_aperture: f32,
    pub overlay_um: f32,
    pub wear: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LithoGrade { GLine, ILine, KrF, ArF, Euv }

impl LithoGrade {
    /// 波长 nm、分辨率 μm、套刻 μm、阶段（§10.5）
    pub fn spec(self) -> (f32, f32, f32, u8) {
        match self {
            LithoGrade::GLine => (436.0, 1.5, 0.5, 5),
            LithoGrade::ILine => (365.0, 0.8, 0.25, 5),
            LithoGrade::KrF => (248.0, 0.25, 0.1, 6),
            LithoGrade::ArF => (193.0, 0.13, 0.05, 6),
            LithoGrade::Euv => (13.5, 0.007, 0.002, 99), // 预留，砍
        }
    }
    pub fn chip_id(self) -> ItemId {
        ItemId::new(match self {
            LithoGrade::GLine | LithoGrade::ILine => "chip_basic",
            LithoGrade::KrF => "chip_iot",
            LithoGrade::ArF => "chip_hpc",
            LithoGrade::Euv => "chip_hpc",
        })
    }
    /// 分辨率公式 R = k1 × λ / NA（§10.5），k1 取 0.5。
    pub fn resolution(wavelength_nm: f32, na: f32) -> f32 {
        0.5 * wavelength_nm / na / 1000.0 // nm → μm
    }
}

impl LithographyMachine {
    pub fn new(id: EntityId, grade: LithoGrade) -> Self {
        let (_, _, _, _) = grade.spec();
        LithographyMachine { id, grade, numerical_aperture: 0.6, overlay_um: grade.spec().2, wear: 0.0 }
    }
    pub fn actual_resolution_um(&self) -> f32 {
        LithoGrade::resolution(self.grade.spec().0, self.numerical_aperture)
    }
    pub fn can_make(&self, grade: LithoGrade) -> bool {
        self.grade == grade || self.actual_resolution_um() <= grade.spec().1
    }
}

/// 超净车间（§10.5）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanroomGrade { ISO7, ISO5, ISO3, ISO1 }

impl CleanroomGrade {
    /// 颗粒/m³、功耗 kW、阶段（§10.5）
    pub fn spec(self) -> (u32, f32, u8) {
        match self {
            CleanroomGrade::ISO7 => (352_000, 1.0, 4),
            CleanroomGrade::ISO5 => (3_520, 3.0, 5),
            CleanroomGrade::ISO3 => (35, 8.0, 5),
            CleanroomGrade::ISO1 => (0, 15.0, 6),
        }
    }
}

/// 电子系统容器。
#[derive(Clone, Debug, PartialEq)]
pub struct Electronics {
    pub etch_process: Option<EtchProcess>,
    pub litho: Vec<LithographyMachine>,
    pub cleanroom: Option<CleanroomGrade>,
}

impl Electronics {
    pub fn new() -> Self { Electronics { etch_process: None, litho: Vec::new(), cleanroom: None } }
    /// M5 前建造电力总账：工作台 38—43 件 × 4 kWh/件（§14.8）。
    pub const BENCH_KWH_PER_ELECTRONICS: f32 = 4.0;
    /// D5：结算真值补货 38—43（显示预估 28—33）。
    pub const DISPLAY_SHORTFALL: (u32, u32) = (28, 33);
    pub const SETTLED_SHORTFALL: (u32, u32) = (33, 38);
    pub const RESTOCK_TARGET: (u32, u32) = (38, 43);
    /// D14：缺口推算 41—46（恒差 3）。
    pub const GAP_ESTIMATE: (u32, u32) = (41, 46);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn d13_etchant_consumption() {
        let p = EtchProcess {
            etchant: EtchantKind::FeCl3, concentration: 60.0, temperature: 45.0,
            spray_pressure: 1.5, line_width_um: 300.0, copper_thickness_um: 35.0,
        };
        let r = p.evaluate();
        assert_eq!(r.etchant_l, 0.5);
        assert_eq!(EtchProcess::DISPLAY_BATCH_LABEL, 5.0);
        assert!((r.etchant_l * 10.0 - 5.0).abs() < 1e-6); // 5 L/10 块
    }
    #[test]
    fn lithography_resolution() {
        let r = LithoGrade::resolution(436.0, 0.6);
        assert!((r - 0.363).abs() < 0.01);
        assert_eq!(LithoGrade::ILine.spec().1, 0.8);
    }
    #[test]
    fn d5_d14_numbers() {
        assert_eq!(Electronics::DISPLAY_SHORTFALL, (28, 33));
        assert_eq!(Electronics::SETTLED_SHORTFALL, (33, 38));
        assert_eq!(Electronics::RESTOCK_TARGET, (38, 43));
        assert_eq!(Electronics::GAP_ESTIMATE, (41, 46));
    }
}
