//! 键位映射与动作分发。
//!
//! 所有一次性按键在 `key_bindings()` 一处定义；新增快捷键只需添加一行绑定，
//! 并在 `handle_action()` 中补上对应分支。顶栏提示复用 `HELP_TEXT`，避免键位与提示不同步。

use crate::data::Defs;
use crate::farm::CropKind;
use crate::types::{clamp, GridPos};
use crate::ui::{UiAction, UiState};
use crate::world::{Command, Effect, World};
use macroquad::prelude::*;

/// 顶栏操作提示（与下方键位表同源）。
pub const HELP_TEXT: &str =
    "WASD移动 · 空格跳 · B建造 · 1-9选 · R转 · 左键放/右键拆 · F交互 · I背包 · C转存 · P暂停";

/// 一次性按键绑定表：新增快捷键只改这里。
fn key_bindings() -> Vec<(KeyCode, UiAction)> {
    let mut keys = vec![
        (KeyCode::B, UiAction::BuildToggle),
        (KeyCode::R, UiAction::Rotate),
        (KeyCode::Tab, UiAction::CrossSection),
        (KeyCode::Space, UiAction::Jump),
        (KeyCode::P, UiAction::Pause),
        (KeyCode::C, UiAction::Stash),
        (KeyCode::Equal, UiAction::SpeedStep(1)),
        (KeyCode::Minus, UiAction::SpeedStep(-1)),
        (KeyCode::H, UiAction::Eat),
        (KeyCode::G, UiAction::Drink),
        (KeyCode::T, UiAction::Rest),
        (KeyCode::I, UiAction::Inventory),
        (KeyCode::L, UiAction::Lander),
        (KeyCode::F, UiAction::Interact),
        (KeyCode::F5, UiAction::Save),
        (KeyCode::F9, UiAction::Load),
        (KeyCode::Escape, UiAction::ToMenu),
        (KeyCode::Delete, UiAction::Remove),
        (KeyCode::Backspace, UiAction::Remove),
        (KeyCode::Y, UiAction::SkipDays(1)),
        (KeyCode::U, UiAction::SkipDays(10)),
    ];
    for (slot, key) in [
        KeyCode::Key0,
        KeyCode::Key1,
        KeyCode::Key2,
        KeyCode::Key3,
        KeyCode::Key4,
        KeyCode::Key5,
        KeyCode::Key6,
        KeyCode::Key7,
        KeyCode::Key8,
        KeyCode::Key9,
    ]
    .into_iter()
    .enumerate()
    {
        keys.push((key, UiAction::SelectSlot(slot)));
    }
    keys
}

/// 收集本帧触发的一次性动作。
pub fn poll_actions() -> Vec<UiAction> {
    key_bindings()
        .into_iter()
        .filter(|(key, _)| is_key_pressed(*key))
        .map(|(_, action)| action)
        .collect()
}

/// 持续按键的移动方向；UI 面板打开时返回零位移。
pub fn poll_movement(ui_blocked: bool) -> (f32, f32) {
    if ui_blocked {
        return (0.0, 0.0);
    }
    let mut dx = 0.0;
    let mut dz = 0.0;
    if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
        dx -= 1.0;
    }
    if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
        dx += 1.0;
    }
    if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
        dz -= 1.0;
    }
    if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
        dz += 1.0;
    }
    (dx, dz)
}

/// 把命令结果显示为浮动提示。
pub fn report(ui: &mut UiState, result: &Result<Effect, crate::types::ActionError>) {
    match result {
        Ok(e) => {
            ui.toast = e.text.clone();
            ui.toast_timer = 3.0;
        }
        Err(e) => {
            ui.toast = format!("失败：{e}");
            ui.toast_timer = 3.0;
        }
    }
}

