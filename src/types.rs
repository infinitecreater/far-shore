//! 公共类型 —— 设计文档 §2.4 / §3.1 / §22
//! 所有 ID、坐标、错误与效果类型集中在此，系统间只读引用。

use std::fmt;

/// 实体 ID（地块/设备/仓库/机器人等）。0 保留为「无」。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityId(pub u32);

impl EntityId {
    pub const NONE: EntityId = EntityId(0);
    pub fn new(id: u32) -> Self {
        debug_assert!(id != 0, "EntityId 0 保留为 NONE");
        EntityId(id)
    }
    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{}", self.0)
    }
}

/// 物品 ID —— 数据驱动，字符串键对应 data/items.ron
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub String);

impl ItemId {
    pub fn new(s: impl Into<String>) -> Self {
        ItemId(s.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 逻辑坐标。1 格 = 1 m，层高 4 m，y ∈ -3..=8（§2.4 / §14.1）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GridPos {
    pub x: i32,
    pub y: i16,
    pub z: i32,
}

impl GridPos {
    pub fn new(x: i32, y: i16, z: i32) -> Self {
        GridPos { x, y, z }
    }
    /// 曼哈顿距离（含 Y 层，跨层 +15%/层 由上层逻辑处理）。
    pub fn manhattan(&self, other: &GridPos) -> u32 {
        (self.x - other.x).unsigned_abs()
            + (self.z - other.z).unsigned_abs()
            + (self.y - other.y).unsigned_abs() as u32
    }
}

/// 区域 ID（污染/天气按区域哈希，§22.2）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RegionId(pub u16);

/// 相态（§3.1）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Solid,
    Liquid,
    Gas,
    Virtual,
}

/// 物品类别（§3.1）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemCategory {
    Consumable,
    Agricultural,
    Animal,
    Industrial,
    Bio,
    Medical,
    Equipment,
    Quest,
    Virtual,
    Chemical,
}

/// 物品标签（§3.1），也是任意合成官能团匹配的基础。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemTag {
    Food, Water, Feed, Fertilizer, Seed, Electronics, SparePart,
    Strain, Tool, RobotPart, BuildMaterial, Medical, Quest, Virtual,
    Acid, Base, Oxidizer, Reducer, Fuel, Solvent, Catalyst, Nutrient,
    Structural, Conductive, Toxic, Inert, Ore, Metal, Polymer, Ceramic,
}

/// 堆叠规则（§3.1）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StackRule {
    Mass { max_kg: f32 },
    Count { max: u32, unit_mass_kg: f32 },
    Unique,
}

/// 容器规则（水袋/罐/菌种冷藏槽）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContainerRule {
    Liquid { max_l: f32 },
    Strains { slots: u8 },
    None,
}

/// 故意难度契约（§26.8）。displayed 乐观/取整，settled 唯一真值。
#[derive(Clone, Debug)]
pub struct IntentionalDifficulty<T> {
    pub id: &'static str,
    pub displayed_value: T,
    pub settled_value: T,
    pub discovery_hint: &'static str,
}

/// 统一错误类型（§16.2 / §5.4 / §22.1）。
#[derive(Clone, Debug, PartialEq)]
pub enum ActionError {
    NoTool,
    NoWater,
    NoSeed,
    StorageFull { available_kg: f32, required_kg: f32 },
    PathBlocked,
    BatteryLow { current_kwh: f32, required_kwh: f32 },
    SensorUnavailable,
    Overload { current_kg: f32, limit_kg: f32 },
    NoMaterial { item: String, need: f32, have: f32 },
    NotFound { what: String },
    InvalidState { detail: String },
    ConservationViolation { detail: String },
    CapacityExceeded { detail: String },
    NotReady,
    Drought,
    Pest,
}

