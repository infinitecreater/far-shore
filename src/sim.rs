//! 时间、天气、电力（v5.2 §2.1—§2.2 / §22.3）。
//! 清醒时 1 游戏日 = 现实 720 秒；每日 06:00 结算。

use crate::types::{hash64, clamp};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weather {
    Clear,
    Cloudy,
    Rain,
    Storm,
}

impl Weather {
    pub fn factor(self) -> f32 {
        match self {
            Weather::Clear => 1.0,
            Weather::Cloudy => 0.5,
            Weather::Rain => 0.2,
            Weather::Storm => 0.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Weather::Clear => "晴",
            Weather::Cloudy => "多云",
            Weather::Rain => "雨",
            Weather::Storm => "风暴",
        }
    }
    pub fn avg_temp(self) -> f32 {
        match self {
            Weather::Clear | Weather::Cloudy => 11.0,
            Weather::Rain => 8.0,
            Weather::Storm => 6.5,
        }
    }
}

/// 晴 50 / 多云 25 / 雨 20 / 风暴 5（§2.2）。
pub fn weather_for(seed: u64, day: u32) -> Weather {
    match hash64(seed, day as u64, 0x5EED) % 100 {
        0..=49 => Weather::Clear,
        50..=74 => Weather::Cloudy,
        75..=94 => Weather::Rain,
        _ => Weather::Storm,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimClock {
    pub day: u32,
    /// 游戏内分钟，起点为第 1 天 06:00 = 360；跨过次日 06:00（1800）时结算。
    pub minute: f32,
    /// 1.0 = 12 分钟现实时间过 1 游戏日。
    pub speed: f32,
    pub paused: bool,
}

impl Default for SimClock {
    fn default() -> Self {
        Self {
            day: 1,
            minute: 360.0,
            speed: 1.0,
            paused: false,
        }
    }
}

impl SimClock {
    /// 扩展点：独立推进时钟（当前由 World::tick 直接更新 minute）。
    #[allow(dead_code)]
    pub fn advance(&mut self, real_seconds: f32) -> u32 {
        if self.paused {
            return 0;
        }
        self.minute += real_seconds * 2.0 * self.speed; // 1440 游戏分钟 / 720 现实秒
        let mut days = 0;
        while self.minute >= 1800.0 {
            self.minute -= 1440.0;
            self.day += 1;
            days += 1;
        }
        days
    }

    pub fn hour(&self) -> f32 {
        (self.minute % 1440.0) / 60.0
    }

    pub fn is_night(&self) -> bool {
        let h = self.hour();
        h < 6.0 || h >= 19.0
    }

    pub fn clock_text(&self) -> String {
        let h = self.hour() as u32;
        let m = ((self.hour() - h as f32) * 60.0) as u32;
        format!("第 {} 天  {:02}:{:02}", self.day, h, m)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PowerGrid {
    pub stored_kwh: f32,
    pub capacity_kwh: f32,
    pub supply_kwh: f32,
    pub demand_kwh: f32,
    pub demand_kw: f32,
    pub blackout: bool,
}

impl Default for PowerGrid {
    fn default() -> Self {
        // 初始 2×2 kWh，78% 充电 → 可用 3.12 kWh（§2.2）。
        Self {
            stored_kwh: 3.12,
            capacity_kwh: 4.0,
            supply_kwh: 0.0,
            demand_kwh: 0.0,
            demand_kw: 0.0,
            blackout: false,
        }
    }
}

impl PowerGrid {
    /// 低温冷藏 1.2 kWh + 充电桩 0.8 kWh = 2.0 kWh/天基线。
    pub const LIFE_SUPPORT_KWH: f32 = 2.0;

    pub fn settle(&mut self, generation: f32, consumption: f32, demand_kw: f32) -> String {
        self.supply_kwh = generation;
        self.demand_kwh = consumption;
        self.demand_kw = demand_kw;
        let net = generation - consumption;
        self.stored_kwh = clamp(self.stored_kwh + net, 0.0, self.capacity_kwh);
        self.blackout = net < 0.0 && self.stored_kwh <= 0.0;
        if self.blackout {
            "电力耗尽：冷藏/充电设备降级".into()
        } else {
            format!(
                "电力结算：+{generation:.2} / -{consumption:.2} kWh，电池 {:.2} kWh",
                self.stored_kwh
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_day_is_720_real_seconds() {
        let mut c = SimClock::default();
        assert_eq!(c.advance(720.0), 1);
        assert_eq!(c.day, 2);
        assert!((c.minute - 360.0).abs() < 0.01);
    }

    #[test]
    fn weather_distribution_is_deterministic() {
        assert_eq!(weather_for(7, 12), weather_for(7, 12));
    }
}
