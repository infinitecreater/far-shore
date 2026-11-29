//! 农业最小闭环：田块、播种、灌溉、35 天堆肥延迟、60 天收获与留种。
//! 数值取自 v5.2 §5.1—§5.6。

use crate::types::{clamp, ActionError, EntityId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CropKind {
    Bean,
    Wheat,
    Oil,
    Fiber,
    Herb,
    Pyrethrum,
    GreenManure,
}

impl CropKind {
    pub fn label(self) -> &'static str {
        match self {
            CropKind::Bean => "速生豆",
            CropKind::Wheat => "小麦",
            CropKind::Oil => "油料",
            CropKind::Fiber => "纤维",
            CropKind::Herb => "药草",
            CropKind::Pyrethrum => "除虫菊",
            CropKind::GreenManure => "绿肥",
        }
    }
    pub fn seed_id(self) -> &'static str {
        match self {
            CropKind::Bean => "seed_bean",
            CropKind::Wheat => "seed_wheat",
            CropKind::Oil => "seed_oil",
            CropKind::Fiber => "seed_fiber",
            CropKind::Herb => "seed_herb",
            CropKind::Pyrethrum => "seed_pyrethrum",
            CropKind::GreenManure => "seed_green",
        }
    }
    pub fn grow_days(self) -> f32 {
        match self {
            CropKind::Bean => 60.0,
            CropKind::Wheat => 100.0,
            CropKind::Oil => 90.0,
            CropKind::Fiber => 100.0,
            CropKind::Herb => 150.0,
            CropKind::Pyrethrum => 90.0,
            CropKind::GreenManure => 50.0,
        }
    }
    pub fn water_lpd(self) -> f32 {
        match self {
            CropKind::Bean | CropKind::Oil | CropKind::Pyrethrum => 4.0,
            CropKind::Wheat => 5.0,
            _ => 3.0,
        }
    }
    pub fn fert_cost(self) -> f32 {
        match self {
            CropKind::Bean => 15.0,
            CropKind::Wheat => 25.0,
            CropKind::Oil => 20.0,
            CropKind::Fiber => 18.0,
            CropKind::Herb => 22.0,
            CropKind::Pyrethrum => 15.0,
            CropKind::GreenManure => 5.0,
        }
    }
    pub fn yield_food(self) -> f32 {
        match self {
            CropKind::Bean => 40.0,
            CropKind::Wheat => 60.0,
            _ => 0.0,
        }
    }
    pub fn yield_straw(self) -> f32 {
        match self {
            CropKind::Bean => 20.0,
            CropKind::Wheat => 35.0,
            CropKind::Oil => 25.0,
            CropKind::Fiber => 30.0,
            CropKind::Herb => 15.0,
            CropKind::Pyrethrum => 15.0,
            CropKind::GreenManure => 40.0,
        }
    }
    pub fn seed_return(self) -> u32 {
        match self {
            CropKind::Bean | CropKind::GreenManure => 3,
            CropKind::Wheat | CropKind::Oil | CropKind::Herb => 4,
            CropKind::Fiber | CropKind::Pyrethrum => 2,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CropInstance {
    pub kind: CropKind,
    pub days_grown: f32,
    pub health: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingKind {
    Compost,
    BioFertilizer,
    Fertilizer,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PendingEffect {
    pub kind: PendingKind,
    pub due_day: u32,
    pub fertility_delta: f32,
    pub contamination_delta: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plot {
    pub building_id: EntityId,
    pub moisture: f32,
    pub fertility: f32,
    pub contamination: f32,
    pub crop: Option<CropInstance>,
    pub last_crop: Option<CropKind>,
    pub pending: Vec<PendingEffect>,
    pub overwater_days: u32,
    pub overripe_days: u32,
}

impl Plot {
    pub fn new(building_id: EntityId) -> Self {
        // 建田堆肥 10 kg → 初始肥力 30（§5.4）。
        Self {
            building_id,
            moisture: 20.0,
            fertility: 30.0,
            contamination: 0.0,
            crop: None,
            last_crop: None,
            pending: Vec::new(),
            overwater_days: 0,
            overripe_days: 0,
        }
    }

    pub fn plant(&mut self, kind: CropKind) -> Result<(), ActionError> {
        if self.crop.is_some() {
            return Err(ActionError::Invalid("田块已有作物".into()));
        }
        if self.fertility < 5.0 {
            return Err(ActionError::Invalid("肥力低于 5，作物无法生长".into()));
        }
        self.crop = Some(CropInstance {
            kind,
            days_grown: 0.0,
            health: 100.0,
        });
        self.overripe_days = 0;
        Ok(())
    }

    /// 16 m² 根层持水 40 L = moisture 100%。
    pub fn water(&mut self, liters: f32) -> Result<(), ActionError> {
        if liters <= 0.0 {
            return Err(ActionError::Invalid("灌溉量必须为正".into()));
        }
        if self.moisture >= 100.0 {
            return Err(ActionError::Invalid("田块湿度已满".into()));
        }
        self.moisture = clamp(self.moisture + liters / 40.0 * 100.0, 0.0, 100.0);
        Ok(())
    }

    pub fn apply(&mut self, kind: PendingKind, day: u32) {
        let (due, fert, cont) = match kind {
            PendingKind::Compost => (day + 35, 15.0, -5.0),
            PendingKind::BioFertilizer => (day + 8, 8.0, -10.0),
            PendingKind::Fertilizer => (day, 20.0, 8.0),
        };
        self.pending.push(PendingEffect {
            kind,
            due_day: due,
            fertility_delta: fert,
            contamination_delta: cont,
        });
    }

    pub fn ready(&self) -> bool {
        self.crop
            .as_ref()
            .map(|c| c.days_grown >= c.kind.grow_days())
            .unwrap_or(false)
    }

    /// 每日 06:00 结算（§5.3）。返回当天发生的事件文本。
    pub fn daily(&mut self, day: u32, avg_temp: f32) -> Vec<String> {
        let mut events = Vec::new();
        let mut due = Vec::new();
        self.pending.retain(|p| {
            if p.due_day <= day {
                due.push(p.clone());
                false
            } else {
                true
            }
        });
        for p in due {
            self.fertility = clamp(self.fertility + p.fertility_delta, 0.0, 100.0);
            self.contamination = clamp(self.contamination + p.contamination_delta, 0.0, 100.0);
            let name = match p.kind {
                PendingKind::Compost => "堆肥",
                PendingKind::BioFertilizer => "生物肥料",
                PendingKind::Fertilizer => "化肥",
            };
            events.push(format!("{name}生效：肥力 {:+.0}，污染 {:+.0}", p.fertility_delta, p.contamination_delta));
        }

        let crop_water = self.crop.as_ref().map(|c| c.kind.water_lpd()).unwrap_or(0.0);
        self.moisture = clamp(self.moisture - 5.0 - crop_water / 40.0 * 100.0, 0.0, 100.0);
        if self.moisture >= 90.0 {
            self.overwater_days += 1;
            if self.overwater_days >= 3 {
                if let Some(c) = self.crop.as_mut() {
                    c.health = clamp(c.health - 12.0, 0.0, 100.0);
                    events.push("田块积水：作物健康 -12".into());
                }
            }
        } else {
            self.overwater_days = 0;
        }

        if let Some(c) = self.crop.as_mut() {
            if self.moisture < 20.0 {
                c.health = clamp(c.health - 8.0, 0.0, 100.0);
            }
            if self.contamination > 50.0 {
                c.health = clamp(c.health - 5.0, 0.0, 100.0);
            }
            if avg_temp < 0.0 {
                c.health = clamp(c.health - 20.0, 0.0, 100.0);
            }
            let can_grow = avg_temp >= 5.0
                && self.fertility >= 5.0
                && self.moisture >= 20.0
                && c.health > 0.0;
            if can_grow {
                c.days_grown += 1.0;
            } else {
                events.push(format!("停止生长（温度 {avg_temp:.1}°C / 湿度 {:.0}% / 肥力 {:.0}）", self.moisture, self.fertility));
            }
            if c.days_grown >= c.kind.grow_days() {
                self.overripe_days += 1;
                if self.overripe_days > 1 {
                    events.push("成熟未收：产量继续衰减".into());
                }
            }
            if c.health <= 0.0 {
                events.push(format!("{}枯死，请清理田块", c.kind.label()));
            }
        }
        events
    }

    /// 收获结算：返回（主产物 kg、秸秆 kg、留种颗数）。负 fertility/连作/过熟惩罚按 §5.3/§5.6。
    pub fn harvest(&mut self) -> Result<(f32, f32, u32), ActionError> {
        let crop = match self.crop.take() {
            Some(c) => c,
            None => return Err(ActionError::Invalid("田块没有作物".into())),
        };
        if crop.health <= 0.0 {
            self.fertility = clamp(self.fertility - 10.0, 0.0, 100.0);
            self.last_crop = Some(crop.kind);
            return Ok((0.0, 0.0, 0));
        }
        let mut factor = 1.0;
        if self.fertility < 15.0 {
            factor *= 0.5;
        }
        if self.last_crop == Some(crop.kind) {
            factor *= 0.85;
        }
        if self.overripe_days > 1 {
            factor *= (1.0 - 0.1 * (self.overripe_days - 1) as f32).max(0.0);
        }
        let food = crop.kind.yield_food() * factor;
        let straw = crop.kind.yield_straw() * factor;

        let mut seeds = if crop.health >= 50.0 {
            crop.kind.seed_return()
        } else if crop.health >= 20.0 {
            crop.kind.seed_return() / 2
        } else {
            0
        };
        if self.last_crop == Some(crop.kind) {
            seeds = (seeds / 2).max(if seeds > 0 { 1 } else { 0 });
        }
        self.fertility = clamp(self.fertility - crop.kind.fert_cost(), 0.0, 100.0);
        if crop.kind == CropKind::Bean {
            self.fertility = clamp(self.fertility + 5.0, 0.0, 100.0); // 固氮
        }
        self.last_crop = Some(crop.kind);
        self.overripe_days = 0;
        Ok((food, straw, seeds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watering_conversion() {
        let mut p = Plot::new(1);
        p.water(20.0).unwrap();
        assert!((p.moisture - 70.0).abs() < 0.01);
    }

    #[test]
    fn compost_delays_35_days() {
        let mut p = Plot::new(1);
        p.apply(PendingKind::Compost, 10);
        let before = p.fertility;
        p.daily(11, 11.0);
        assert_eq!(p.fertility, before);
        for d in 12..=45 {
            p.daily(d, 11.0);
        }
        assert!(p.fertility >= before + 15.0);
    }

    #[test]
    fn seed_return_halves_when_unhealthy() {
        let mut p = Plot::new(1);
        p.plant(CropKind::Bean).unwrap();
        p.crop.as_mut().unwrap().health = 30.0;
        p.crop.as_mut().unwrap().days_grown = 60.0;
        let (_, _, seeds) = p.harvest().unwrap();
        assert_eq!(seeds, 1);
    }
}
