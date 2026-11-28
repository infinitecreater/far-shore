//! 世界状态与单一写入口（§22.1 / §22.3）。
//!
//! 契约：
//!  1. 所有状态修改必须经过 `World::execute(Command)`；禁止外部直接改字段。
//!  2. `advance_day` 严格按 §22.3 固定顺序结算（06:00）。
//!  3. 每条命令返回 Effect 账本；纯转移命令强制守恒断言。
//!  4. 随机性只来自 (seed, day, id, seq) 的纯 hash，绝不用可变全局 RNG。

use crate::bio::BioIndustry;
use crate::energy::Energy;
use crate::farm::{CropKind, Farm};
use crate::industry::{BiogasState, PowerGrid, Recipe, WaterGrid, WaterSource, WaterSourceKind};
use crate::inventory::{Inventory, ItemRegistry};
use crate::ranch::{ManureWarning, Ranch};
use crate::types::{ActionError, Effect, EntityId, ItemId, RegionId};
use crate::rng::{daily_temperature, hash_day_region, Weather};

use std::collections::BTreeMap;

/// 全局默认种子（可用 --seed 覆盖）。
pub const DEFAULT_SEED: u64 = 0x5A4F_5245_532D_5635;

/// 唯一写入口：所有玩家/机器人/系统动作都表达为 Command。
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// 从源库存转移质量到目标库存（纯转移，守恒）。
    Transfer {
        item: ItemId,
        kg: f32,
        from: StockId,
        to: StockId,
    },
    /// 播种（消耗 1 粒种子）。
    Plant { plot: EntityId, kind: CropKind },
    /// 浇水（消耗农场水罐 L）。
    WaterPlot { plot: EntityId, liters: f32 },
    /// 收获（产物入 cargo/仓库，返还种子）。
    Harvest { plot: EntityId },
    /// 饲喂畜栏。
    FeedPen { pen: EntityId, kg: f32, fortified: bool },
    /// 给畜栏饮水（从水网抽水）。
    WaterPen { pen: EntityId, liters: f32 },
    /// 清理畜栏。
    CleanPen { pen: EntityId },
    /// 运行一个配方（从设备输入缓存扣料、产出到输出缓存）。
    RunRecipe { device: EntityId, recipe: String },
    /// 加水到水网。
    RefillWater { liters: f32 },
    /// 从水网抽水到农场水罐。
    FillFarmTank { liters: f32 },
    /// 空命令（用于推进 tick，不产生效果）。
    Noop,
}

/// 库存位置标签。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StockId {
    Cargo,
    Storage,
    Farm,
    Ranch,
}

/// 事件日志条目。
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub day: u32,
    pub command: String,
    pub result: String,
}

/// 世界状态（M0—M6 全系统的容器）。
#[derive(Clone, Debug)]
pub struct World {
    pub seed: u64,
    pub day: u32,
    pub region: RegionId,
    pub cargo: Inventory,
    pub storage: Inventory,
    pub registry: ItemRegistry,
    pub farm: Farm,
    pub ranch: Ranch,
    pub power: PowerGrid,
    pub water: WaterGrid,
    pub biogas: BiogasState,
    pub bio: BioIndustry,
    pub energy: Energy,
    pub devices: BTreeMap<EntityId, crate::inventory::Device>,
    pub recipes: BTreeMap<String, Recipe>,
    pub events: Vec<Event>,
    /// 累计守恒检查错误（正常应为 0）。
    pub conservation_errors: Vec<String>,
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut registry = ItemRegistry::default();
        registry.fill_placeholders();

        let mut power = PowerGrid::new();
        power.add_battery(crate::industry::Battery::new(EntityId::new(10), 2.0));

        let mut water = WaterGrid::new();
        // 蓄水池（可取水）+ 泵（外部水源，refill 用）。
        water.sources.push(WaterSource {
            id: EntityId::new(20),
            kind: WaterSourceKind::StorageTank,
            stored_l: 500.0,
            capacity_l: 500.0,
        });
        water.sources.push(WaterSource {
            id: EntityId::new(21),
            kind: WaterSourceKind::Pump,
            stored_l: 0.0,
            capacity_l: 500.0,
        });

        let recipes: BTreeMap<String, Recipe> = Recipe::builtin()
            .into_iter().map(|r| (r.id.clone(), r)).collect();
        let mut devices = BTreeMap::new();
        for (i, _) in recipes.iter().enumerate() {
            devices.insert(EntityId::new(100 + i as u32), crate::inventory::Device::new(EntityId::new(100 + i as u32)));
        }

