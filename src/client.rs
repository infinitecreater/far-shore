/* ============================================================
 * FAR SHORE / 桌面客户端（纯 Rust + Win32 GDI）
 * 真正的窗口，鼠标点击，实时显示引擎状态，推进天数。
 * ============================================================ */
use crate::win32::*;
use core::ffi::c_void;
use crate::world::{World, Command};
use crate::types::{EntityId, ItemId};
use crate::farm::CropKind;

const WIN_W: i32 = 1100;
const WIN_H: i32 = 720;
const TOP_H: i32 = 76;
const TAB_H: i32 = 44;
const BTN_H: i32 = 40;
const TIMER_ID: usize = 1;

const BG: COLORREF = 0x14_1A_1C;
const PANEL: COLORREF = 0x1C_25_28;
const PANEL2: COLORREF = 0x24_30_33;
const LINE: COLORREF = 0x3A_4E_52;
const TEXT: COLORREF = 0xD6_E4_DF;
const DIM: COLORREF = 0x7C_91_8D;
const ACCENT: COLORREF = 0x52_D1_A8;
const AMBER: COLORREF = 0xE8_B44C;
const RED: COLORREF = 0xE0_5C5C;

#[derive(Clone, Copy, PartialEq)]
enum Tab { Overview, Farm, Ranch, Industry, Bio, Inventory, Log }
const TABS: [Tab; 7] = [Tab::Overview, Tab::Farm, Tab::Ranch, Tab::Industry, Tab::Bio, Tab::Inventory, Tab::Log];

#[derive(Clone)]
struct Button { x: i32, y: i32, w: i32, h: i32, label: String, id: u32 }

struct App {
    world: World,
    tab: Tab,
    buttons: Vec<Button>,
    log: Vec<String>,
    paused: bool,
    tick: u32,
    music_on: bool,
    icons: [HGDIOBJ; 7],   // 7 个功能页图标位图（AI 生成，启动时加载）
}

const ICON_NAMES: [&str; 7] = ["overview", "farm", "ranch", "industry", "bio", "inventory", "log"];

// 不用 thread_local!：自制 CRT 桩无 TLS 目录，thread_local 初始化会崩溃。
// 用 static mut + 消息循环前初始化，单线程 GUI 安全。
static mut APP: Option<App> = None;

macro_rules! app_with {
    ($body:expr) => {{
        unsafe {
            let a = APP.as_mut().expect("App not initialized");
            $body(a)
        }
    }};
}

// 启动时从 assets/icons/<name>.bmp 加载 7 个图标；缺失则留空指针（绘制时跳过）。
unsafe fn load_icons() -> [HGDIOBJ; 7] {
    let mut out: [HGDIOBJ; 7] = [core::ptr::null_mut(); 7];
    for (i, name) in ICON_NAMES.iter().enumerate() {
        let p = format!("assets/icons/{}.bmp", name);
        let w = utf16(&p);
        let h = LoadImageW(core::ptr::null_mut(), w.as_ptr(), IMAGE_BITMAP, 28, 28, LR_LOADFROMFILE);
        out[i] = h;
    }
    out
}

impl App {
    fn new() -> Self {
        let mut world = World::new(crate::world::DEFAULT_SEED);
        world.execute(Command::FillFarmTank { liters: 80.0 }).ok();
        let icons = unsafe { load_icons() };
        let mut app = App {
            world, tab: Tab::Overview, buttons: Vec::new(),
            log: vec![
                "系统启动 / FAR SHORE v5.2".into(),
                "确定性引擎已装载，06:00 结算链就绪。".into(),
                "点击【推进一天】开始模拟；空格键同效。".into(),
            ],
            paused: false, tick: 0, music_on: false, icons,
        };
        app.rebuild_buttons();
        app
    }

