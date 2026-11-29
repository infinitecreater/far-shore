//! 终端风 HUD：顶部状态、快捷栏、建造目录、方块详情、日志、库存、着陆舱拆解。
//! 所有图形为纯色矩形/线条，无图片资源。

use crate::build::lander_parts;
use crate::data::Defs;
use crate::farm::CropKind;
use crate::render::{draw_label, hex_color, measure_label, with_alpha, Fonts};
use crate::types::{EntityId, GridPos};
use crate::world::World;
use macroquad::prelude::*;

pub const AMBER: Color = Color::new(1.0, 0.78, 0.16, 1.0);
pub const MINT: Color = Color::new(0.45, 0.90, 0.71, 1.0);
pub const RED: Color = Color::new(0.86, 0.33, 0.26, 1.0);
pub const PANEL: Color = Color::new(0.10, 0.09, 0.08, 0.985);
pub const CARD: Color = Color::new(0.17, 0.15, 0.13, 1.0);
pub const TEXT: Color = Color::new(0.97, 0.94, 0.87, 1.0);
pub const DIM: Color = Color::new(0.76, 0.73, 0.67, 1.0);

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    None,
    SelectSlot(usize),
    Rotate,
    Jump,
    BuildToggle,
    CrossSection,
    Pause,
    /// 时间倍率的相对步进（+1 翻倍，-1 减半）。
    SpeedStep(i8),
    SkipDays(u32),
    Eat,
    Drink,
    Rest,
    Refill,
    Inventory,
    Stash,
    Lander,
    Save,
    Load,
    /// 返回主页面（由主循环拦截处理）。
    ToMenu,
    Close,
    Interact,
    Remove,
    Plant(CropKind),
    Water(EntityId),
    Mine(GridPos),
    Compost(EntityId),
    Harvest(EntityId),
    Dismantle(String),
}

#[derive(Clone, Debug)]
pub struct UiState {
    pub build_mode: bool,
    pub build_index: usize,
    pub rotation: u8,
    pub cross_section: bool,
    pub selected_building: Option<EntityId>,
    pub show_inventory: bool,
    pub show_lander: bool,
    pub toast: String,
    pub toast_timer: f32,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            build_mode: false,
            build_index: 1,
            rotation: 0,
            cross_section: false,
            selected_building: None,
            show_inventory: false,
            show_lander: false,
            toast: String::new(),
            toast_timer: 0.0,
        }
    }
}

fn in_rect(p: Vec2, x: f32, y: f32, w: f32, h: f32) -> bool {
    p.x >= x && p.x <= x + w && p.y >= y && p.y <= y + h
}

/// 右对齐文字：避免长提示在窄窗口里越过右边界被裁掉。
fn draw_label_right(fonts: &Fonts, text: &str, right: f32, y: f32, size: f32, color: Color) {
    let tw = measure_label(fonts, text, size).x;
    draw_label(fonts, text, right - tw, y, size, color);
}

fn panel_bg(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x, y, w, h, PANEL);
    draw_rectangle(x, y, w, 2.0, with_alpha(AMBER, 0.55));
    draw_rectangle(x, y, 2.0, h, with_alpha(AMBER, 0.25));
}

fn button(
    fonts: &Fonts,
    label: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    enabled: bool,
    accent: bool,
) -> bool {
    let p = mouse_position().into();
    let hover = in_rect(p, x, y, w, h);
    let bg = if !enabled {
        Color::new(0.18, 0.17, 0.16, 0.85)
    } else if hover {
        Color::new(0.28, 0.24, 0.19, 0.98)
    } else {
        CARD
    };
    draw_rectangle(x, y, w, h, bg);
    let border = if !enabled { DIM } else if accent { AMBER } else { with_alpha(AMBER, 0.35) };
    draw_rectangle(x, y, w, 1.0, border);
    draw_rectangle(x, y + h - 1.0, w, 1.0, border);
    draw_rectangle(x, y, 1.0, h, border);
    draw_rectangle(x + w - 1.0, y, 1.0, h, border);
    if !enabled && hover {
        draw_line(x, y + h, x + w, y, 1.0, with_alpha(RED, 0.7));
    }
    let tw = measure_label(fonts, label, 14.0).x;
    draw_label(fonts, label, x + (w - tw) * 0.5, y + h * 0.5 - 7.0, 14.0, if enabled { if accent { AMBER } else { TEXT } } else { DIM });
    enabled && hover && is_mouse_button_pressed(MouseButton::Left)
}

