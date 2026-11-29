//! 游戏主页面：标题、开始/继续、操作说明。纯色几何，无美术资源。
//! 主页面只在启动时显示；进入游戏后由主菜单动作切换。

use crate::render::{draw_label, hex_color, measure_label, Fonts};
use crate::ui::{AMBER, CARD, DIM, MINT, PANEL, TEXT};
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    Start,
    Continue,
}

fn button(fonts: &Fonts, label: &str, x: f32, y: f32, w: f32, h: f32, accent: bool) -> bool {
    let p: Vec2 = mouse_position().into();
    let hover = p.x >= x && p.x <= x + w && p.y >= y && p.y <= y + h;
    draw_rectangle(x, y, w, h, if hover { Color::new(0.30, 0.25, 0.18, 1.0) } else { CARD });
    let border = if accent { AMBER } else { with_alpha(AMBER, 0.4) };
    draw_rectangle(x, y, w, 1.5, border);
    draw_rectangle(x, y + h - 1.5, w, 1.5, border);
    draw_rectangle(x, y, 1.5, h, border);
    draw_rectangle(x + w - 1.5, y, 1.5, h, border);
    let tw = measure_label(fonts, label, 18.0).x;
    draw_label(fonts, label, x + (w - tw) * 0.5, y + h * 0.5 - 11.0, 18.0, if accent { AMBER } else { TEXT });
    hover && is_mouse_button_pressed(MouseButton::Left)
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// 绘制主页面并返回玩家动作。`has_save` 决定“继续”按钮是否可用。
pub fn draw(fonts: &Fonts, has_save: bool) -> MenuAction {
    let sw = screen_width();
    let sh = screen_height();
    clear_background(hex_color(0x11100e));

    // 背景装饰：稀疏网格 + 顶部/底部暗带，呼应终端风格。
    for i in 0..24 {
        let x = i as f32 * sw / 24.0;
        draw_line(x, 0.0, x, sh, 1.0, Color::new(0.16, 0.14, 0.12, 0.35));
    }
    for i in 0..14 {
        let y = i as f32 * sh / 14.0;
        draw_line(0.0, y, sw, y, 1.0, Color::new(0.16, 0.14, 0.12, 0.35));
    }
    draw_rectangle(0.0, 0.0, sw, 6.0, with_alpha(AMBER, 0.55));
    draw_rectangle(0.0, sh - 6.0, sw, 6.0, with_alpha(AMBER, 0.35));

    let cx = sw * 0.5;
    let top = sh * 0.5 - 250.0;

    // 标题区。
    let title = "远 岸";
    let title_size = 64.0;
    let tw = measure_label(fonts, title, title_size).x;
    draw_label(fonts, title, cx - tw * 0.5, top, title_size, AMBER);
    let sub = "F A R   S H O R E";
    let sw2 = measure_label(fonts, sub, 20.0).x;
    draw_label(fonts, sub, cx - sw2 * 0.5, top + 70.0, 20.0, MINT);
    draw_label(fonts, "硬核工业生存模拟 · M0 基础原型", cx - measure_label(fonts, "硬核工业生存模拟 · M0 基础原型", 14.0).x * 0.5, top + 100.0, 14.0, DIM);

    // 主面板。
    let px = cx - 300.0;
    let py = top + 140.0;
    panel_bg_like(px, py, 600.0, 190.0);
    draw_label(fonts, "任务简报", px + 22.0, py + 20.0, 18.0, AMBER);
    for (i, line) in [
        "FS-01 着陆。拆解着陆舱，建立田块与灌溉链。",
        "休眠 60 天后收获——但睡眠会带走你的肌肉。",
        "地图向外无限延展，远带矿脉品位更高。",
    ]
    .iter()
    .enumerate()
    {
        draw_label(fonts, line, px + 22.0, py + 56.0 + i as f32 * 28.0, 14.0, TEXT);
    }

    // 按钮区。
    let bx = cx - 180.0;
    let by = py + 214.0;
    let mut action = MenuAction::None;
    if button(fonts, "开始新游戏", bx, by, 360.0, 58.0, true) {
        action = MenuAction::Start;
    }
    if has_save && button(fonts, "继续上次存档", bx, by + 72.0, 360.0, 58.0, false) {
        action = MenuAction::Continue;
    }
    if !has_save {
        draw_rectangle(bx, by + 72.0, 360.0, 58.0, Color::new(0.18, 0.17, 0.16, 0.8));
        let t = "继续上次存档（无存档）";
        draw_label(fonts, t, bx + (360.0 - measure_label(fonts, t, 18.0).x) * 0.5, by + 91.0, 18.0, DIM);
    }

    // 操作说明（三行，避开右下角输入法悬浮条）。
    let help = "WASD 移动 · 空格跳跃 · B 建造 · 1-9 选 · R 旋转 · 左键放置 / 右键拆除\nF 交互取水 · I 背包 · C 转存 · L 拆解 · Y/U 快进 · P 暂停\nF5 保存 · F9 载入 · Esc 关闭面板 / 返回主菜单";
    for (i, line) in help.split('\n').enumerate() {
        draw_label(fonts, line, cx - measure_label(fonts, line, 12.0).x * 0.5, sh - 112.0 + i as f32 * 20.0, 12.0, DIM);
    }

    action
}

fn panel_bg_like(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x, y, w, h, PANEL);
    draw_rectangle(x, y, w, 2.0, with_alpha(AMBER, 0.5));
    draw_rectangle(x, y, 2.0, h, with_alpha(AMBER, 0.28));
}