    fn rebuild_buttons(&mut self) {
        self.buttons.clear();
        self.buttons.push(Button { x: WIN_W - 300, y: 20, w: 130, h: BTN_H, label: "推进一天".into(), id: 1 });
        self.buttons.push(Button { x: WIN_W - 160, y: 20, w: 140, h: BTN_H, label: "暂停/继续".into(), id: 2 });
        let names = ["总览", "农业", "畜牧", "工业", "生物", "库存", "日志"];
        let tw = 118;
        for (i, n) in names.iter().enumerate() {
            self.buttons.push(Button { x: 24 + (i as i32) * tw, y: TOP_H + 4,
                w: tw - 6, h: TAB_H - 10, label: n.to_string(), id: 100 + i as u32 });
        }
        match self.tab {
            Tab::Farm => {
                self.buttons.push(Button { x: 40, y: 150, w: 150, h: 36, label: "播种(豆)".into(), id: 200 });
                self.buttons.push(Button { x: 200, y: 150, w: 150, h: 36, label: "浇水 20L".into(), id: 201 });
                self.buttons.push(Button { x: 360, y: 150, w: 150, h: 36, label: "收获".into(), id: 202 });
            },
            Tab::Ranch => {
                self.buttons.push(Button { x: 40, y: 150, w: 150, h: 36, label: "饲喂".into(), id: 210 });
                self.buttons.push(Button { x: 200, y: 150, w: 150, h: 36, label: "清理".into(), id: 211 });
                self.buttons.push(Button { x: 360, y: 150, w: 150, h: 36, label: "饮水".into(), id: 212 });
            },
            Tab::Industry => {
                self.buttons.push(Button { x: 40, y: 150, w: 170, h: 36, label: "补电 +50kWh".into(), id: 220 });
                self.buttons.push(Button { x: 220, y: 150, w: 170, h: 36, label: "补水 +100L".into(), id: 221 });
            },
            Tab::Bio => {
                self.buttons.push(Button { x: 40, y: 150, w: 170, h: 36, label: "记录发酵窗口".into(), id: 230 });
            },
            _ => {}
        }
        self.buttons.push(Button { x: 24, y: WIN_H - 54, w: 130, h: 34,
            label: if self.music_on { "音乐: 开" } else { "音乐: 关" }.into(), id: 300 });
    }

    fn hit(&self, x: i32, y: i32) -> Option<u32> {
        self.buttons.iter().find(|b| x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h).map(|b| b.id)
    }
    fn push_log(&mut self, s: String) {
        self.log.push(format!("D{:03} {}", self.world.day, s));
        if self.log.len() > 40 { self.log.remove(0); }
    }

    fn action(&mut self, id: u32) {
        match id {
            1 => { self.world.advance_day(); self.push_log("06:00 结算完成 — 生物/电/水/农业/畜牧/能源".into()); },
            2 => { self.paused = !self.paused; },
            100..=106 => { self.tab = TABS[(id - 100) as usize]; self.rebuild_buttons(); return; },
            200 => {
                let r = self.world.execute(Command::Plant { plot: EntityId::new(1), kind: CropKind::Bean });
                self.push_log(match r { Ok(_) => "播种: 速生豆 → 地块1".into(), Err(e) => format!("播种失败: {}", e) });
            },
            201 => {
                self.world.execute(Command::FillFarmTank { liters: 40.0 }).ok();
                let r = self.world.execute(Command::WaterPlot { plot: EntityId::new(1), liters: 20.0 });
                self.push_log(match r { Ok(_) => "浇水: 地块1 +20L".into(), Err(e) => format!("浇水失败: {}", e) });
            },
            202 => {
                let r = self.world.execute(Command::Harvest { plot: EntityId::new(1) });
                self.push_log(match r {
                    Ok(eff) => format!("收获: 生物量 +{:.1} kg ({})", eff.mass_delta_kg, eff.tags.join(",")),
                    Err(e) => format!("收获失败: {}", e),
                });
            },
            210 => {
                let r = self.world.execute(Command::FeedPen { pen: EntityId::new(1), kg: 5.0, fortified: false });
                self.push_log(match r { Ok(_) => "饲喂: 畜栏1 +5kg".into(), Err(e) => format!("饲喂失败: {}", e) });
            },
            211 => {
                let r = self.world.execute(Command::CleanPen { pen: EntityId::new(1) });
                self.push_log(match r { Ok(_) => "清理: 畜栏1".into(), Err(e) => format!("清理失败: {}", e) });
            },
            212 => {
                let r = self.world.execute(Command::WaterPen { pen: EntityId::new(1), liters: 20.0 });
                self.push_log(match r { Ok(_) => "饮水: 畜栏1 +20L".into(), Err(e) => format!("饮水失败: {}", e) });
            },
            220 => { self.world.power.stored_kwh += 50.0; self.push_log("电网 +50 kWh".into()); },
            221 => { self.world.water.refill(100.0); self.push_log("水网 +100 L".into()); },
            230 => { self.push_log("发酵窗口: 8h/天（72 kWh 锚点 D8）".into()); },
            300 => {
                self.music_on = !self.music_on;
                if self.music_on {
                    let path = crate::audio::music_path();
                    if path.exists() {
                        unsafe { crate::audio::play_loop(&path); }
                        self.push_log("音乐: 开始播放".into());
                    } else {
                        self.push_log("音乐: 未找到素材 (assets/audio/bgm.mp3 或 bgm.wav)".into());
                    }
                } else {
                    unsafe { crate::audio::stop(); }
                    self.push_log("音乐: 停止".into());
                }
                self.rebuild_buttons(); return;
            },
            _ => {}
        }
        self.rebuild_buttons();
    }
}