fn bar(x: f32, y: f32, w: f32, h: f32, value: f32, color: Color, label: &str, fonts: &Fonts) {
    draw_rectangle(x, y, w, h, Color::new(0.24, 0.22, 0.20, 1.0));
    draw_rectangle(x, y, w * value.clamp(0.0, 1.0), h, color);
    draw_rectangle(x, y, w, 1.0, with_alpha(BLACK, 0.6));
    draw_label(fonts, label, x + 4.0, y - 1.0, 12.0, TEXT);
}

fn item_list(
    world: &World,
    defs: &Defs,
    fonts: &Fonts,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    inv: &crate::inventory::Inventory,
) {
    panel_bg(x, y, w, h);
    draw_label(fonts, title, x + 12.0, y + 10.0, 16.0, AMBER);
    draw_label(
        fonts,
        &format!("{:.0}/{:.0} kg", inv.total_mass(), inv.capacity_kg),
        x + w - 108.0, y + 11.0, 13.0, MINT,
    );
    let mut items: Vec<_> = inv.items.values().collect();
    items.sort_by(|a, b| a.kind.cmp(&b.kind));
    let mut iy = y + 38.0;
    for stack in items {
        if iy > y + h - 12.0 {
            break;
        }
        let def = defs.items.get(&stack.kind);
        let color = def.map(|d| hex_color(d.color)).unwrap_or(TEXT);
        draw_rectangle(x + 12.0, iy + 3.0, 8.0, 8.0, color);
        let name = def.map(|d| d.name.as_str()).unwrap_or(&stack.kind);
        let unit = def.map(|d| d.mass).unwrap_or(1.0);
        let count = if unit < 0.5 {
            format!("{} 个", (stack.mass_kg / unit).round() as u32)
        } else {
            format!("{:.1} kg", stack.mass_kg)
        };
        draw_label(fonts, name, x + 26.0, iy, 13.0, TEXT);
        draw_label(fonts, &count, x + w - 88.0, iy, 13.0, MINT);
        // 新鲜度状态条（§3.2 UI）
        draw_rectangle(x + w - 76.0, iy + 3.0, 60.0, 6.0, Color::new(0.25, 0.23, 0.21, 1.0));
        draw_rectangle(x + w - 76.0, iy + 3.0, 60.0 * stack.state.freshness / 100.0, 6.0, MINT);
        iy += 20.0;
    }
    if !world.seeds.is_empty() {
        let seeds = world
            .seeds
            .iter()
            .map(|(k, v)| format!("{k}×{v}"))
            .collect::<Vec<_>>()
            .join("  ");
        draw_label(fonts, &format!("种子：{seeds}（不占质量）"), x + 12.0, y + h - 22.0, 12.0, DIM);
    }
}

fn lander_panel(world: &World, defs: &Defs, fonts: &Fonts, ui: &UiState) -> UiAction {
    let w = 540.0;
    let h = 470.0;
    let x = (screen_width() - w) / 2.0;
    let y = (screen_height() - h) / 2.0;
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.65));
    panel_bg(x, y, w, h);
    draw_label(fonts, "着陆舱拆解 / LANDER SALVAGE", x + 16.0, y + 12.0, 18.0, AMBER);
    draw_label(fonts, "拆解耗时推进游戏时间；总产出：金属 260 / 电子件 22", x + 16.0, y + 36.0, 13.0, DIM);
    let parts = lander_parts();
    let free = world.inventory.capacity_kg - world.inventory.total_mass();
    let mut action = UiAction::None;
    for (i, part) in parts.iter().enumerate() {
        let py = y + 62.0 + i as f32 * 52.0;
        draw_rectangle(x + 12.0, py, w - 24.0, 46.0, CARD);
        let done = world.dismantled_parts.iter().any(|s| s == part.id);
        let yields = part
            .yields
            .iter()
            .map(|(id, v)| format!("{} {:.0}", defs.item_name(id), v))
            .collect::<Vec<_>>()
            .join(" + ");
        draw_label(fonts, &part.name, x + 22.0, py + 5.0, 14.0, if done { DIM } else { TEXT });
        draw_label(fonts, &format!("{yields}  ·  {:.0} h  ·  {}", part.hours, part.note), x + 22.0, py + 24.0, 12.0, DIM);
        let total: f32 = part.yields.iter().map(|(_, v)| *v).sum();
        let enabled = !done && total <= free + 1e-4;
        if button(fonts, if done { "已拆" } else { "拆解" }, x + w - 92.0, py + 8.0, 72.0, 30.0, enabled, true) {
            action = UiAction::Dismantle(part.id.to_string());
        }
    }
    if button(fonts, "关闭 (Esc)", x + w - 130.0, y + h - 42.0, 112.0, 30.0, true, false) {
        action = UiAction::Close;
    }
    let _ = ui;
    action
}

