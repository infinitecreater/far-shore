//! 《远岸 FAR SHORE》M0/M1 基础玩法原型。
//! Rust + macroquad，2.5D 等距，纯程序化几何图形（不生成音乐/美术）。

mod build;
mod collision;
mod data;
mod farm;
mod input;
mod inventory;
mod menu;
mod player;
mod render;
mod save;
mod sim;
mod types;
mod ui;
mod world;

use data::Defs;
use macroquad::prelude::*;
use render::{draw_label, draw_world, hex_color, with_alpha, Camera, Fonts};
use types::{clamp, GridPos};
use ui::UiState;
use world::{Command, World};

fn window_conf() -> Conf {
    // 标准 DPI 模式：窗口尺寸即渲染分辨率，避免高 DPI 缩放下窗口变小、底栏被遮挡。
    // 清晰度由统一放大的字号（render::FONT_SCALE）保证。
    Conf {
        window_title: "远岸 FAR SHORE · M0 基础原型".into(),
        // 放大逻辑分辨率，留出背包双面板空间且不被任务栏遮挡。
        window_width: 1500,
        window_height: 850,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let defs = Defs::load().expect("数据定义加载失败");
    let fonts = Fonts::load().await;
    let mut world = World::new(20261129);
    let mut ui = UiState::default();
    let mut cam = Camera::default();
    let mut selected: Option<GridPos> = None;
    let mut panning = false;
    let mut last_mouse = Vec2::ZERO;
    let mut in_menu = true;

    loop {
        let dt = get_frame_time().min(0.05);
        let sw = screen_width();
        let sh = screen_height();
        let center = Vec2::new(sw * 0.5 - 120.0, sh * 0.5 + 10.0);

        // ---- 主页面 ----
        if in_menu {
            let has_save = std::path::Path::new(save::SAVE_PATH).exists();
            match menu::draw(&fonts, has_save) {
                menu::MenuAction::Start => {
                    world = World::new(20261129);
                    cam = Camera::default();
                    selected = None;
                    ui = UiState::default();
                    in_menu = false;
                }
                menu::MenuAction::Continue => {
                    match save::load() {
                        Ok(w) => {
                            world = w;
                            cam = Camera::default();
                            selected = None;
                            ui = UiState::default();
                            in_menu = false;
                        }
                        Err(e) => {
                            // 存档损坏时停在主页面，用 toast 之外的简提示反馈。
                            draw_label(&fonts, &format!("载入失败：{e}"), sw * 0.5 - 160.0, sh - 130.0, 14.0, ui::RED);
                        }
                    }
                }
                menu::MenuAction::None => {}
            }
            next_frame().await;
            continue;
        }

        // ---- 时间推进 ----
        let events = world.tick(dt);
        // 玩家高度由地形贴合、跳跃与重力共同决定，保持每帧更新。
        world.update_height(dt);
        if let Some(last) = events.last() {
            ui.toast = last.clone();
            ui.toast_timer = 2.5;
        }
        ui.toast_timer = (ui.toast_timer - dt).max(0.0);

        // ---- 输入：一次性动作由 input 模块统一分发 ----
        for action in input::poll_actions() {
            // Esc 返回主页面：面板打开时先关面板，否则回主菜单。
            if action == ui::UiAction::ToMenu {
                if ui.show_inventory || ui.show_lander {
                    ui.show_inventory = false;
                    ui.show_lander = false;
                } else {
                    in_menu = true;
                }
                break;
            }
            input::handle_action(action, &mut world, &defs, &mut ui, &mut selected);
        }
        if in_menu {
            next_frame().await;
            continue;
        }

        // ---- 移动与相机跟随 ----
        let (dx, dz) = input::poll_movement(ui.show_lander);
        world.move_player(dx, dz, dt);
        cam.x += (world.player.x - cam.x) * 0.12;
        cam.z += (world.player.z - cam.z) * 0.12;

        // ---- 鼠标输入 ----
        let mouse = mouse_position().into();
        let (hx, hz) = cam.unproject(mouse, center);
        let hover = GridPos::new(hx.round() as i32, 0, hz.round() as i32);
        let (_, wheel_y) = mouse_wheel();
        if wheel_y != 0.0 {
            cam.zoom = clamp(cam.zoom * (1.0 + wheel_y * 0.1), 0.55, 2.2);
        }
        if is_mouse_button_down(MouseButton::Middle) {
            if panning {
                let sdx = mouse.x - last_mouse.x;
                let sdy = mouse.y - last_mouse.y;
                let a = sdx / (render::TILE_W * 0.5 * cam.zoom);
                let b = sdy / (render::TILE_H * 0.5 * cam.zoom);
                cam.x -= (a + b) * 0.5;
                cam.z -= (b - a) * 0.5;
            }
            panning = true;
            last_mouse = mouse;
        } else {
            panning = false;
        }

        // ---- 绘制世界 ----
        clear_background(hex_color(0x161412));
        let preview = if ui.build_mode {
            defs.build_order
                .get(ui.build_index.saturating_sub(1))
                .map(|id| {
                    let valid = validate_preview(&world, &defs, id, hover, ui.rotation);
                    (id.as_str(), hover, ui.rotation, valid)
                })
        } else {
            None
        };
        draw_world(
            &world,
            &defs,
            &fonts,
            &cam,
            center,
            Some(hover),
            selected,
            preview,
            ui.cross_section,
            world.clock.is_night(),
        );
        if world.clock.is_night() {
            draw_rectangle(0.0, 58.0, sw, sh - 58.0, with_alpha(Color::new(0.02, 0.03, 0.10, 1.0), 0.32));
        }

        // ---- HUD 与动作 ----
        let (action, consumed) = ui::draw_hud(&world, &defs, &fonts, &ui, selected);
        input::handle_action(action, &mut world, &defs, &mut ui, &mut selected);

        if !consumed && !ui.show_lander {
            if is_mouse_button_pressed(MouseButton::Left) {
                if ui.build_mode {
                    if let Some(id) = defs.build_order.get(ui.build_index.saturating_sub(1)) {
                        let result = world.execute(
                            Command::Place { def_id: id.clone(), pos: hover, rotation: ui.rotation },
                            &defs,
                        );
                        input::report(&mut ui, &result);
                        if result.is_ok() {
                            selected = Some(hover);
                            ui.selected_building = world.building_at(hover).map(|b| b.id);
                        }
                    }
                } else {
                    selected = Some(hover);
                    ui.selected_building = world.building_at(hover).map(|b| b.id);
                }
            }
            if is_mouse_button_pressed(MouseButton::Right) {
                if let Some(b) = world.building_at(hover) {
                    if b.def_id != "lander" {
                        let result = world.execute(Command::Remove { id: b.id }, &defs);
                        input::report(&mut ui, &result);
                    }
                }
            }
        }

        if world.invariants().is_err() {
            ui.toast = "⚠ 守恒断言失败，请载入存档".into();
            ui.toast_timer = 5.0;
        }
        next_frame().await;
    }
}

/// 建造预览校验：与 World::place 使用同一套放置规则与取货口径。
fn validate_preview(world: &World, defs: &Defs, id: &str, pos: GridPos, rotation: u8) -> bool {
    let def = match defs.buildings.get(id) {
        Some(d) => d,
        None => return false,
    };
    build::validate_placement(def, pos, rotation, world.stage, defs, &world.occupancy).is_ok()
        && def.cost.iter().all(|c| world.total_of(&c.id) >= c.amount)
}