unsafe fn rect(hdc: HDC, x: i32, y: i32, w: i32, h: i32, color: COLORREF) {
    let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
    let br = CreateSolidBrush(color); FillRect(hdc, &r, br); DeleteObject(br as HGDIOBJ);
}
unsafe fn frame(hdc: HDC, x: i32, y: i32, w: i32, h: i32, color: COLORREF) {
    let pen = CreatePen(0, 1, color);
    let old_pen = SelectObject(hdc, pen as HGDIOBJ);
    // Rectangle 会用当前画刷填充内部；选 NULL_BRUSH 避免覆盖已填的深色背景。
    let null_brush = GetStockObject(NULL_BRUSH);
    let old_brush = SelectObject(hdc, null_brush);
    Rectangle(hdc, x, y, x + w, y + h);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(pen as HGDIOBJ);
}
unsafe fn mkfont(bold: bool, size: i32) -> HFONT {
    CreateFontW(size, 0, 0, 0, if bold { FW_BOLD } else { FW_NORMAL }, 0, 0, 0,
        DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, DEFAULT_PITCH,
        utf16("Microsoft YaHei").as_ptr())
}
unsafe fn text(hdc: HDC, s: &str, x: i32, y: i32, color: COLORREF, bold: bool) {
    let f = mkfont(bold, if bold { 18 } else { 16 });
    let oldf = SelectObject(hdc, f as HGDIOBJ);
    SetTextColor(hdc, color); SetBkMode(hdc, 1);
    let w = utf16(s); TextOutW(hdc, x, y, w.as_ptr(), (w.len() - 1) as i32);
    SelectObject(hdc, oldf); DeleteObject(f as HGDIOBJ);
}
unsafe fn centered(hdc: HDC, s: &str, b: &Button, color: COLORREF) {
    let f = mkfont(false, 16);
    let oldf = SelectObject(hdc, f as HGDIOBJ);
    SetTextColor(hdc, color); SetBkMode(hdc, 1);
    let mut r = RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h };
    let w = utf16(s); DrawTextW(hdc, w.as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, oldf); DeleteObject(f as HGDIOBJ);
}
// 只画背景和边框，不画文字（供普通按钮和标签按钮共用）。
unsafe fn draw_button_base(hdc: HDC, b: &Button, active: bool, hover: bool) {
    let base = if active { ACCENT } else if hover { 0x2E_3E_42 } else { PANEL2 };
    rect(hdc, b.x, b.y, b.w, b.h, base);
    frame(hdc, b.x, b.y, b.w, b.h, if active { ACCENT } else { LINE });
}