/// 绘制 HUD。返回本帧最后一个 UI 动作；consumed 表示点击落在 UI 上，不应再触发世界点击。
pub fn draw_hud(
    world: &World,
    defs: &Defs,
    fonts: &Fonts,
    ui: &UiState,
    selected: Option<crate::types::GridPos>,
) -> (UiAction, bool) {
    let m = mouse_position().into();
    let sw = screen_width();
    let sh = screen_height();
    let mut action = UiAction::None;
    let mut consumed = false;

    // 顶栏：三行布局（标题+状态 / 天气+提示 / 生命条），避免放大字号后互相重叠。
    let top_h = 78.0;
    panel_bg(0.0, 0.0, sw, top_h);
    let weather = crate::sim::weather_for(world.seed, world.clock.day);
    draw_label(fonts, &format!("远岸 FAR SHORE · {}", world.clock.clock_text()), 14.0, 14.0, 16.0, AMBER);
    draw_label_right(
        fonts,
        &format!("电{:.2}/{:.0}  水{:.0}L  背{:.0}/{:.0}  舱{:.0}/{:.0}  {:.0}x{}",
            world.power.stored_kwh, world.power.capacity_kwh, world.water_tank_liters,
            world.backpack.total_mass(), world.backpack.capacity_kg,
            world.inventory.total_mass(), world.inventory.capacity_kg, world.clock.speed,
            if world.clock.paused { " [暂停]" } else { "" }),
        sw - 14.0, 14.0, 13.0, TEXT,
    );
    draw_label(fonts, &format!("天气 {} · 均温 {:.1}°C", weather.label(), weather.avg_temp()), 14.0, 38.0, 12.0, DIM);
    draw_label_right(
        fonts,
        crate::input::HELP_TEXT,
        sw - 14.0, 38.0, 11.0, DIM,
    );
    let v = &world.player.vitals;
    bar(14.0, 68.0, 120.0, 9.0, v.hunger / 100.0, AMBER, "饥饿", fonts);
    bar(156.0, 68.0, 120.0, 9.0, v.thirst / 100.0, hex_color(0x4aa8d8), "口渴", fonts);
    bar(298.0, 68.0, 120.0, 9.0, v.fatigue / 100.0, MINT, "疲劳", fonts);
    bar(440.0, 68.0, 120.0, 9.0, v.health / 100.0, RED, "健康", fonts);
    if in_rect(m, 0.0, 0.0, sw, top_h) {
        consumed = true;
    }

    // 建造目录
    let left_w = 236.0;
    if ui.build_mode {
        let top = 88.0;
        // 目录底部给事件日志留空，避免两个面板重叠。
        let h = (defs.build_order.len() as f32 * 28.0 + 56.0).min(sh - top - 216.0);
        panel_bg(10.0, top, left_w, h);
        draw_label(fonts, "建造目录 / BUILD", 22.0, top + 8.0, 16.0, AMBER);
        draw_label(fonts, "数字键 1-9 选择 · R 旋转", 22.0, top + 27.0, 12.0, DIM);
        for (i, id) in defs.build_order.iter().enumerate() {
            let b = &defs.buildings[id];
            let y = top + 48.0 + i as f32 * 28.0;
            if y > top + h - 18.0 {
                break;
            }
            let active = i + 1 == ui.build_index;
            draw_rectangle(18.0, y, left_w - 16.0, 24.0, if active { with_alpha(AMBER, 0.18) } else { CARD });
            if active {
                draw_rectangle(18.0, y, 2.0, 24.0, AMBER);
            }
            draw_label(fonts, &b.name, 26.0, y + 2.0, 12.0, if b.stage <= world.stage { TEXT } else { DIM });
            let cost = if b.cost.is_empty() {
                "初始".to_string()
            } else {
                b.cost
                    .iter()
                    .map(|c| format!("{}{:.0}", defs.item_name(&c.id), c.amount))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            draw_label(fonts, &format!("{}×{} M{} · {cost}", b.w, b.d, b.stage), 26.0, y + 14.0, 10.0, DIM);
            if in_rect(m, 18.0, y, left_w - 16.0, 24.0) && is_mouse_button_pressed(MouseButton::Left) {
                action = UiAction::SelectSlot(i + 1);
                consumed = true;
            }
        }
        if in_rect(m, 10.0, top, left_w, h) {
            consumed = true;
        }
    }

    // 右侧详情面板
    let rx = sw - 320.0;
    panel_bg(rx, 88.0, 310.0, sh - 88.0 - 80.0);
    draw_label(fonts, "方块详情 / INSPECTOR", rx + 14.0, 100.0, 16.0, AMBER);
    if let Some(pos) = selected {
        if let Some(b) = world.building_at(pos) {
            let def = defs.buildings.get(&b.def_id);
            draw_label(fonts, def.map(|d| d.name.as_str()).unwrap_or(&b.def_id), rx + 14.0, 110.0, 19.0, TEXT);
            draw_label(fonts, &format!("坐标 ({}, y={}, {})  占地 {}×{}", b.x, b.y, b.z, b.w, b.d), rx + 14.0, 136.0, 13.0, DIM);
            if let Some(d) = def {
                let mut lines = vec![
                    format!("阶段 M{} · 峰值 {:.2} kW", d.stage, d.power_kw),
                    format!("晴天发电 {:.1} kWh/天", d.output_kwh),
                    d.desc.clone(),
                ];
                if let Some(plot) = world.plot_for(b.id) {
                    lines.push(format!("湿度 {:.0}%  肥力 {:.0}%  污染 {:.0}%", plot.moisture, plot.fertility, plot.contamination));
                    if let Some(c) = &plot.crop {
                        lines.push(format!("{} {:.0}/{:.0} 天  健康 {:.0}%", c.kind.label(), c.days_grown, c.kind.grow_days(), c.health));
                        if plot.ready() {
                            lines.push("状态：成熟，可收获".into());
                        }
                    } else {
                        lines.push("状态：空田，可播种".into());
                    }
                    for p in &plot.pending {
                        lines.push(format!("待生效：{:?} 第 {} 天", p.kind, p.due_day));
                    }
                }
                let mut ly = 164.0;
                for line in lines {
                    draw_label(fonts, &line, rx + 14.0, ly, 13.0, TEXT);
                    ly += 20.0;
                    if ly > sh - 210.0 {
                        break;
                    }
                }
            }
            let by = sh - 196.0;
            if b.def_id == "field" {
                if button(fonts, "播种速生豆", rx + 14.0, by, 136.0, 30.0, world.seeds.get("seed_bean").copied().unwrap_or(0) > 0, true) {
                    action = UiAction::Plant(CropKind::Bean);
                }
                if button(fonts, "浇水 20 L", rx + 158.0, by, 136.0, 30.0, true, false) {
                    action = UiAction::Water(b.id);
                }
                if button(fonts, "堆肥 10 kg", rx + 14.0, by + 38.0, 136.0, 30.0, world.inventory.has("compost", 10.0), false) {
                    action = UiAction::Compost(b.id);
                }
                if button(fonts, "收获", rx + 158.0, by + 38.0, 136.0, 30.0, world.plot_for(b.id).map(|p| p.crop.is_some()).unwrap_or(false), true) {
                    action = UiAction::Harvest(b.id);
                }
            } else if b.def_id == "lander" {
                if button(fonts, "打开拆解面板", rx + 14.0, by, 280.0, 30.0, true, true) {
                    action = UiAction::Lander;
                }
            } else if b.def_id == "water_tank" || b.def_id == "pump" {
                if button(fonts, "补水 20 L", rx + 14.0, by, 280.0, 30.0, true, true) {
                    action = UiAction::Refill;
                }
            }
            if b.def_id != "lander" {
                if button(fonts, "拆除（返还材料）", rx + 14.0, by + 78.0, 280.0, 30.0, true, false) {
                    action = UiAction::Remove;
                }
            }
        } else {
            let cell = crate::types::terrain_at(world.seed, &world.terrain_cache, pos.x, pos.z);
            draw_label(fonts, cell.kind.label(), rx + 14.0, 110.0, 19.0, TEXT);
            draw_label(fonts, &format!("坐标 ({}, y={}, {})", pos.x, pos.y, pos.z), rx + 14.0, 136.0, 13.0, DIM);
            if cell.remaining_kg > 0.0 {
                draw_label(fonts, &format!("剩余储量 {:.1} kg", cell.remaining_kg), rx + 14.0, 164.0, 14.0, MINT);
                if button(fonts, "开采 5 kg", rx + 14.0, sh - 196.0, 280.0, 30.0, true, true) {
                    action = UiAction::Mine(pos);
                }
            } else {
                draw_label(fonts, "空地：可在此建造方块", rx + 14.0, 164.0, 13.0, DIM);
            }
        }
    } else {
        // 未选中时给出基地总览，避免右侧出现大片空白。
        let weather = crate::sim::weather_for(world.seed, world.clock.day);
        let overview = vec![
            format!("阶段 M{}  ·  第 {} 天 {}", world.stage, world.clock.day, world.clock.clock_text()),
            format!("天气 {}  ·  均温 {:.1}°C", weather.label(), weather.avg_temp()),
            format!("电力 {:.2}/{:.0} kWh   水 {:.0} L", world.power.stored_kwh, world.power.capacity_kwh, world.water_tank_liters),
            format!("背包 {:.0}/{:.0} kg   货舱 {:.0}/{:.0} kg   方块 {} 座",
                world.backpack.total_mass(), world.backpack.capacity_kg,
                world.inventory.total_mass(), world.inventory.capacity_kg, world.buildings.len()),
            format!("玩家高度 {:.1} m  ·  地面 {:.0} m  ·  {}",
                world.player.height, world.ground_height(world.player.x, world.player.z),
                if world.player.grounded { "着地" } else { "空中" }),
            format!("碰撞：{}", world.player.last_blocker.map(|b| b.label()).unwrap_or("畅通")),
            String::new(),
            "鼠标点击方块查看状态".into(),
            "左键：选择/建造 · 右键：拆除".into(),
            "F：对选中方块交互".into(),
        ];
        for (i, line) in overview.iter().enumerate() {
            draw_label(
                fonts,
                line,
                rx + 14.0,
                108.0 + i as f32 * 22.0,
                if i < 6 { 13.0 } else { 12.0 },
                if i < 6 { TEXT } else { DIM },
            );
        }
        draw_rectangle(rx + 14.0, 326.0, 282.0, 1.0, with_alpha(AMBER, 0.25));
        draw_label(fonts, "生存提示", rx + 14.0, 340.0, 14.0, AMBER);
        for (i, line) in [
            "H 进食 · G 饮水 · T 休息 8 小时",
            "夜晚离开着陆舱会持续失温",
            "Y/U 快进 1 天 / 10 天",
            "田块：播种 → 浇水 → 收获",
        ]
        .iter()
        .enumerate()
        {
            draw_label(fonts, line, rx + 14.0, 364.0 + i as f32 * 20.0, 12.0, DIM);
        }
    }
    if in_rect(m, rx, 88.0, 310.0, sh - 168.0) {
        consumed = true;
    }

    // 日志（左下）
    let log_h = 128.0;
    panel_bg(10.0, sh - 80.0 - log_h, 380.0, log_h);
    draw_label(fonts, "事件日志 / LOG", 22.0, sh - 80.0 - log_h + 8.0, 13.0, AMBER);
    let start = world.log.len().saturating_sub(5);
    for (i, e) in world.log[start..].iter().enumerate() {
        let col = match e.kind { 1 => RED, 2 => MINT, _ => TEXT };
        let text = format!("D{} {}", e.day, e.text);
        let max_chars = 52;
        let short: String = text.chars().take(max_chars).collect();
        draw_label(fonts, &short, 22.0, sh - 80.0 - log_h + 28.0 + i as f32 * 18.0, 12.0, col);
    }
    if in_rect(m, 10.0, sh - 80.0 - log_h, 380.0, log_h) {
        consumed = true;
    }

    // 底栏快捷栏
    panel_bg(0.0, sh - 80.0, sw, 80.0);
    for i in 0..10 {
        let x = 14.0 + i as f32 * 70.0;
        let y = sh - 68.0;
        let active = if i == 0 { !ui.build_mode } else { ui.build_mode && i == ui.build_index };
        draw_rectangle(x, y, 60.0, 56.0, if active { with_alpha(AMBER, 0.16) } else { CARD });
        draw_rectangle(x, y, 60.0, if active { 2.0 } else { 1.0 }, if active { AMBER } else { with_alpha(AMBER, 0.3) });
        let def = if i > 0 { defs.build_order.get(i - 1).and_then(|id| defs.buildings.get(id)) } else { None };
        let short = match i {
            0 => "指针",
            1 => "着陆舱",
            2 => "太阳毯",
            3 => "刚性板",
            4 => "储水罐",
            5 => "田块",
            6 => "堆肥箱",
            7 => "水泵",
            8 => "工具架",
            9 => "货舱",
            _ => def.map(|d| d.name.as_str()).unwrap_or("?"),
        };
        draw_label(fonts, short, x + 6.0, y + 8.0, 12.0, if active { AMBER } else { TEXT });
        draw_label(fonts, &i.to_string(), x + 44.0, y + 38.0, 11.0, DIM);
        if in_rect(m, x, y, 60.0, 56.0) && is_mouse_button_pressed(MouseButton::Left) {
            action = UiAction::SelectSlot(i);
            consumed = true;
        }
    }
    // 避开 Windows 输入法悬浮条：按钮并排放在快捷栏右侧，不叠到窗口最下缘。
    draw_label(fonts, &format!("H{:.1}m", world.player.height), sw - 548.0, sh - 32.0, 13.0, AMBER);
    if button(fonts, "跳跃 空格", sw - 500.0, sh - 68.0, 104.0, 56.0, world.player.grounded, true) {
        action = UiAction::Jump;
    }
    if button(fonts, "背包 I", sw - 380.0, sh - 68.0, 84.0, 56.0, true, false) {
        action = UiAction::Inventory;
    }
    if button(fonts, "转存 C", sw - 288.0, sh - 68.0, 84.0, 56.0, true, false) {
        action = UiAction::Stash;
    }
    if button(fonts, "拆解 L", sw - 196.0, sh - 68.0, 84.0, 56.0, true, false) {
        action = UiAction::Lander;
    }
    if in_rect(m, 0.0, sh - 80.0, sw, 80.0) {
        consumed = true;
    }

    if ui.show_inventory {
        item_list(world, defs, fonts, sw - 980.0, 88.0, 310.0, sh - 178.0,
            "背包 / BACKPACK 40kg", &world.backpack);
        item_list(world, defs, fonts, sw - 660.0, 88.0, 320.0, sh - 178.0,
            "货舱 / CARGO", &world.inventory);
        if in_rect(m, sw - 980.0, 88.0, 640.0, sh - 178.0) {
            consumed = true;
        }
    }
    if ui.show_lander {
        let a = lander_panel(world, defs, fonts, ui);
        if !matches!(a, UiAction::None) {
            action = a;
        }
        consumed = true;
    }

    // 浮动提示：放在世界视图中央偏上，避开右侧详情面板。
    if ui.toast_timer > 0.0 {
        let max_w = sw - 700.0;
        let short: String = ui.toast.chars().take(40).collect();
        let tw = measure_label(fonts, &short, 15.0).x + 24.0;
        let x = (sw - 360.0 - tw) * 0.5;
        draw_rectangle(x, 100.0, tw.min(max_w), 32.0, PANEL);
        draw_label(fonts, &short, x + 12.0, 107.0, 15.0, AMBER);
    }

    (action, consumed)
}