/// 所有 UI 动作的唯一分发入口。
pub fn handle_action(
    action: UiAction,
    world: &mut World,
    defs: &Defs,
    ui: &mut UiState,
    selected: &mut Option<GridPos>,
) {
    match action {
        UiAction::None => {}
        UiAction::BuildToggle => ui.build_mode = !ui.build_mode,
        UiAction::CrossSection => ui.cross_section = !ui.cross_section,
        UiAction::SelectSlot(i) => {
            if i == 0 {
                ui.build_mode = false;
            } else if defs.build_order.get(i - 1).is_some() {
                ui.build_index = i;
                ui.build_mode = true;
            }
        }
        UiAction::Rotate => ui.rotation = (ui.rotation + 1) % 2,
        UiAction::Jump => {
            if world.jump() {
                ui.toast = format!("起跳 · 当前高度 {:.1} m", world.player.height);
            } else {
                ui.toast = "落地后才能再次起跳".into();
            }
            ui.toast_timer = 1.2;
        }
        UiAction::Pause => world.clock.paused = !world.clock.paused,
        UiAction::SpeedStep(step) => {
            world.clock.speed = clamp(world.clock.speed * 2.0_f32.powi(step as i32), 0.5, 32.0);
            ui.toast = format!("时间速度 {:.1}x", world.clock.speed);
            ui.toast_timer = 1.2;
        }
        UiAction::SkipDays(n) => {
            let events = world.skip_days(n);
            if let Some(last) = events.last() {
                ui.toast = format!("快进 {n} 天：{last}");
                ui.toast_timer = 3.0;
            }
        }
        UiAction::Eat => report(ui, &world.execute(Command::Eat { kg: 1.0 }, defs)),
        UiAction::Drink => report(ui, &world.execute(Command::Drink { liters: 1.0 }, defs)),
        UiAction::Rest => report(ui, &world.execute(Command::Rest { hours: 8.0 }, defs)),
        UiAction::Refill => report(ui, &world.execute(Command::RefillTank { liters: 20.0 }, defs)),
        UiAction::Inventory => ui.show_inventory = !ui.show_inventory,
        UiAction::Stash => report(ui, &world.execute(Command::Stash, defs)),
        UiAction::Lander => ui.show_lander = !ui.show_lander,
        // 返回主页面由主循环拦截；走到这里时仅关闭已打开的面板。
        UiAction::ToMenu => {
            ui.show_inventory = false;
            ui.show_lander = false;
        }
        UiAction::Close => {
            ui.show_inventory = false;
            ui.show_lander = false;
            *selected = None;
        }
        UiAction::Save => match crate::save::save(world) {
            Ok(path) => {
                ui.toast = format!("已保存：{}", path.display());
                ui.toast_timer = 3.0;
            }
            Err(e) => {
                ui.toast = format!("保存失败：{e}");
                ui.toast_timer = 3.0;
            }
        },
        UiAction::Load => match crate::save::load() {
            Ok(w) => {
                *world = w;
                ui.toast = "已载入存档".into();
                ui.toast_timer = 3.0;
            }
            Err(e) => {
                ui.toast = format!("载入失败：{e}");
                ui.toast_timer = 3.0;
            }
        },
        UiAction::Interact => {
            if let Some(pos) = *selected {
                if let Some(b) = world.building_at(pos) {
                    let id = b.id;
                    let kind = b.def_id.clone();
                    if kind == "field" {
                        let plot = world.plot_for(id);
                        let action = match plot {
                            Some(p) if p.ready() => UiAction::Harvest(id),
                            Some(p) if p.crop.is_none() => UiAction::Plant(CropKind::Bean),
                            _ => UiAction::Water(id),
                        };
                        handle_action(action, world, defs, ui, selected);
                    } else if kind == "lander" {
                        ui.show_lander = true;
                    } else if kind == "water_tank" || kind == "pump" {
                        handle_action(UiAction::Refill, world, defs, ui, selected);
                    }
                } else if crate::types::terrain_at(
                    world.seed,
                    &world.terrain_cache,
                    pos.x,
                    pos.z,
                )
                .kind
                    == crate::types::TerrainKind::Water
                {
                    report(ui, &world.execute(Command::CollectWater { pos }, defs));
                } else {
                    handle_action(UiAction::Mine(pos), world, defs, ui, selected);
                }
            } else {
                ui.toast = "先点击一个方块再按 F 交互".into();
                ui.toast_timer = 2.0;
            }
        }
        UiAction::Remove => {
            if let Some(pos) = *selected {
                if let Some(b) = world.building_at(pos) {
                    if b.def_id != "lander" {
                        let id = b.id;
                        report(ui, &world.execute(Command::Remove { id }, defs));
                    }
                }
            }
        }
        UiAction::Plant(crop) => {
            if let Some(id) = ui.selected_building {
                report(ui, &world.execute(Command::Plant { building_id: id, crop }, defs));
            }
        }
        UiAction::Water(id) => {
            report(ui, &world.execute(Command::Water { building_id: id, liters: 20.0 }, defs));
        }
        UiAction::Compost(id) => {
            report(ui, &world.execute(Command::ApplyCompost { building_id: id }, defs));
        }
        UiAction::Harvest(id) => {
            report(ui, &world.execute(Command::Harvest { building_id: id }, defs));
        }
        UiAction::Mine(pos) => {
            report(ui, &world.execute(Command::Mine { pos, kg: 5.0 }, defs));
        }
        UiAction::Dismantle(part_id) => {
            report(ui, &world.execute(Command::DismantleLander { part_id }, defs));
        }
    }
}