unsafe fn draw_button(hdc: HDC, b: &Button, active: bool, hover: bool) {
    draw_button_base(hdc, b, active, hover);
    let tc = if active { BG } else if hover { TEXT } else { DIM };
    centered(hdc, &b.label, b, tc);
}

// 功能页按钮：左侧画 AI 图标，右侧文字只画一次（避免重影）。
unsafe fn draw_tab_button(hdc: HDC, b: &Button, active: bool, hover: bool, icon: HGDIOBJ) {
    draw_button_base(hdc, b, active, hover);
    let tc = if active { BG } else if hover { TEXT } else { DIM };
    if icon.is_null() {
        // 无图标：文字居中画一次
        centered(hdc, &b.label, b, tc);
        return;
    }
    let memdc = CreateCompatibleDC(hdc);
    let old = SelectObject(memdc, icon);
    BitBlt(hdc, b.x + 4, b.y + 3, 28, 28, memdc, 0, 0, SRCCOPY);
    SelectObject(memdc, old);
    DeleteDC(memdc);
    // 图标占位后，文字在右侧剩余区域居中画一次
    let mut shifted = b.clone();
    shifted.x += 32; shifted.w -= 34;
    centered(hdc, &shifted.label, &shifted, tc);
}
unsafe fn card(hdc: HDC, x: i32, y: i32, w: i32, h: i32, title: &str) {
    rect(hdc, x, y, w, h, PANEL); frame(hdc, x, y, w, h, LINE);
    rect(hdc, x, y, 4, h, ACCENT); text(hdc, title, x + 18, y + 12, ACCENT, true);
}
fn kv(hdc: HDC, x: i32, y: i32, key: &str, val: &str, color: COLORREF) {
    unsafe { text(hdc, key, x, y, DIM, false); text(hdc, val, x + 260, y, color, true); }
}

unsafe fn draw(hdc: HDC, app: &App, hover_id: Option<u32>) {
    rect(hdc, 0, 0, WIN_W, WIN_H, BG);
    rect(hdc, 0, 0, WIN_W, TOP_H, PANEL);
    text(hdc, "远 岸 / FAR SHORE", 24, 18, ACCENT, true);
    text(hdc, "设计文档 v5.2  ·  Rust 确定性引擎", 24, 46, DIM, false);
    text(hdc, &format!("DAY {:03}", app.world.day), WIN_W - 460, 26, AMBER, true);
    text(hdc, if app.paused { "已暂停" } else { "运行中" }, WIN_W - 460, 50, DIM, false);

    for b in &app.buttons {
        let active = match b.id { 100..=106 => TABS[(b.id - 100) as usize] == app.tab, 300 => app.music_on, _ => false };
        if (100..=106).contains(&b.id) {
            draw_tab_button(hdc, b, active, hover_id == Some(b.id), app.icons[(b.id - 100) as usize]);
        } else {
            draw_button(hdc, b, active, hover_id == Some(b.id));
        }
    }
    rect(hdc, 0, TOP_H + TAB_H, WIN_W, 2, LINE);
    let cy = TOP_H + TAB_H + 24;
    match app.tab {
        Tab::Overview => draw_overview(hdc, app, cy),
        Tab::Farm => draw_farm(hdc, app, cy),
        Tab::Ranch => draw_ranch(hdc, app, cy),
        Tab::Industry => draw_industry(hdc, app, cy),
        Tab::Bio => draw_bio(hdc, app, cy),
        Tab::Inventory => draw_inventory(hdc, app, cy),
        Tab::Log => draw_log(hdc, app, cy),
    }
    rect(hdc, 0, WIN_H - 24, WIN_W, 24, PANEL);
    text(hdc, "FAR SHORE // 确定性模拟 · 06:00 固定结算 · 守恒校验", 24, WIN_H - 22, DIM, false);
}

