//! Headless 模拟器（§22.3 / §22.6）：跑 N 天，输出逐日账本，验证确定性。

use crate::world::{Command, World, DEFAULT_SEED};
use crate::farm::CropKind;
use crate::types::EntityId;

/// 单日账本行（可导出 CSV）。
#[derive(Clone, Debug, PartialEq)]
pub struct DayRow {
    pub day: u32,
    pub weather: String,
    pub temp_c: f32,
    pub cargo_kg: f32,
    pub storage_kg: f32,
    pub farm_water_l: f32,
    pub water_l: f32,
    pub stored_kwh: f32,
    pub brownout: bool,
    pub manure: f32,
    pub snapshot: String,
}

impl DayRow {
    pub fn csv_header() -> &'static str {
        "day,weather,temp_c,cargo_kg,storage_kg,farm_water_l,water_l,stored_kwh,brownout,manure_kg,snapshot"
    }
    pub fn csv(&self) -> String {
        format!("{},{},{:.2},{:.3},{:.3},{:.2},{:.2},{:.3},{}, {:.2},{}",
            self.day, self.weather, self.temp_c, self.cargo_kg, self.storage_kg,
            self.farm_water_l, self.water_l, self.stored_kwh, self.brownout,
            self.manure, self.snapshot)
    }
}

/// 模拟配置。
#[derive(Clone, Debug)]
pub struct SimConfig {
    pub seed: u64,
    pub days: u32,
    /// 是否执行演示动作（播种/浇水/饲喂），否则纯空转验证环境。
    pub demo_actions: bool,
}

impl Default for SimConfig {
    fn default() -> Self {
        SimConfig { seed: DEFAULT_SEED, days: 60, demo_actions: true }
    }
}

/// 模拟报告。
#[derive(Clone, Debug)]
pub struct SimReport {
    pub rows: Vec<DayRow>,
    pub conservation_errors: usize,
    pub command_errors: usize,
    pub final_snapshot: String,
}

/// 运行确定性模拟。
pub fn run(config: &SimConfig) -> SimReport {
    let mut world = World::new(config.seed);
    let mut rows = Vec::new();
    for _ in 0..config.days {
        let day = world.day + 1;

        if config.demo_actions {
            // 演示动作：只发合法命令（避免预期失败污染命令错误计数）。
            // 每天补农场水罐 40 L（保证浇水可用）。
            if world.farm.water_tank < 40.0 {
                let _ = world.execute(Command::FillFarmTank { liters: 40.0 });
            }
            // 找一块空地播种速生豆，并浇水。
            let empty = world.farm.plots.iter()
                .find(|p| p.crop.is_none())
                .map(|p| p.id);
            if let Some(plot) = empty {
                let _ = world.execute(Command::Plant { plot, kind: CropKind::Bean });
                let _ = world.execute(Command::WaterPlot { plot, liters: 20.0 });
            }
            // 畜栏：饲料足够时定量饲喂 + 每 3 天清理；无水时从水网补水。
            let pens: Vec<EntityId> = world.ranch.pens.iter().map(|p| p.id).collect();
            for pen_id in pens {
                if world.ranch.feed_stock >= 5.0 {
                    let _ = world.execute(Command::FeedPen { pen: pen_id, kg: 5.0, fortified: false });
                }
                let need_water = world.ranch.pens.iter()
                    .find(|p| p.id == pen_id).map(|p| p.water < 50.0).unwrap_or(false);
                if need_water && world.water.total_l() >= 20.0 {
                    let _ = world.execute(Command::WaterPen { pen: pen_id, liters: 20.0 });
                }
                if day % 3 == 0 {
                    let _ = world.execute(Command::CleanPen { pen: pen_id });
                }
            }
        }

        let eff = world.advance_day();
        let weather = world.weather();
        let manure = world.ranch.pens.iter().map(|p| p.manure).fold(0.0f32, f32::max);
        rows.push(DayRow {
            day,
            weather: format!("{weather:?}"),
            temp_c: world.temperature(),
            cargo_kg: world.cargo.total_kg(),
            storage_kg: world.storage.total_kg(),
            farm_water_l: world.farm.water_tank,
            water_l: world.water.total_l(),
            stored_kwh: world.power.stored_kwh,
            brownout: world.power.brownout,
            manure,
            snapshot: format!("{}|energy={:.3}|water={:.3}",
                world.snapshot(), eff.energy_delta_kwh, eff.water_delta_l),
        });
    }

    let command_errors = world.events.iter().filter(|e| e.result.starts_with("err")).count();
    SimReport {
        rows,
        conservation_errors: world.conservation_errors.len(),
        command_errors,
        final_snapshot: world.snapshot(),
    }
}

/// 确定性对拍：相同 seed 跑两次，最终快照必须一致。
pub fn deterministic(seed: u64, days: u32) -> bool {
    let cfg = SimConfig { seed, days, demo_actions: true };
    let a = run(&cfg);
    let b = run(&cfg);
    a.final_snapshot == b.final_snapshot && a.rows == b.rows
}
