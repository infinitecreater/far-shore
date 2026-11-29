//! 世界状态与唯一写入口 World::execute（v5.2 §22.1）。
//! 所有系统间写操作都走 Command：前置检查 → 扣源 → 加目标 → 守恒断言 → 事件日志。

use crate::build::{validate_placement, BuildingInstance, LanderPart};
use crate::collision;
use crate::data::Defs;
use crate::farm::{CropKind, PendingKind, Plot};
use crate::inventory::Inventory;
use crate::player::Player;
use crate::sim::{weather_for, PowerGrid, SimClock, Weather};
use crate::types::{clamp, terrain_at, water_at, ActionError, EntityId, GridPos, TerrainCell};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 玩家背包容量（§7）：40 kg，水袋 20 L。
pub const BACKPACK_CAPACITY_KG: f32 = 40.0;
/// 扩展点：水袋容量（当前初始 20 L 直接写入背包）。
#[allow(dead_code)]
pub const WATER_BAG_L: f32 = 20.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LogEntry {
    pub day: u32,
    pub text: String,
    /// 0=信息 1=警告 2=好消息
    pub kind: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Stats {
    pub mined_kg: f32,
    pub harvested_food_kg: f32,
    pub watered_liters: f32,
    pub built: u32,
    pub dismantled: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    /// 当前暴露给玩家的阶段：M2 已解锁堆肥箱/水泵/采矿台。
    pub stage: u8,
    pub clock: SimClock,
    /// 着陆舱货舱（原型简化为大容量共享池）。
    pub inventory: Inventory,
    /// 玩家随身背包 40 kg；随身水袋 20 L 用其中的 water 条目表示。
    #[serde(default = "default_backpack")]
    pub backpack: Inventory,
    pub power: PowerGrid,
    pub water_tank_liters: f32,
    pub terrain_cache: HashMap<(i32, i32), TerrainCell>,
    pub buildings: Vec<BuildingInstance>,
    pub occupancy: HashMap<(i32, i16, i32), EntityId>,
    pub plots: HashMap<EntityId, Plot>,
    /// 种子不占背包质量，也不腐烂（§5.6）。
    pub seeds: HashMap<String, u32>,
    pub dismantled_parts: Vec<String>,
    pub player: Player,
    pub log: Vec<LogEntry>,
    pub next_id: EntityId,
    pub stats: Stats,
}

fn default_backpack() -> Inventory {
    Inventory::new(BACKPACK_CAPACITY_KG)
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub text: String,
    pub kind: u8,
}

impl Effect {
    pub fn ok(text: impl Into<String>) -> Self {
        Self { text: text.into(), kind: 2 }
    }
    pub fn info(text: impl Into<String>) -> Self {
        Self { text: text.into(), kind: 0 }
    }
}

#[derive(Clone, Debug)]
pub enum Command {
    Place { def_id: String, pos: GridPos, rotation: u8 },
    Remove { id: EntityId },
    Mine { pos: GridPos, kg: f32 },
    /// 在水域岸边取水（装进随身水袋）。
    CollectWater { pos: GridPos },
    /// 在着陆舱附近把背包物资转存货舱。
    Stash,
    Plant { building_id: EntityId, crop: CropKind },
    Water { building_id: EntityId, liters: f32 },
    Harvest { building_id: EntityId },
    ApplyCompost { building_id: EntityId },
    RefillTank { liters: f32 },
    Eat { kg: f32 },
    Drink { liters: f32 },
    Rest { hours: f32 },
    DismantleLander { part_id: String },
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut w = Self {
            seed,
            stage: 2,
            clock: SimClock::default(),
            // 原货舱 + 改造货舱的共享池（原型简化，§7.3）。
            inventory: Inventory::new(1200.0),
            backpack: default_backpack(),
            power: PowerGrid::default(),
            water_tank_liters: 200.0,
            terrain_cache: HashMap::new(),
            buildings: Vec::new(),
            occupancy: HashMap::new(),
            plots: HashMap::new(),
            seeds: HashMap::new(),
            dismantled_parts: Vec::new(),
            player: Player::default(),
            log: Vec::new(),
            next_id: 1,
            stats: Stats::default(),
        };
        w.seed_initial_state();
        w
    }

    fn seed_initial_state(&mut self) {
        // §23 M0：初始 60 口粮 / 120 秸秆 / 110 饲料 / 40 堆肥 / 8—12 备件 / 水袋 20 L。
        // 初始物资在货舱（§7）；水袋 20 L 为随身装备放进背包。
        let _ = self.inventory.add("food", 60.0, 1);
        let _ = self.inventory.add("straw", 120.0, 1);
        let _ = self.inventory.add("feed", 110.0, 1);
        let _ = self.inventory.add("compost", 40.0, 1);
        let _ = self.inventory.add("fiber", 10.0, 1);
        let _ = self.inventory.add("spare_part", 5.0, 1); // 10 个 × 0.5 kg
        let _ = self.backpack.add("water", 20.0, 1);
        self.seeds.insert("seed_bean".into(), 6); // §5.6 速生豆初始 6 颗

        // 预置方块：着陆舱、4 块柔性太阳能毯、储水罐。
        let presets: &[(&str, i32, i32)] = &[
            ("lander", -4, -4),
            ("solar_blanket", 2, -3),
            ("solar_blanket", 5, -3),
            ("solar_blanket", 2, 0),
            ("solar_blanket", 5, 0),
            ("water_tank", -7, 1),
        ];
        // 预置建筑按 RON 定义尺寸生成，不消耗库存。
        for (def_id, x, z) in presets {
            let def_id = *def_id;
            if self.spawn_preset(def_id, *x, *z).is_some() {
                self.log.push(LogEntry {
                    day: self.clock.day,
                    text: format!("预置方块：{} ({x},{z})", def_id),
                    kind: 0,
                });
            }
        }
        self.log.push(LogEntry {
            day: self.clock.day,
            text: "FS-01 着陆。目标：拆解着陆舱 → 建田 → 灌溉 → 休眠 60 天收获。".into(),
            kind: 2,
        });
    }

    fn spawn_preset(&mut self, def_id: &str, x: i32, z: i32) -> Option<EntityId> {
        // 尺寸在此处硬编码是为了避免预置阶段依赖 Defs（存档/测试也需要）。
        let (w, d) = match def_id {
            "lander" => (4, 4),
            "field" => (4, 4),
            "water_tank" | "solar_blanket" => (2, 2),
            _ => (1, 1),
        };
        let id = self.next_id;
        self.next_id += 1;
        let b = BuildingInstance {
            id,
            def_id: def_id.to_string(),
            x,
            z,
            y: 0,
            w,
            d,
        };
        for cell in b.cells() {
            self.occupancy.insert(cell.full_key(), id);
        }
        self.buildings.push(b);
        Some(id)
    }

    /// 唯一写入口。
    pub fn execute(&mut self, cmd: Command, defs: &Defs) -> Result<Effect, ActionError> {
        let effect = match cmd {
            Command::Place { def_id, pos, rotation } => self.place(def_id, pos, rotation, defs)?,
            Command::Remove { id } => self.remove(id, defs)?,
            Command::Stash => self.stash()?,
            Command::Mine { pos, kg } => self.mine(pos, kg)?,
            Command::CollectWater { pos } => self.collect_water(pos)?,
            Command::Plant { building_id, crop } => self.plant(building_id, crop)?,
            Command::Water { building_id, liters } => self.water(building_id, liters)?,
            Command::Harvest { building_id } => self.harvest(building_id)?,
            Command::ApplyCompost { building_id } => self.apply_compost(building_id)?,
            Command::RefillTank { liters } => self.refill_tank(liters)?,
            Command::Eat { kg } => self.eat(kg)?,
            Command::Drink { liters } => self.drink(liters)?,
            Command::Rest { hours } => self.rest(hours)?,
            Command::DismantleLander { part_id } => self.dismantle_lander(part_id, defs)?,
        };
        debug_assert!(
            self.invariants().is_ok(),
            "守恒断言失败: {:?}",
            self.invariants()
        );
        self.push_log(effect.text.clone(), effect.kind);
        Ok(effect)
    }

    /// 取用物资：先扣随身背包，不足部分从货舱补（§7 取货优先级）。
    fn take(&mut self, id: &str, mass: f32) -> Result<(), ActionError> {
        let from_pack = self.backpack.mass_of(id).min(mass);
        let from_cargo = mass - from_pack;
        if from_pack > 0.0 && !self.backpack.has(id, from_pack) {
            return Err(ActionError::Insufficient { id: id.to_string(), have: self.backpack.mass_of(id), need: from_pack });
        }
        if from_cargo > 0.0 && !self.inventory.has(id, from_cargo) {
            return Err(ActionError::Insufficient {
                id: id.to_string(),
                have: self.inventory.mass_of(id),
                need: from_cargo,
            });
        }
        if from_pack > 0.0 {
            self.backpack.remove(id, from_pack)?;
        }
        if from_cargo > 0.0 {
            self.inventory.remove(id, from_cargo)?;
        }
        Ok(())
    }

    /// 总持有量（背包 + 货舱）。
    pub fn total_of(&self, id: &str) -> f32 {
        self.backpack.mass_of(id) + self.inventory.mass_of(id)
    }

    /// 存入物资：优先背包，装满后溢出到货舱；都放不下则整批拒绝。
    fn store(&mut self, id: &str, mass: f32) -> Result<(), ActionError> {
        let pack_free = (self.backpack.capacity_kg - self.backpack.total_mass()).max(0.0);
        let to_pack = mass.min(pack_free);
        let to_cargo = mass - to_pack;
        if to_pack > 0.0 {
            self.backpack.add(id, to_pack, self.next_id)?;
        }
        if to_cargo > 0.0 {
            self.inventory.add(id, to_cargo, self.next_id)?;
        }
        Ok(())
    }

    /// 把背包全部物资转进着陆舱货舱；需靠近着陆舱。
    fn stash(&mut self) -> Result<Effect, ActionError> {
        if !self.near_lander() {
            return Err(ActionError::Invalid("需靠近着陆舱才能转存背包".into()));
        }
        let kinds: Vec<String> = self.backpack.items.keys().cloned().collect();
        let mut moved = 0.0;
        for kind in kinds {
            let mass = self.backpack.mass_of(&kind);
            if mass <= 0.0 {
                continue;
            }
            self.inventory.add(&kind, mass, self.next_id)?;
            self.backpack.remove(&kind, mass)?;
            moved += mass;
        }
        self.next_id += 1;
        Ok(Effect::ok(format!("转存 {moved:.1} kg → 着陆舱货舱")))
    }

    fn place(&mut self, def_id: String, pos: GridPos, rotation: u8, defs: &Defs) -> Result<Effect, ActionError> {
        let def = defs
            .buildings
            .get(&def_id)
            .ok_or_else(|| ActionError::NotFound(def_id.clone()))?
            .clone();
        validate_placement(&def, pos, rotation, self.stage, defs, &self.occupancy)?;
        // 水面不可建造（矿脉等已占优先级的格子不算水域）。
        let (pw, pd) = if rotation % 2 == 0 { (def.w, def.d) } else { (def.d, def.w) };
        for dx in 0..pw as i32 {
            for dz in 0..pd as i32 {
                if water_at(self.seed, pos.x + dx, pos.z + dz) {
                    return Err(ActionError::Invalid("水面不可建造".into()));
                }
            }
        }
        // 不能把方块盖在玩家身上（三维体积相交）。
        let probe = BuildingInstance::new(self.next_id, &def, pos, rotation);
        if collision::overlaps_instance(
            self.seed,
            &probe,
            self.player.x,
            self.player.z,
            self.player.height,
            collision::PLAYER_BODY_H,
        ) {
            return Err(ActionError::Invalid("玩家正站在目标位置，无法建造".into()));
        }
        for cost in &def.cost {
            if self.total_of(&cost.id) + 1e-5 < cost.amount {
                return Err(ActionError::Insufficient {
                    id: defs.item_name(&cost.id).to_string(),
                    have: self.total_of(&cost.id),
                    need: cost.amount,
                });
            }
        }
        for cost in &def.cost {
            self.take(&cost.id, cost.amount)?;
        }
        let id = self.next_id;
        self.next_id += 1;
        let b = BuildingInstance::new(id, &def, pos, rotation);
        for cell in b.cells() {
            self.occupancy.insert(cell.full_key(), id);
        }
        if def_id == "field" {
            self.plots.insert(id, Plot::new(id));
        }
        self.stats.built += 1;
        self.buildings.push(b);
        Ok(Effect::ok(format!("建造 {} → ({}, {}, y={})", def.name, pos.x, pos.y, pos.z)))
    }

    fn remove(&mut self, id: EntityId, defs: &Defs) -> Result<Effect, ActionError> {
        let idx = self.buildings.iter().position(|b| b.id == id).ok_or(ActionError::NotFound(id.to_string()))?;
        let b = self.buildings[idx].clone();
        if b.def_id == "lander" {
            return Err(ActionError::Invalid("着陆舱必须逐件拆解（按 E 打开拆解面板）".into()));
        }
        let def = defs.buildings.get(&b.def_id).ok_or_else(|| ActionError::NotFound(b.def_id.clone()))?;
        for cost in &def.cost {
            // 拆除回收的材料回货舱，由玩家自行按需取用。
            self.inventory.add(&cost.id, cost.amount, self.next_id)?;
        }
        for cell in b.cells() {
            self.occupancy.remove(&cell.full_key());
        }
        self.buildings.remove(idx);
        self.plots.remove(&id);
        self.next_id += 1;
        Ok(Effect::info(format!("拆除 {}，材料已回收", def.name)))
    }

    fn mine(&mut self, pos: GridPos, kg: f32) -> Result<Effect, ActionError> {
        let cell = terrain_at(self.seed, &self.terrain_cache, pos.x, pos.z);
        let item_id = cell.kind.item_id().ok_or_else(|| ActionError::Invalid("此处无矿脉".into()))?;
        if cell.remaining_kg <= 0.0 {
            return Err(ActionError::Invalid("矿脉已采空".into()));
        }
        let free = (self.backpack.capacity_kg - self.backpack.total_mass())
            + (self.inventory.capacity_kg - self.inventory.total_mass());
        let amount = kg.min(cell.remaining_kg).min(free);
        if amount <= 0.0 {
            return Err(ActionError::NoSpace);
        }
        self.store(item_id, amount)?;
        self.next_id += 1;
        let kind = cell.kind;
        let mut updated = cell;
        updated.remaining_kg -= amount;
        let remaining = updated.remaining_kg;
        self.terrain_cache.insert((pos.x, pos.z), updated);
        self.stats.mined_kg += amount;
        Ok(Effect::ok(format!("开采 {} {:.1} kg（矿脉剩余 {:.1} kg）", kind.label(), amount, remaining)))
    }

    /// 岸边取水：目标格必须是水域，玩家需在其相邻 1 格内，每次 5 L 进随身水袋。
    fn collect_water(&mut self, pos: GridPos) -> Result<Effect, ActionError> {
        let cell = terrain_at(self.seed, &self.terrain_cache, pos.x, pos.z);
        if cell.kind != crate::types::TerrainKind::Water {
            return Err(ActionError::Invalid("此处不是水域".into()));
        }
        let px = self.player.x.round() as i32;
        let pz = self.player.z.round() as i32;
        if (px - pos.x).abs().max((pz - pos.z).abs()) > 1 {
            return Err(ActionError::Invalid("需靠近水边才能取水".into()));
        }
        let free = self.backpack.capacity_kg - self.backpack.total_mass();
        if free < 1.0 {
            return Err(ActionError::NoSpace);
        }
        let amount = 5.0_f32.min(free);
        self.backpack.add("water", amount, self.next_id)?;
        self.next_id += 1;
        Ok(Effect::ok(format!("取水 {amount:.0} L → 水袋（当前 {:.0} L）", self.total_of("water"))))
    }

    fn plant(&mut self, building_id: EntityId, crop: CropKind) -> Result<Effect, ActionError> {
        let sid = crop.seed_id().to_string();
        let have = *self.seeds.get(&sid).unwrap_or(&0);
        if have == 0 {
            return Err(ActionError::Insufficient { id: sid, have: 0.0, need: 1.0 });
        }
        {
            let plot = self.plots.get_mut(&building_id).ok_or(ActionError::NotFound(building_id.to_string()))?;
            plot.plant(crop)?;
        }
        self.seeds.insert(sid, have - 1);
        Ok(Effect::ok(format!("播种 {}：{:.0} 天成熟，需持续灌溉", crop.label(), crop.grow_days())))
    }

    fn water(&mut self, building_id: EntityId, liters: f32) -> Result<Effect, ActionError> {
        let energy = liters * 0.000833; // 500 W，10 L/min → 0.000833 kWh/L
        if self.power.stored_kwh + 1e-6 < energy {
            return Err(ActionError::NoPower);
        }
        let from_tank = liters.min(self.water_tank_liters);
        let from_bag = liters - from_tank;
        if from_bag > 0.0 && self.total_of("water") + 1e-5 < from_bag {
            return Err(ActionError::Insufficient {
                id: "水".into(),
                have: self.total_of("water") + self.water_tank_liters,
                need: liters,
            });
        }
        self.power.stored_kwh -= energy;
        self.water_tank_liters -= from_tank;
        if from_bag > 0.0 {
            self.take("water", from_bag)?;
        }
        {
            let plot = self.plots.get_mut(&building_id).ok_or(ActionError::NotFound(building_id.to_string()))?;
            plot.water(liters)?;
        }
        self.stats.watered_liters += liters;
        Ok(Effect::info(format!("灌溉 {liters:.0} L：水罐 {:.0} L / 水袋 {:.0} L", self.water_tank_liters, self.total_of("water"))))
    }

    fn harvest(&mut self, building_id: EntityId) -> Result<Effect, ActionError> {
        let (food, straw, seeds) = {
            let plot = self.plots.get_mut(&building_id).ok_or(ActionError::NotFound(building_id.to_string()))?;
            plot.harvest()?
        };
        let free = (self.backpack.capacity_kg - self.backpack.total_mass())
            + (self.inventory.capacity_kg - self.inventory.total_mass());
        if food + straw > free + 1e-4 {
            return Err(ActionError::NoSpace);
        }
        if food > 0.0 {
            self.store("food", food)?;
        }
        if straw > 0.0 {
            self.store("straw", straw)?;
        }
        if seeds > 0 {
            let entry = self.seeds.entry("seed_bean".into()).or_insert(0);
            *entry += seeds;
        }
        self.stats.harvested_food_kg += food;
        self.next_id += 1;
        Ok(Effect::ok(format!("收获：粮 {food:.1} kg / 秸秆 {straw:.1} kg / 留种 {seeds} 颗")))
    }

    fn apply_compost(&mut self, building_id: EntityId) -> Result<Effect, ActionError> {
        self.take("compost", 10.0)?;
        let day = self.clock.day;
        let plot = self.plots.get_mut(&building_id).ok_or(ActionError::NotFound(building_id.to_string()))?;
        plot.apply(PendingKind::Compost, day);
        Ok(Effect::info("施用堆肥 10 kg：35 天后肥力 +15 / 污染 -5"))
    }

    fn refill_tank(&mut self, liters: f32) -> Result<Effect, ActionError> {
        if self.water_tank_liters >= 500.0 - 1e-4 {
            return Err(ActionError::Invalid("水罐已满".into()));
        }
        let amount = liters.min(500.0 - self.water_tank_liters);
        let has_pump = self.buildings.iter().any(|b| b.def_id == "pump");
        if has_pump {
            let energy = amount * 0.000833;
            if self.power.stored_kwh < energy {
                return Err(ActionError::NoPower);
            }
            self.power.stored_kwh -= energy;
        } else {
            // M0 手动取水：体力代价，不耗电。
            self.player.vitals.fatigue = clamp(self.player.vitals.fatigue - amount * 0.05, 0.0, 100.0);
        }
        self.water_tank_liters += amount;
        Ok(Effect::info(format!("{} {:.0} L → 水罐 {:.0} L", if has_pump { "水泵抽取" } else { "手动取水" }, amount, self.water_tank_liters)))
    }

    fn eat(&mut self, kg: f32) -> Result<Effect, ActionError> {
        self.take("food", kg)?;
        self.player.vitals.hunger = clamp(self.player.vitals.hunger + kg * 40.0, 0.0, 100.0);
        Ok(Effect::ok(format!("进食 {kg:.2} kg：饥饿 +{:.0}", kg * 40.0)))
    }

    fn drink(&mut self, liters: f32) -> Result<Effect, ActionError> {
        self.take("water", liters)?;
        self.player.vitals.thirst = clamp(self.player.vitals.thirst + liters * 50.0, 0.0, 100.0);
        Ok(Effect::ok(format!("饮水 {liters:.2} L：口渴 +{:.0}", liters * 50.0)))
    }

    fn rest(&mut self, hours: f32) -> Result<Effect, ActionError> {
        let in_lander = self.near_lander();
        let gain = if in_lander { 10.0 } else { 4.0 } * hours;
        self.player.vitals.fatigue = clamp(self.player.vitals.fatigue + gain, 0.0, 100.0);
        self.player.vitals.hunger = clamp(self.player.vitals.hunger - 30.0 / 23.4 * hours, 0.0, 100.0);
        self.player.vitals.thirst = clamp(self.player.vitals.thirst - 40.0 / 23.4 * hours, 0.0, 100.0);
        let events = self.advance_game_minutes(hours * 60.0);
        for e in events {
            self.push_log(e, 0);
        }
        Ok(Effect::ok(format!("休息 {hours:.1} h（{}）：疲劳 {:.0}", if in_lander { "舱内" } else { "户外" }, self.player.vitals.fatigue)))
    }

    fn dismantle_lander(&mut self, part_id: String, defs: &Defs) -> Result<Effect, ActionError> {
        if self.dismantled_parts.contains(&part_id) {
            return Err(ActionError::Invalid("该部件已拆解".into()));
        }
        let part: LanderPart = crate::build::lander_parts()
            .into_iter()
            .find(|p| p.id == part_id)
            .ok_or_else(|| ActionError::NotFound(part_id.clone()))?;
        // 拆解产出为重物，直接进着陆舱货舱。
        let free = self.inventory.capacity_kg - self.inventory.total_mass();
        let total: f32 = part.yields.iter().map(|(_, v)| *v).sum();
        if total > free + 1e-4 {
            return Err(ActionError::NoSpace);
        }
        for (id, amount) in &part.yields {
            self.inventory.add(id, *amount, self.next_id)?;
        }
        self.next_id += 1;
        self.dismantled_parts.push(part_id);
        self.stats.dismantled += 1;
        let events = self.advance_game_minutes(part.hours * 60.0);
        for e in events {
            self.push_log(e, 0);
        }
        let yields = part
            .yields
            .iter()
            .map(|(id, v)| format!("{} {v:.0}", defs.item_name(id)))
            .collect::<Vec<_>>()
            .join(" / ");
        Ok(Effect::ok(format!("拆解「{}」耗时 {:.0} h：{}", part.name, part.hours, yields)))
    }

    /// 连续时间推进；跨过次日 06:00 时执行每日结算。
    pub fn tick(&mut self, real_seconds: f32) -> Vec<String> {
        if self.clock.paused {
            return Vec::new();
        }
        self.advance_game_minutes(real_seconds * 2.0 * self.clock.speed)
    }

    fn advance_game_minutes(&mut self, minutes: f32) -> Vec<String> {
        self.clock.minute += minutes;
        let mut events = Vec::new();
        while self.clock.minute >= 1800.0 {
            self.clock.minute -= 1440.0;
            self.clock.day += 1;
            events.extend(self.settle_day());
        }
        events
    }

    /// 调试/试玩用：快进 n 天（按 06:00 结算，等价于帧推进的 tick 序列）。
    pub fn skip_days(&mut self, n: u32) -> Vec<String> {
        self.advance_game_minutes(n as f32 * 1440.0)
    }

    /// 固定顺序每日结算（简化版 §22.3）：天气 → 电力 → 水 → 农业 → 生命维持 → 物品状态。
    pub fn settle_day(&mut self) -> Vec<String> {
        let mut events = Vec::new();
        let weather = weather_for(self.seed, self.clock.day);
        events.push(format!("天气：{}（日照系数 {:.2}）", weather.label(), weather.factor()));

        let mut generation = 0.0;
        let mut demand_kw = 0.0;
        let mut consumption = PowerGrid::LIFE_SUPPORT_KWH;
        let mut has_tank = false;
        for b in &self.buildings {
            let def = match b.def_id.as_str() {
                "lander" => continue,
                _ => Self::preset_power(&b.def_id),
            };
            generation += def.1 * weather.factor();
            demand_kw += def.0;
            let duty = match b.def_id.as_str() {
                "compost_bin" | "pump" => 2.0,
                _ => 0.0,
            };
            consumption += def.0 * duty;
            if b.def_id == "water_tank" {
                has_tank = true;
            }
        }
        events.push(self.power.settle(generation, consumption, demand_kw));

        if has_tank && matches!(weather, Weather::Rain | Weather::Storm) {
            self.water_tank_liters = (self.water_tank_liters + 25.0).min(500.0);
            events.push("雨水收集：水罐 +25 L".into());
        }

        let temp = weather.avg_temp();
        let ids: Vec<EntityId> = self.plots.keys().copied().collect();
        for id in ids {
            let plot = self.plots.get_mut(&id).unwrap();
            events.extend(plot.daily(self.clock.day, temp));
        }

        let is_night = self.clock.is_night();
        let in_lander = self.near_lander();
        {
            let v = &mut self.player.vitals;
            v.hunger = clamp(v.hunger - 30.0, 0.0, 100.0);
            v.thirst = clamp(v.thirst - 40.0, 0.0, 100.0);
            v.fatigue = clamp(v.fatigue - 20.0, 0.0, 100.0);
            if v.hunger < 20.0 || v.thirst < 20.0 {
                v.health = clamp(v.health - 3.0, 0.0, 100.0);
                events.push("警告：饥饿或口渴低于 20，健康 -3/天".into());
            }
            if v.hunger <= 0.0 || v.thirst <= 0.0 {
                v.health = clamp(v.health - 15.0, 0.0, 100.0);
            }
            if is_night && !in_lander {
                v.temperature = clamp(v.temperature - 0.8 * 4.0, 30.0, 42.0);
            } else if in_lander {
                v.temperature = clamp(v.temperature + 1.0, 35.0, 37.5);
            }
            if v.temperature < 35.0 {
                v.health = clamp(v.health - 8.0, 0.0, 100.0);
                events.push("警告：体温过低，健康 -8/天".into());
            }
        }
        if self.player.vitals.health <= 0.0 {
            self.player.x = 0.0;
            self.player.z = 0.0;
            self.player.vitals.health = 30.0;
            self.player.vitals.hunger = 40.0;
            self.player.vitals.thirst = 40.0;
            events.push("软失败：意识丧失，回到睡眠点，损失时间（原型不丢背包）".into());
        }

        let cold = in_lander
            && self
                .dismantled_parts
                .iter()
                .all(|p| p != "cooler");
        self.inventory.decay_day(matches!(weather, Weather::Rain), cold);
        events
    }

    /// 返回 (峰值 kW, 晴天日发电 kWh)。预置建筑无需 Defs。
    fn preset_power(def_id: &str) -> (f32, f32) {
        match def_id {
            "solar_blanket" => (0.2, 1.2),
            "solar_rigid" => (0.4, 2.4),
            "compost_bin" => (0.1, 0.0),
            "pump" => (0.5, 0.0),
            _ => (0.0, 0.0),
        }
    }

    pub fn near_lander(&self) -> bool {
        let lander = self.buildings.iter().find(|b| b.def_id == "lander");
        match lander {
            Some(b) => {
                let (cx, cz) = b.center();
                (self.player.x - cx).abs() <= b.w as f32 / 2.0 + 1.5
                    && (self.player.z - cz).abs() <= b.d as f32 / 2.0 + 1.5
            }
            None => false,
        }
    }

    pub fn building_at(&self, pos: GridPos) -> Option<&BuildingInstance> {
        let id = *self.occupancy.get(&pos.full_key())?;
        self.buildings.iter().find(|b| b.id == id)
    }

    pub fn plot_for(&self, id: EntityId) -> Option<&Plot> {
        self.plots.get(&id)
    }

    fn push_log(&mut self, text: String, kind: u8) {
        self.log.push(LogEntry { day: self.clock.day, text, kind });
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    /// 守恒/合法性断言：无负库存、无负电量/水量、占位一致。
    pub fn invariants(&self) -> Result<(), String> {
        for (id, stack) in self.inventory.items.iter().chain(self.backpack.items.iter()) {
            if !stack.mass_kg.is_finite() || stack.mass_kg < 0.0 {
                return Err(format!("库存 {id} 质量非法: {}", stack.mass_kg));
            }
        }
        if self.inventory.total_mass() > self.inventory.capacity_kg + 1e-3 {
            return Err("货舱超过容量".into());
        }
        if self.backpack.total_mass() > self.backpack.capacity_kg + 1e-3 {
            return Err("背包超过容量".into());
        }
        if self.power.stored_kwh < -1e-5 || self.water_tank_liters < -1e-5 {
            return Err("电力/水量为负".into());
        }
        for ((x, y, z), id) in &self.occupancy {
            let b = self.buildings.iter().find(|b| b.id == *id);
            match b {
                Some(b) if b.contains(*x, *z, *y) => {}
                _ => return Err(format!("占位表不一致: ({x},{y},{z}) -> {id}")),
            }
        }
        if collision::hits_building(
            self,
            self.player.x,
            self.player.z,
            self.player.height,
            collision::PLAYER_BODY_H,
        )
        .is_some()
        {
            return Err("玩家体积与建筑重叠".into());
        }
        Ok(())
    }

    pub fn to_ron(&self) -> Result<String, String> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new()).map_err(|e| e.to_string())
    }

    pub fn from_ron(text: &str) -> Result<Self, String> {
        let mut w: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        // 旧存档没有背包字段：反序列化会给出默认容量 0，需修正为 40 kg。
        if w.backpack.capacity_kg <= 0.0 {
            w.backpack.capacity_kg = BACKPACK_CAPACITY_KG;
        }
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::Blocker;
    use crate::data::Defs;
    use crate::types::terrain_height;

    fn world() -> (World, Defs) {
        (World::new(12345), Defs::load().unwrap())
    }

    #[test]
    fn player_height_follows_ground_and_jump_lands() {
        let (mut w, _) = world();
        // 选一个非水域格（水域会阻挡站立与跳跃）。
        let (lx, lz) = nearest_land(w.seed);
        w.player.x = lx as f32;
        w.player.z = lz as f32;
        let ground = w.ground_height(w.player.x, w.player.z);
        for _ in 0..120 {
            w.update_height(1.0 / 60.0);
        }
        assert!((w.player.height - ground).abs() < 0.01);
        assert!(w.jump(), "着地时应能起跳");
        assert!(!w.jump(), "空中不能二段跳");
        let mut peak = w.player.height;
        for _ in 0..180 {
            w.update_height(1.0 / 60.0);
            peak = peak.max(w.player.height);
        }
        assert!(peak > ground + 0.5, "跳跃应明显离地: peak={peak}");
        assert!((w.player.height - ground).abs() < 0.01, "落回地面");
        assert!(w.player.grounded, "落地后应恢复可跳状态");
    }

    #[test]
    fn falling_onto_roof_lands_on_building_top() {
        let (mut w, defs) = world();
        w.execute(
            Command::Place { def_id: "field".into(), pos: GridPos::new(8, 0, 8), rotation: 0 },
            &defs,
        )
        .unwrap();
        let roof = 4.0;
        w.player.x = 9.0;
        w.player.z = 9.0;
        w.player.height = roof + 2.0;
        w.player.grounded = false;
        w.player.vertical_velocity = 0.0;
        for _ in 0..180 {
            w.update_height(1.0 / 60.0);
        }
        assert!((w.player.height - roof).abs() < 0.01, "应停在建筑顶面: {}", w.player.height);
        assert!(w.player.grounded);
    }

    #[test]
    fn one_meter_step_walks_up_and_raises_player() {
        let (mut w, _) = world();
        let mut target = None;
        for x in 8..24 {
            for z in -20..20 {
                if terrain_height(w.seed, x, z) == 1 && terrain_height(w.seed, x - 1, z) == 0 {
                    target = Some((x, z));
                    break;
                }
            }
            if target.is_some() {
                break;
            }
        }
        if let Some((x, z)) = target {
            // 格子中心为整数：从 x-1（低地）走到 x（1 m 台阶）。
            w.player.x = (x - 1) as f32;
            w.player.z = z as f32;
            w.player.height = 0.0;
            w.move_player(1.0, 0.0, 0.25);
            assert!(w.player.x > (x - 1) as f32, "1 m 台阶应可走上");
            for _ in 0..120 {
                w.update_height(1.0 / 60.0);
            }
            assert!((w.player.height - 1.0).abs() < 0.01, "走上台阶后脚底应抬升 1 m");
        }
    }

    #[test]
    fn steep_terrain_blocks_walking() {
        let (mut w, _) = world();
        // 找一个高度至少 2 m 的格子，从低处直接靠近应被挡住。
        let mut target = None;
        for x in 8..24 {
            for z in -20..20 {
                if terrain_height(w.seed, x, z) >= 2 && terrain_height(w.seed, x - 1, z) == 0 {
                    target = Some((x, z));
                    break;
                }
            }
            if target.is_some() {
                break;
            }
        }
        if let Some((x, z)) = target {
            w.player.x = (x - 1) as f32;
            w.player.z = z as f32;
            w.player.height = 0.0;
            w.move_player(1.0, 0.0, 0.25);
            assert!(w.player.x < (x - 1) as f32 + 0.5, "陡坎应挡住玩家体积");
            assert_eq!(w.player.last_blocker, Some(Blocker::Terrain));
        }
    }

    #[test]
    fn building_blocks_player_and_slides_along_wall() {
        let (mut w, defs) = world();
        // 在基地平坦区 (2,2) 建 4x4 田块，覆盖格 2..5，世界范围 [1.5, 5.5]。
        let r = w.execute(Command::Place { def_id: "field".into(), pos: GridPos::new(2, 0, 2), rotation: 0 }, &defs);
        assert!(r.is_ok(), "{:?}", r);
        // 从左侧正对墙面走：x 被挡住，但 z 方向仍可滑动。
        w.player.x = 1.0;
        w.player.z = 3.0;
        w.player.height = 0.0;
        w.move_player(1.0, 1.0, 0.5);
        assert!(w.player.x < 1.5, "玩家体积不应穿过建筑左边界");
        assert!(w.player.z > 3.0, "撞墙时仍应沿另一轴滑动");
        assert_eq!(w.player.last_blocker, Some(Blocker::Building));
        assert!(w.invariants().is_ok());
    }

    #[test]
    fn cannot_build_on_player() {
        let (mut w, defs) = world();
        w.player.x = 8.0;
        w.player.z = 8.0;
        w.player.height = 0.0;
        let r = w.execute(Command::Place { def_id: "field".into(), pos: GridPos::new(8, 0, 8), rotation: 0 }, &defs);
        assert!(r.is_err(), "不应允许把方块盖在玩家身上");
        assert_eq!(w.inventory.mass_of("fiber"), 10.0, "失败不应扣材料");
    }

    #[test]
    fn map_is_unbounded_for_normal_travel() {
        let (mut w, _) = world();
        // 远离出生点数百格仍可自由移动：找一处远处的非水域格。
        let (lx, lz) = (400_i32, -260_i32);
        let (fx, fz) = if water_at(w.seed, lx, lz) {
            // 就近偏移到相邻陆地，避免水阻挡干扰边界测试。
            (lx + 1, lz)
        } else {
            (lx, lz)
        };
        w.player.x = fx as f32;
        w.player.z = fz as f32;
        w.player.height = w.ground_height(w.player.x, w.player.z);
        w.move_player(1.0, 0.0, 0.05);
        assert!(w.player.x > fx as f32, "无限地图不应在旧边界处停住");
        assert_ne!(w.player.last_blocker, Some(Blocker::Boundary));
    }

    #[test]
    fn jump_into_ceiling_stops_rising() {
        let (mut w, defs) = world();
        // 地面 y=0 建田块（顶面 4 m）；第二层 y=1 建路径形成天花板（底面 4 m）。
        w.execute(Command::Place { def_id: "field".into(), pos: GridPos::new(8, 0, 8), rotation: 0 }, &defs).unwrap();
        w.execute(Command::DismantleLander { part_id: "shield".into() }, &defs).unwrap();
        w.execute(Command::Place { def_id: "path".into(), pos: GridPos::new(9, 1, 9), rotation: 0 }, &defs).unwrap();
        // 玩家站在田块顶上，头顶正好是上层方块：起跳应立即被挡住。
        w.player.x = 9.0;
        w.player.z = 9.0;
        w.player.height = 4.0;
        w.player.grounded = true;
        assert!(w.jump());
        for _ in 0..30 {
            w.update_height(1.0 / 60.0);
        }
        assert!(w.player.height <= 4.0 + 1e-3, "不应穿过上层方块: {}", w.player.height);
    }

    #[test]
    fn initial_inventory_matches_m0() {
        let (w, _) = world();
        assert_eq!(w.inventory.mass_of("food"), 60.0);
        assert_eq!(w.inventory.mass_of("straw"), 120.0);
        assert_eq!(w.inventory.mass_of("feed"), 110.0);
        assert_eq!(w.inventory.mass_of("compost"), 40.0);
        assert_eq!(w.seeds["seed_bean"], 6);
        assert_eq!(w.buildings.iter().filter(|b| b.def_id == "solar_blanket").count(), 4);
        assert!(w.invariants().is_ok());
    }

    #[test]
    fn place_field_consumes_cost_and_creates_plot() {
        let (mut w, defs) = world();
        let effect = w.execute(
            Command::Place { def_id: "field".into(), pos: GridPos::new(8, 0, 8), rotation: 0 },
            &defs,
        );
        assert!(effect.is_ok(), "{:?}", effect);
        assert_eq!(w.inventory.mass_of("fiber"), 5.0);
        assert_eq!(w.inventory.mass_of("compost"), 30.0);
        assert_eq!(w.plots.len(), 1);
        let id = w.plots.keys().next().copied().unwrap();
        assert!(w.plot_for(id).is_some());
    }

    #[test]
    fn dismantle_lander_yields_metal() {
        let (mut w, defs) = world();
        let effect = w.execute(Command::DismantleLander { part_id: "shield".into() }, &defs).unwrap();
        assert!(effect.text.contains("金属"));
        assert_eq!(w.inventory.mass_of("metal"), 40.0);
        assert_eq!(w.inventory.mass_of("fiber"), 30.0);
        assert!(w.invariants().is_ok());
    }

    #[test]
    fn mine_goes_to_backpack_then_stashes_to_cargo() {
        let (mut w, defs) = world();
        w.execute(Command::Mine { pos: GridPos::new(12, 0, -6), kg: 5.0 }, &defs).unwrap();
        assert_eq!(w.backpack.mass_of("metal_ore"), 5.0, "采矿应先进入随身背包");
        assert_eq!(w.inventory.mass_of("metal_ore"), 0.0);
        let cell = terrain_at(w.seed, &w.terrain_cache, 12, -6);
        assert!(cell.remaining_kg < 70.0);
        // 需在着陆舱附近才能转存；出生点 (0,0) 紧邻 (-4,-4) 的着陆舱。
        let r = w.execute(Command::Stash, &defs);
        assert!(r.is_ok(), "{:?}", r);
        assert_eq!(w.backpack.mass_of("metal_ore"), 0.0);
        assert_eq!(w.inventory.mass_of("metal_ore"), 5.0);
    }

    /// 找一处非水域、非矿脉的平坦陆地（仅测试辅助）。
    fn nearest_land(seed: u64) -> (i32, i32) {
        for x in 13..70 {
            for z in -60..60 {
                if !water_at(seed, x, z)
                    && terrain_at(seed, &std::collections::HashMap::new(), x, z)
                        .kind
                        .item_id()
                        .is_none()
                {
                    return (x, z);
                }
            }
        }
        (0, 0)
    }

    /// 在当前种子下找到距出生点最近的水域格（仅测试辅助）。
    fn nearest_water(seed: u64) -> Option<(i32, i32)> {
        let mut best: Option<(i32, (i32, i32))> = None;
        for x in 13..70 {
            for z in -60..60 {
                if water_at(seed, x, z) {
                    let d = x.abs() + z.abs();
                    if best.map_or(true, |(bd, _)| d < bd) {
                        best = Some((d, (x, z)));
                    }
                }
            }
        }
        best.map(|(_, p)| p)
    }

    #[test]
    fn collect_water_requires_proximity_and_fills_bag() {
        let (mut w, defs) = world();
        let (x, z) = nearest_water(w.seed).expect("外围应有水域");
        let far = w.execute(
            Command::CollectWater { pos: GridPos::new(x, 0, z) },
            &defs,
        );
        assert!(far.is_err(), "远离水边不能取水");

        w.player.x = x as f32 + 1.0;
        w.player.z = z as f32;
        let before = w.backpack.mass_of("water");
        let r = w.execute(
            Command::CollectWater { pos: GridPos::new(x, 0, z) },
            &defs,
        );
        assert!(r.is_ok(), "{:?}", r);
        assert!(w.backpack.mass_of("water") > before, "取水应进入水袋");
    }

    #[test]
    fn water_blocks_player_movement() {
        let (mut w, _) = world();
        let (x, z) = nearest_water(w.seed).expect("外围应有水域");
        // 从水格西侧 2 格处向东走，应被水域挡住。
        w.player.x = x as f32 - 2.0;
        w.player.z = z as f32;
        w.player.height = 0.0;
        w.move_player(1.0, 0.0, 0.5);
        assert!(w.player.x < x as f32 - 0.5, "玩家不应踏入水域: {}", w.player.x);
        assert_eq!(w.player.last_blocker, Some(Blocker::Water));
    }

    #[test]
    fn cannot_build_on_water() {
        let (mut w, defs) = world();
        let (x, z) = nearest_water(w.seed).expect("外围应有水域");
        w.execute(Command::DismantleLander { part_id: "shield".into() }, &defs).unwrap();
        let pos = GridPos::new(x, 0, z);
        let r = w.execute(Command::Place { def_id: "path".into(), pos, rotation: 0 }, &defs);
        assert!(r.is_err(), "水面不可建造: {:?}", r);
    }

    #[test]
    fn stash_requires_lander_proximity() {
        let (mut w, defs) = world();
        w.execute(Command::Mine { pos: GridPos::new(12, 0, -6), kg: 5.0 }, &defs).unwrap();
        w.player.x = 60.0;
        w.player.z = 60.0;
        assert!(w.execute(Command::Stash, &defs).is_err());
        assert_eq!(w.backpack.mass_of("metal_ore"), 5.0);
    }

    #[test]
    fn build_consumes_backpack_before_cargo() {
        let (mut w, defs) = world();
        // 背包已有水 20 kg，再放 20 kg 纤维，货舱也有 10 kg 纤维。
        w.backpack.add("fiber", 20.0, 1).unwrap();
        w.take("fiber", 25.0).unwrap();
        assert_eq!(w.backpack.mass_of("fiber"), 0.0, "背包应优先被扣空");
        assert_eq!(w.inventory.mass_of("fiber"), 5.0, "不足部分从货舱补");
    }

    #[test]
    fn place_and_remove_roundtrip_restores_materials() {
        let (mut w, defs) = world();
        w.execute(Command::DismantleLander { part_id: "shield".into() }, &defs).unwrap();
        let metal_before = w.inventory.mass_of("metal");

        let pos = GridPos::new(20, 0, 20);
        w.execute(Command::Place { def_id: "path".into(), pos, rotation: 0 }, &defs).unwrap();
        let placed = w.building_at(pos).expect("放置后应能按格子选中方块").clone();
        assert_eq!(placed.def_id, "path");
        assert_eq!(w.inventory.mass_of("metal"), metal_before - 0.5);

        let effect = w.execute(Command::Remove { id: placed.id }, &defs).unwrap();
        assert!(effect.text.contains("拆除"));
        assert!(w.building_at(pos).is_none(), "拆除后格子应重新为空");
        assert_eq!(w.inventory.mass_of("metal"), metal_before, "拆除应回收材料");
        assert!(w.invariants().is_ok());
    }

    #[test]
    fn overlapping_placement_is_rejected_without_charging_cost() {
        let (mut w, defs) = world();
        w.execute(
            Command::Place { def_id: "field".into(), pos: GridPos::new(8, 0, 8), rotation: 0 },
            &defs,
        )
        .unwrap();
        let fiber_before = w.inventory.mass_of("fiber");
        let count_before = w.buildings.len();

        let result = w.execute(
            Command::Place { def_id: "field".into(), pos: GridPos::new(9, 0, 9), rotation: 0 },
            &defs,
        );
        assert!(result.is_err(), "重叠放置必须失败: {:?}", result);
        assert_eq!(w.inventory.mass_of("fiber"), fiber_before, "失败不应扣材料");
        assert_eq!(w.buildings.len(), count_before, "失败不应产生方块");
    }

    #[test]
    fn rotation_swaps_footprint() {
        let defs = Defs::load().unwrap();
        let def = &defs.buildings["tool_rack"];
        let pos = GridPos::new(4, 0, 4);
        let flat = crate::build::BuildingInstance::new(1, def, pos, 0);
        let turned = crate::build::BuildingInstance::new(2, def, pos, 1);
        assert_eq!((flat.w, flat.d), (2, 1));
        assert_eq!((turned.w, turned.d), (1, 2));
        assert!(flat.cells().contains(&GridPos::new(5, 0, 4)));
        assert!(turned.cells().contains(&GridPos::new(4, 0, 5)));
        assert!(!turned.cells().contains(&GridPos::new(5, 0, 4)));
    }

    #[test]
    fn upper_layer_requires_support() {
        let (mut w, defs) = world();
        w.execute(Command::DismantleLander { part_id: "shield".into() }, &defs).unwrap();
        let unsupported = w.execute(
            Command::Place { def_id: "path".into(), pos: GridPos::new(24, 1, 24), rotation: 0 },
            &defs,
        );
        assert!(unsupported.is_err(), "悬空方块必须被拒绝");

        w.execute(Command::Place { def_id: "path".into(), pos: GridPos::new(24, 0, 24), rotation: 0 }, &defs)
            .unwrap();
        let supported = w.execute(
            Command::Place { def_id: "path".into(), pos: GridPos::new(24, 1, 24), rotation: 0 },
            &defs,
        );
        assert!(supported.is_ok(), "下层有方块时应允许放置: {:?}", supported);
        assert!(w.building_at(GridPos::new(24, 1, 24)).is_some());
    }

    #[test]
    fn save_roundtrip() {
        let (mut w, defs) = world();
        w.execute(Command::DismantleLander { part_id: "shield".into() }, &defs).unwrap();
        let text = w.to_ron().unwrap();
        let restored = World::from_ron(&text).unwrap();
        assert_eq!(restored.inventory.mass_of("metal"), 40.0);
        assert_eq!(restored.clock.day, w.clock.day);
    }
}