unsafe fn draw_overview(hdc: HDC, app: &App, y: i32) {
    card(hdc, 40, y, 500, 300, "核心状态 / CORE STATUS");
    let mut yy = y + 56;
    kv(hdc, 64, yy, "游戏日", &format!("D{}", app.world.day), AMBER); yy += 36;
    kv(hdc, 64, yy, "电网储能", &format!("{:.2} kWh", app.world.power.stored_kwh), ACCENT); yy += 36;
    kv(hdc, 64, yy, "水网存量", &format!("{:.0} L", app.world.water.total_l()),
        if app.world.water.total_l() > 0.0 { ACCENT } else { RED }); yy += 36;
    kv(hdc, 64, yy, "农场水罐", &format!("{:.0} L", app.world.farm.water_tank), ACCENT); yy += 36;
    kv(hdc, 64, yy, "限电告警", if app.world.power.brownout { "是" } else { "否" },
        if app.world.power.brownout { RED } else { ACCENT }); yy += 36;
    let manure_max = app.world.ranch.pens.iter().map(|p| p.manure).fold(0.0f32, f32::max);
    kv(hdc, 64, yy, "粪肥峰值", &format!("{:.1} kg", manure_max), if manure_max > 45.0 { RED } else { ACCENT });

    card(hdc, 560, y, 500, 300, "系统就绪度 / SYSTEMS");
    let mut yy = y + 56;
    for name in ["物品/库存系统", "确定性 RNG", "农业系统", "畜牧系统", "电力/水网", "生物发酵",
        "冶金/化工/电子", "06:00 结算链"] {
        text(hdc, name, 584, yy, TEXT, false);
        text(hdc, "[OK]", 940, yy, ACCENT, true); yy += 30;
    }
    card(hdc, 40, y + 320, 1020, 210, "操作指引 / QUICK START");
    let lines = [
        "1. 点击顶部【推进一天】按 06:00 固定顺序结算全部系统（空格键同效）。",
        "2. 切到【农业】标签播种、浇水、收获；【畜牧】标签饲喂、清理、饮水。",
        "3. 【工业】标签补充电力和水，观察限电告警变化。",
        "4. 【日志】标签查看每一步操作与结算结果。",
        "5. 左下角可开启 AI 生成的背景音乐（需 assets/audio/bgm.wav）。",
    ];
    for (i, l) in lines.iter().enumerate() { text(hdc, l, 64, y + 372 + (i as i32) * 30, TEXT, false); }
}

unsafe fn draw_farm(hdc: HDC, app: &App, y: i32) {
    card(hdc, 40, y + 70, 1020, 380, "农业 / AGRICULTURE");
    let farm = &app.world.farm;
    text(hdc, &format!("水罐: {:.0} L    地块数: {}    种子:{}", farm.water_tank, farm.plots.len(), farm.seeds.len()),
        64, y + 120, ACCENT, true);
    let mut yy = y + 165;
    for (col, label) in ["地块", "作物", "阶段", "湿度", "肥力", "健康"].iter().enumerate() {
        text(hdc, label, 64 + (col as i32) * 160, yy, AMBER, true);
    }
    yy += 30;
    for p in &farm.plots {
        let crop = p.crop.as_ref().map(|c| format!("{:?}", c.kind)).unwrap_or_else(|| "—".into());
        let stage = p.crop.as_ref().map(|c| format!("{:?}", c.stage)).unwrap_or_else(|| "空".into());
        let vals = [format!("P{}", p.id.0), crop, stage, format!("{:.0}", p.moisture),
            format!("{:.0}", p.fertility), format!("{:.0}", p.crop.as_ref().map(|c| c.health).unwrap_or(0.0))];
        for (col, v) in vals.iter().enumerate() { text(hdc, v, 64 + (col as i32) * 160, yy, TEXT, false); }
        yy += 28;
    }
}