impl fmt::Display for ActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActionError::NoTool => write!(f, "缺少工具"),
            ActionError::NoWater => write!(f, "无水"),
            ActionError::NoSeed => write!(f, "无种子"),
            ActionError::StorageFull { available_kg, required_kg } =>
                write!(f, "仓储已满: 需 {required_kg:.2} kg, 余 {available_kg:.2} kg"),
            ActionError::PathBlocked => write!(f, "路径阻塞"),
            ActionError::BatteryLow { current_kwh, required_kwh } =>
                write!(f, "电量不足: 需 {required_kwh:.2} kWh, 余 {current_kwh:.2} kWh"),
            ActionError::SensorUnavailable => write!(f, "传感器不可用"),
            ActionError::Overload { current_kg, limit_kg } =>
                write!(f, "超载: {current_kg:.1}/{limit_kg:.1} kg"),
            ActionError::NoMaterial { item, need, have } =>
                write!(f, "缺料 {item}: 需 {need:.2}, 有 {have:.2}"),
            ActionError::NotFound { what } => write!(f, "未找到 {what}"),
            ActionError::InvalidState { detail } => write!(f, "状态非法: {detail}"),
            ActionError::ConservationViolation { detail } => write!(f, "守恒违反: {detail}"),
            ActionError::CapacityExceeded { detail } => write!(f, "超出容量: {detail}"),
            ActionError::NotReady => write!(f, "未就绪"),
            ActionError::Drought => write!(f, "干旱"),
            ActionError::Pest => write!(f, "虫害"),
        }
    }
}

/// 命令执行效果 —— §22.1 守恒断言的账本。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    /// 质量变化（源为负、目标为正；纯转移总和应为 0）。
    pub mass_delta_kg: f32,
    /// 能量变化（发电为正、耗电为负）。
    pub energy_delta_kwh: f32,
    /// 水量变化（L）。
    pub water_delta_l: f32,
    /// 元素变化（16 元素，§3.4），纯转移总和应为 0。
    pub element_delta: [f32; 16],
    /// 机器人动作耗费（kWh）。
    pub robot_action_kwh: f32,
    /// 说明标签，写入事件日志。
    pub tags: Vec<String>,
}

impl Effect {
    /// 构建器风格：消费 self 并返回（用于链式调用）。
    pub fn tag(mut self, s: impl Into<String>) -> Self {
        self.tags.push(s.into());
        self
    }
    /// 就地追加标签（避免移动所有权）。
    pub fn add_tag(&mut self, s: impl Into<String>) {
        self.tags.push(s.into());
    }
    /// 纯转移命令：质量/元素净变化必须为 0。
    pub fn assert_transfer_conserved(&self) -> Result<(), ActionError> {
        const EPS: f32 = 1e-3;
        if self.mass_delta_kg.abs() > EPS {
            return Err(ActionError::ConservationViolation {
                detail: format!("质量净变化 {:.6} kg", self.mass_delta_kg),
            });
        }
        for (i, d) in self.element_delta.iter().enumerate() {
            if d.abs() > EPS {
                return Err(ActionError::ConservationViolation {
                    detail: format!("元素 {i} 净变化 {:.6}", d),
                });
            }
        }
        Ok(())
    }
}

/// 元素索引（§3.4 顺序）：Fe Al Cu Ti C Si S P Cl H O N Na K Ca Mg
pub const ELEMENT_NAMES: [&str; 16] = [
    "Fe", "Al", "Cu", "Ti", "C", "Si", "S", "P", "Cl", "H", "O", "N", "Na", "K", "Ca", "Mg"];

pub fn element_index(name: &str) -> Option<usize> {
    ELEMENT_NAMES.iter().position(|n| *n == name)
}

/// 快进/时间口径常量（§2.1 / §26.1）。清醒 12 min/天，休眠 2.0 s/天。
pub const AWAKE_REAL_SECONDS_PER_DAY: f32 = 720.0;
pub const DORMANCY_REAL_SECONDS_PER_DAY: f32 = 2.0; // D1：可调，但 tick 不压缩
pub const ROBOT_TICK_HZ: u32 = 10;
pub const TICKS_PER_GAME_DAY: u32 = 24 * 60 * 6; // 10 Hz → 8640? 见下
/// 文档 §26.1 明确 7200 tick/游戏日（每 tick 0.2 游戏分钟，10 Hz × 720 s）。
pub const TICKS_PER_GAME_DAY_AWAKE: u32 = 7200;

/// 将 0..100 夹取。
pub fn clamp01_100(v: f32) -> f32 {
    v.clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effect_transfer_conservation() {
        let mut e = Effect::default();
        e.mass_delta_kg = -5.0 + 5.0;
        e.element_delta[0] = -1.0 + 1.0;
        assert!(e.assert_transfer_conserved().is_ok());
        e.mass_delta_kg = 0.5;
        assert!(e.assert_transfer_conserved().is_err());
    }
    #[test]
    fn grid_pos_distance() {
        let a = GridPos::new(0, 0, 0);
        let b = GridPos::new(3, 1, 4);
        assert_eq!(a.manhattan(&b), 8);
    }
}