        World {
            seed,
            day: 0,
            region: RegionId(1),
            cargo: Inventory::new(40.0),
            storage: Inventory::new(10_000.0),
            registry,
            farm: Farm::new(),
            ranch: Ranch::new(),
            power,
            water,
            biogas: BiogasState::new(EntityId::new(30)),
            bio: BioIndustry::new(),
            energy: Energy::new(),
            devices,
            recipes,
            events: Vec::new(),
            conservation_errors: Vec::new(),
        }
    }

    /// 当前天气（纯 hash(seed, day, region)）。
    pub fn weather(&self) -> Weather {
        let h = hash_day_region(self.seed, self.day, self.region);
        match h % 4 {
            0 => Weather::Clear, 1 => Weather::Cloudy, 2 => Weather::Rain, _ => Weather::Storm,
        }
    }

    /// 当前温度。
    pub fn temperature(&self) -> f32 {
        daily_temperature(self.weather(), self.day)
    }

    fn stock_mut(&mut self, id: &StockId) -> &mut Inventory {
        match id {
            StockId::Cargo => &mut self.cargo,
            StockId::Storage => &mut self.storage,
            StockId::Farm => unreachable!("farm 水罐不是 Inventory"),
            StockId::Ranch => unreachable!("ranch 饲料不是 Inventory"),
        }
    }

    /// 单一写入口：执行一条命令并记账。绝不允许绕过。
    pub fn execute(&mut self, cmd: Command) -> Result<Effect, ActionError> {
        let label = format!("{cmd:?}");
        let result = self.execute_inner(cmd);
        let text = match &result {
            Ok(e) => format!("ok tags={:?}", e.tags),
            Err(e) => format!("err {e}"),
        };
        self.events.push(Event { day: self.day, command: label, result: text });
        result
    }

    fn execute_inner(&mut self, cmd: Command) -> Result<Effect, ActionError> {
        match cmd {
            Command::Noop => Ok(Effect::default()),

            Command::Transfer { item, kg, from, to } => {
                if from == to { return Ok(Effect::default()); }
                //  Farm/Ranch 是特殊库存，这里只处理 Cargo<->Storage。
                if matches!(from, StockId::Farm | StockId::Ranch) || matches!(to, StockId::Farm | StockId::Ranch) {
                    return Err(ActionError::InvalidState { detail: "Transfer 仅支持 Cargo/Storage".into() });
                }
                let removed = {
                    let src = self.stock_mut(&from);
                    src.remove(&item, kg)?
                };
                let actual = removed.mass_kg;
                let added = self.stock_mut(&to).add(item.clone(), actual, removed.state)?;
                let mut eff = Effect::default();
                eff.mass_delta_kg = -actual + added;
                eff.add_tag("transfer");
                eff.assert_transfer_conserved()?;
                Ok(eff)
            }

            Command::Plant { plot, kind } => {
                self.farm.plant(plot, kind)?;
                Ok(Effect::default().tag("plant"))
            }

            Command::WaterPlot { plot, liters } => {
                self.farm.water_plot(plot, liters)?;
                let mut eff = Effect::default();
                eff.water_delta_l = -liters;
                eff.add_tag("water_plot");
                Ok(eff)
            }

            Command::Harvest { plot } => {
                let y = self.farm.harvest(plot, &mut self.cargo, &mut self.storage, self.day, self.seed)?;
                let mut eff = Effect::default();
                eff.mass_delta_kg = y.mass_kg + y.straw_kg; // 生物量增长（非纯转移）
                eff.add_tag("harvest");
                Ok(eff)
            }

            Command::FeedPen { pen, kg, fortified } => {
                use crate::ranch::FeedKind;
                let kind = if fortified { FeedKind::Fortified } else { FeedKind::Normal };
                self.ranch.feed(pen, kg, kind)?;
                let mut eff = Effect::default();
                eff.mass_delta_kg = -kg;
                eff.add_tag("feed_pen");
                Ok(eff)
            }

            Command::WaterPen { pen, liters } => {
                self.water.withdraw(liters)?;
                self.ranch.water(pen, liters)?;
                let mut eff = Effect::default();
                eff.water_delta_l = -liters;
                eff.add_tag("water_pen");
                Ok(eff)
            }

            Command::CleanPen { pen } => {
                self.ranch.clean(pen)?;
                Ok(Effect::default().tag("clean_pen"))
            }

            Command::RunRecipe { device, recipe } => {
                let r = self.recipes.get(&recipe).cloned()
                    .ok_or_else(|| ActionError::NotFound { what: format!("recipe {recipe}") })?;
                let d = self.devices.get_mut(&device)
                    .ok_or_else(|| ActionError::NotFound { what: format!("device {device}") })?;
                d.process(&r)
            }

            Command::RefillWater { liters } => {
                let got = self.water.refill(liters);
                let mut eff = Effect::default();
                eff.water_delta_l = got;
                eff.add_tag("refill_water");
                Ok(eff)
            }

            Command::FillFarmTank { liters } => {
                self.water.withdraw(liters)?;
                self.farm.water_tank += liters;
                let mut eff = Effect::default();
                eff.water_delta_l = -liters;
                eff.add_tag("fill_farm_tank");
                Ok(eff)
            }
        }
    }

    /// 06:00 固定结算顺序（§22.3）。顺序不可调整 —— D1—D14 依赖此顺序。
    /// 返回当日汇总账本。
    pub fn advance_day(&mut self) -> Effect {
        let mut total = Effect::default();
        let weather = self.weather();
        let temp = self.temperature();

        // 1) 生物反应器（先于电力，产出与染菌在当日生效）
        let bio_events = self.bio.advance_day(&mut self.storage, weather);
        for e in bio_events { total.add_tag(format!("bio:{e}")); }

        // 2) 电力/沼气：先推进沼气池，再结算电网
        let manure = self.ranch.pens.iter().map(|p| p.manure).sum::<f32>();
        self.biogas.advance_day(manure);
        let gas_kwh = self.biogas.daily_kwh();
        let power_eff = self.power.settle_day(weather, gas_kwh, 0.0);
        total.energy_delta_kwh += power_eff.energy_delta_kwh;
        if self.power.brownout { total.add_tag("brownout"); }

        // 3) 水网需求（农业 + 畜牧），缺水记录在账本
        let farm_water_l = self.farm.plots.iter().map(|p| p.moisture / 2.5).sum::<f32>();
        let ranch_water_l = self.ranch.pens.iter()
            .map(|p| p.kind.spec().2).sum::<f32>();
        let demand = farm_water_l + ranch_water_l;
        if self.water.withdraw(demand.min(self.water.total_l())).is_err() {
            total.add_tag("water_shortage");
        }
        total.water_delta_l -= demand;

        // 4) 农业结算
        self.farm.advance_day(self.day, weather, temp, self.seed);

        // 5) 畜牧结算（粪肥溢出警告）
        let warning: ManureWarning = self.ranch.advance_day();
        match warning {
            ManureWarning::Yellow => total.add_tag("manure_yellow"),
            ManureWarning::Red => total.add_tag("manure_red"),
            ManureWarning::None => {}
        }

        // 6) 能源系统（核/离心/辐射）
        for r in &mut self.energy.reactors { r.advance_day(); }

        // 7) 设备工艺（逐一跑配方，缺料则跳过）
        let dev_ids: Vec<EntityId> = self.devices.keys().copied().collect();
        for id in dev_ids {
            let recipe_ids: Vec<String> = self.recipes.keys().cloned().collect();
            for rid in recipe_ids {
                if let Some(d) = self.devices.get_mut(&id) {
                    let r = &self.recipes[&rid];
                    if d.process(r).is_ok() { total.add_tag(format!("process:{rid}")); break; }
                }
            }
        }

        self.day += 1;
        total.add_tag(format!("day:{}", self.day));
        total
    }

    /// 快照关键状态（用于确定性对拍）。
    pub fn snapshot(&self) -> String {
        format!(
            "day={} cargo={:.3} storage={:.3} farmwater={:.3} water={:.3} stored_kwh={:.3} \
             brownout={} bio_reactors={} manure_red={}",
            self.day, self.cargo.total_kg(), self.storage.total_kg(), self.farm.water_tank,
            self.water.total_l(), self.power.stored_kwh, self.power.brownout,
            self.bio.reactors.len(),
            matches!(self.ranch.advance_day_warning_peek(), ManureWarning::Red)
        )
    }
}

/// 为快照提供只读粪肥警告，避免 advance_day 副作用。
impl Ranch {
    pub fn advance_day_warning_peek(&self) -> ManureWarning {
        let max_manure = self.pens.iter().map(|p| p.manure).fold(0.0f32, f32::max);
        if max_manure >= 50.0 { ManureWarning::Red }
        else if max_manure >= 40.0 { ManureWarning::Yellow }
        else { ManureWarning::None }
    }
}