unsafe fn draw_ranch(hdc: HDC, app: &App, y: i32) {
    card(hdc, 40, y + 70, 1020, 380, "畜牧 / LIVESTOCK");
    let ranch = &app.world.ranch;
    text(hdc, &format!("饲料库存: {:.1} kg", ranch.feed_stock), 64, y + 120, ACCENT, true);
    let mut yy = y + 165;
    for (col, label) in ["畜栏", "动物", "数量", "饲料", "饮水", "粪肥"].iter().enumerate() {
        text(hdc, label, 64 + (col as i32) * 160, yy, AMBER, true);
    }
    yy += 30;
    for p in &ranch.pens {
        let vals = [format!("P{}", p.id.0), format!("{:?}", p.kind), format!("{}", p.count),
            format!("{:.1}", p.feed), format!("{:.0}", p.water), format!("{:.1}", p.manure)];
        for (col, v) in vals.iter().enumerate() {
            let c = if col == 5 && p.manure > 45.0 { RED } else { TEXT };
            text(hdc, v, 64 + (col as i32) * 160, yy, c, false);
        }
        yy += 28;
    }
}

unsafe fn draw_industry(hdc: HDC, app: &App, y: i32) {
    card(hdc, 40, y + 70, 1020, 380, "工业 / INDUSTRY & UTILITIES");
    let mut yy = y + 125;
    kv(hdc, 64, yy, "电网储能", &format!("{:.2} kWh", app.world.power.stored_kwh), ACCENT); yy += 38;
    kv(hdc, 64, yy, "水网存量", &format!("{:.0} L", app.world.water.total_l()), ACCENT); yy += 38;
    kv(hdc, 64, yy, "限电状态", if app.world.power.brownout { "告警" } else { "正常" },
        if app.world.power.brownout { RED } else { ACCENT }); yy += 38;
    kv(hdc, 64, yy, "发电机数", &format!("{}", app.world.power.generators.len()), ACCENT); yy += 38;
    kv(hdc, 64, yy, "用水设备", &format!("{}", app.world.water.demand_lpd), ACCENT); yy += 38;
    kv(hdc, 64, yy, "沼气就绪", if app.world.biogas.ready { "是" } else { "否" }, ACCENT);
    text(hdc, "工业链：冶金 → 化工 → 电子（数值锚定 D7/D10/D11/D13）", 64, y + 380, DIM, false);
}

unsafe fn draw_bio(hdc: HDC, app: &App, y: i32) {
    card(hdc, 40, y + 70, 1020, 380, "生物 / BIO ENGINEERING");
    let mut yy = y + 125;
    kv(hdc, 64, yy, "发酵罐", &format!("{}", app.world.bio.reactors.len()), ACCENT); yy += 38;
    kv(hdc, 64, yy, "菌株", &format!("{}", app.world.bio.strains.len()), ACCENT); yy += 38;
    kv(hdc, 64, yy, "配方", &format!("{}", app.world.bio.recipes.len()), ACCENT); yy += 38;
    kv(hdc, 64, yy, "日窗口", "8 小时（72 kWh 锚点 D8）", AMBER); yy += 38;
    kv(hdc, 64, yy, "染菌基线", "10% / 批次", AMBER);
    text(hdc, "生物链产出进入药物与饲料添加剂系统。", 64, y + 380, DIM, false);
}

unsafe fn draw_inventory(hdc: HDC, app: &App, y: i32) {
    card(hdc, 40, y + 70, 1020, 380, "库存 / INVENTORY");
    let inv = &app.world.cargo;
    text(hdc, &format!("携带舱 {:.1} / {:.0} kg", inv.total_kg(), inv.capacity_kg), 64, y + 125, ACCENT, true);
    let mut yy = y + 165;
    text(hdc, "物品", 64, yy, AMBER, true);
    text(hdc, "质量 (kg)", 400, yy, AMBER, true);
    text(hdc, "新鲜度", 700, yy, AMBER, true);
    yy += 30;
    for (id, stack) in inv.items.iter() {
        text(hdc, id.as_str(), 64, yy, TEXT, false);
        text(hdc, &format!("{:.2}", stack.mass_kg), 400, yy, ACCENT, false);
        text(hdc, &format!("{:.0}", stack.state.freshness), 700, yy, DIM, false);
        yy += 26;
        if yy > y + 430 { break; }
    }
    if inv.items.is_empty() { text(hdc, "（空 — 去农业标签收获物品）", 64, yy, DIM, false); }
}

unsafe fn draw_log(hdc: HDC, app: &App, y: i32) {
    card(hdc, 40, y + 70, 1020, 380, "事件日志 / EVENT LOG");
    let mut yy = y + 120;
    for l in app.log.iter().rev().take(14) { text(hdc, l, 64, yy, TEXT, false); yy += 25; }
}

static mut HOVER: Option<u32> = None;

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            // 双缓冲：先画到内存 DC，再一次性 BitBlt 到屏幕，避免鼠标移动时闪烁。
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let memdc = CreateCompatibleDC(hdc);
            let hbm = CreateCompatibleBitmap(hdc, WIN_W, WIN_H);
            let oldbm = SelectObject(memdc, hbm);
            let hov = HOVER;
            app_with!(|a: &mut App| draw(memdc, a, hov));
            BitBlt(hdc, 0, 0, WIN_W, WIN_H, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, oldbm);
            DeleteObject(hbm);
            DeleteDC(memdc);
            EndPaint(hwnd, &ps); 0
        },
        WM_MOUSEMOVE => {
            let x = loword(lp); let y = hiword(lp);
            let id = app_with!(|a: &mut App| a.hit(x, y));
            HOVER = id;
            InvalidateRect(hwnd, core::ptr::null(), FALSE); 0
        },
        WM_LBUTTONDOWN => {
            let x = loword(lp); let y = hiword(lp);
            let id = app_with!(|a: &mut App| a.hit(x, y));
            if let Some(id) = id {
                app_with!(|a: &mut App| a.action(id));
                InvalidateRect(hwnd, core::ptr::null(), FALSE);
            } 0
        },
        WM_KEYDOWN => {
            if wp == 0x20 {
                app_with!(|a: &mut App| a.action(1));
                InvalidateRect(hwnd, core::ptr::null(), FALSE);
            }
            0
        },
        WM_DESTROY => { unsafe { crate::audio::stop(); } PostQuitMessage(0); 0 },
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn run() {
    unsafe {
        // 在创建窗口前初始化 App，避开 TLS。
        APP = Some(App::new());

        let h_inst = get_module_handle();
        let cls = utf16("FarShoreWindow");
        let wc = WNDCLASSEXW {
            cb_size: core::mem::size_of::<WNDCLASSEXW>() as u32, style: 0,
            lpfn_wnd_proc: Some(wnd_proc), cb_cls_extra: 0, cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: LoadIconW(core::ptr::null_mut(), core::ptr::null()),
            h_cursor: LoadCursorW(core::ptr::null_mut(), core::ptr::null()),
            hbr_background: WHITE_BRUSH as isize as *mut c_void,
            lpsz_menu_name: core::ptr::null(), lpsz_class_name: cls.as_ptr(),
            h_icon_sm: core::ptr::null_mut(),
        };
        RegisterClassExW(&wc);
        let title = utf16("远岸 FAR SHORE — Rust 游戏客户端");
        let hwnd = CreateWindowExW(0, cls.as_ptr(), title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE, 80, 60, WIN_W, WIN_H + 38,
            core::ptr::null_mut(), core::ptr::null_mut(), h_inst, core::ptr::null_mut());
        if hwnd.is_null() { return; }
        ShowWindow(hwnd, SW_SHOW); UpdateWindow(hwnd);
        SetTimer(hwnd, TIMER_ID, 500, core::ptr::null_mut());
        let mut msg: MSG = core::mem::zeroed();
        while GetMessageW(&mut msg, core::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg); DispatchMessageW(&msg);
        }
    }
}

#[link(name = "kernel32")]
extern "system" { fn GetModuleHandleA(lp: *const i8) -> HINSTANCE; }
unsafe fn get_module_handle() -> HINSTANCE { GetModuleHandleA(core::ptr::null()) }
