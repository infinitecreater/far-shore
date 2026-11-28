/* ============================================================
 * FAR SHORE / 2.5D 等距沙盒客户端（纯 Rust + Win32 GDI，零外部 crate）
 *
 * 按设计文档 v5.2：可无限平移的程序化世界、2.5D 等距视角、
 * Q/E 切层、滚轮缩放、自由建造，底层接确定性引擎 World。
 * ============================================================ */
use crate::win32::*;
use core::ffi::c_void;
use std::collections::BTreeMap;
use crate::world::{World, Command};
use crate::iso::{self, Camera, Terrain, Zone};
use crate::sandbox::{Fauna, OreDeposits, TerrainEdits, TileEdit, AnimalKind};

const WIN_W: i32 = 1200;
const WIN_H: i32 = 620;
const TIMER_ID: usize = 1;
const STATUS_H: i32 = 56;              // 顶部状态栏高度
const BAR_H: i32 = 36;                 // 工具栏高度（状态栏下方）
const VIEW_TOP: i32 = STATUS_H + BAR_H; // 世界视口顶部（工具栏下方）
const TRAY_H: i32 = 92;                // 底部建造托盘高度
const VIEW_H: i32 = WIN_H - VIEW_TOP - TRAY_H;
const CX: i32 = WIN_W / 2;
const CY: i32 = VIEW_TOP + VIEW_H / 2;

// 主题色（工业终端：近黑底 + 荧光绿）
const BG: COLORREF      = 0x14_1A_1C;
const PANEL: COLORREF   = 0x1C_25_28;
const PANEL2: COLORREF  = 0x24_30_33;
const LINE: COLORREF    = 0x3A_4E_52;
const TEXT: COLORREF    = 0xD6_E4_DF;
const DIM: COLORREF     = 0x7C_91_8D;
const ACCENT: COLORREF  = 0x52_D1_A8;
const AMBER: COLORREF   = 0xE8_B44C;
const RED: COLORREF     = 0xE0_5C5C;
const SKY: COLORREF     = 0x0E_1418;

// ---- 建筑定义 ---------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq)]
enum BuildKind { Farm, Ranch, Solar, Battery, Pump, Smelter, Greenhouse, Warehouse, Beacon }

impl BuildKind {
    fn all() -> [BuildKind; 9] {
        [BuildKind::Farm, BuildKind::Ranch, BuildKind::Solar, BuildKind::Battery,
         BuildKind::Pump, BuildKind::Smelter, BuildKind::Greenhouse,
         BuildKind::Warehouse, BuildKind::Beacon]
    }
    fn label(self) -> &'static str {
        match self {
            BuildKind::Farm => "农田", BuildKind::Ranch => "畜栏",
            BuildKind::Solar => "太阳能", BuildKind::Battery => "电池",
            BuildKind::Pump => "水泵", BuildKind::Smelter => "冶炼炉",
            BuildKind::Greenhouse => "温室", BuildKind::Warehouse => "仓库",
            BuildKind::Beacon => "信标",
        }
    }
    fn color(self) -> COLORREF {
        match self {
            BuildKind::Farm => 0x4A_8C_3A, BuildKind::Ranch => 0x8A_6A_3A,
            BuildKind::Solar => 0x2A_5A_8C, BuildKind::Battery => 0x8C_7A_2A,
            BuildKind::Pump => 0x2A_7A_8C, BuildKind::Smelter => 0x9C_4A_3A,
            BuildKind::Greenhouse => 0x4A_9C_7A, BuildKind::Warehouse => 0x6A_6A_72,
            BuildKind::Beacon => 0xC0_A0_40,
        }
    }
    fn height(self) -> i32 {
        match self {
            BuildKind::Farm | BuildKind::Ranch => 1,
            BuildKind::Solar => 1, BuildKind::Battery => 2,
            BuildKind::Pump => 1, BuildKind::Smelter => 3,
            BuildKind::Greenhouse => 2, BuildKind::Warehouse => 2,
            BuildKind::Beacon => 6,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct CellKey(i32, i16, i32); // x, y(layer), z

struct Building { kind: BuildKind, rot: u8 }

/// 当前交互工具：决定左键点世界格时做什么。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool { Inspect, Mine, Dig, Place }
impl Tool {
    fn label(self) -> &'static str {
        match self { Tool::Inspect => "查看", Tool::Mine => "采矿", Tool::Dig => "挖掘", Tool::Place => "放置" }
    }
    fn hotkey(self) -> &'static str {
        match self { Tool::Inspect => "1", Tool::Mine => "2", Tool::Dig => "3", Tool::Place => "4" }
    }
}

struct App {
    world: World,
    cam: Camera,
    buildings: BTreeMap<CellKey, Building>,
    selected_build: Option<BuildKind>,
    tool: Tool,                     // 交互工具
    place_terrain: Terrain,         // 放置模式下的方块类型
    fauna: Fauna,                   // 动物群
    deposits: OreDeposits,          // 矿点剩余储量
    edits: TerrainEdits,            // 地形改造
    hover: Option<(i32, i32)>,      // 当前鼠标悬停格
    selected_cell: Option<CellKey>, // 点选的格
    dragging: bool,
    last_mouse: (i32, i32),
    paused: bool,
    tick: u32,
    music_on: bool,
    day_phase: f32,                 // 0..1 一天内的时间（昼夜）
    log: Vec<String>,
}

// 不用 thread_local!：自制 CRT 桩无 TLS 目录。static mut + 单线程 GUI 安全。
static mut APP: Option<App> = None;

macro_rules! app_with {
    ($body:expr) => {{
        unsafe {
            let a = APP.as_mut().expect("App not initialized");
            $body(a)
        }
    }};
}

impl App {
    fn new() -> Self {
        let mut world = World::new(crate::world::DEFAULT_SEED);
        world.execute(Command::FillFarmTank { liters: 80.0 }).ok();
        App {
            world, cam: Camera::new(), buildings: BTreeMap::new(),
            selected_build: None, tool: Tool::Inspect, place_terrain: Terrain::Grass,
            fauna: Fauna::new(), deposits: OreDeposits::new(), edits: TerrainEdits::new(),
            hover: None, selected_cell: None,
            dragging: false, last_mouse: (0, 0), paused: false, tick: 0,
            music_on: false, day_phase: 0.25,
            log: vec![
                "系统启动 / FAR SHORE v5.2 · 2.5D 等距沙盒".into(),
                "工具栏 1查看 2采矿 3挖掘 4放置 · 底部选建筑后点击放置".into(),
                "采矿入货舱 · 挖掘降低地形 · 放置垫高地块。空格推进一天。".into(),
            ],
        }
    }

    fn push_log(&mut self, s: String) {
        self.log.push(s);
        if self.log.len() > 40 { self.log.remove(0); }
    }

    fn tray_hit(&self, mx: i32, my: i32) -> Option<BuildKind> {
        if my < WIN_H - TRAY_H { return None; }
        let kinds = BuildKind::all();
        let bw = 108;
        let start = 180;
        for (i, k) in kinds.iter().enumerate() {
            let x = start + i as i32 * bw;
            if mx >= x && mx < x + bw - 6 && my >= WIN_H - TRAY_H + 8 && my <= WIN_H - 12 {
                return Some(*k);
            }
        }
        None
    }

    /// 工具栏命中：返回 (工具, 是否点击了放置类型切换)。
    fn bar_hit(&self, mx: i32, my: i32) -> Option<(Tool, bool)> {
        if my < STATUS_H || my >= VIEW_TOP { return None; }
        let tools = [Tool::Inspect, Tool::Mine, Tool::Dig, Tool::Place];
        let bw = 96; let start = 300;
        for (i, t) in tools.iter().enumerate() {
            let x = start + i as i32 * bw;
            if mx >= x && mx < x + bw - 6 { return Some((*t, false)); }
        }
        // 放置类型切换（草地/沙地/岩地/水/林地/雪原）
        let px0 = 300 + 4 * bw + 20;
        for i in 0..6 {
            let x = px0 + i as i32 * 46;
            if mx >= x && mx < x + 42 { return Some((Tool::Place, true)); }
        }
        None
    }

    /// 放置类型索引（与 draw_bar 中的顺序一致）。
    fn place_kind_at(&self, idx: usize) -> Terrain {
        match idx { 0 => Terrain::Grass, 1 => Terrain::Sand, 2 => Terrain::Rock,
                    3 => Terrain::Water, 4 => Terrain::Forest, _ => Terrain::Snow }
    }

    fn place_kind_index(&self) -> usize {
        match self.place_terrain {
            Terrain::Grass => 0, Terrain::Sand => 1, Terrain::Rock => 2,
            Terrain::Water => 3, Terrain::Forest => 4, _ => 5,
        }
    }

    fn on_left_down(&mut self, mx: i32, my: i32) {
        // 顶部工具栏：选工具 / 切放置类型
        if let Some((t, is_place_pick)) = self.bar_hit(mx, my) {
            if is_place_pick {
                // 判断点击了哪个放置类型
                let px0 = 300 + 4 * 96 + 20;
                let idx = ((mx - px0) / 46).max(0) as usize;
                self.place_terrain = self.place_kind_at(idx.min(5));
                self.tool = Tool::Place;
                self.push_log(format!("放置方块: {}", terrain_label(self.place_terrain)));
            } else {
                self.tool = t;
                if t != Tool::Place { self.selected_build = None; }
            }
            return;
        }
        // 底部托盘：选建筑
        if let Some(k) = self.tray_hit(mx, my) {
            self.selected_build = if self.selected_build == Some(k) { None } else { Some(k) };
            if self.selected_build.is_some() { self.tool = Tool::Inspect; }
            return;
        }
        // 左下音乐开关
        if mx < 160 && my > WIN_H - TRAY_H - 10 { self.toggle_music(); return; }
        // 世界区域：按当前工具分派
        if my >= VIEW_TOP && my < WIN_H - TRAY_H {
            let (gx, gz) = iso::unproject(mx, my, self.cam.layer, &self.cam, CX, CY);
            let key = CellKey(gx, self.cam.layer, gz);
            // 建筑放置优先（选了建筑时）
            if let Some(kind) = self.selected_build {
                self.buildings.insert(key, Building { kind, rot: 0 });
                self.push_log(format!("建造 {} @ ({}, y{}, {})", kind.label(), gx, self.cam.layer, gz));
                return;
            }
            match self.tool {
                Tool::Inspect => { self.selected_cell = Some(key); }
                Tool::Mine => self.do_mine(gx, gz),
                Tool::Dig => self.do_dig(gx, gz),
                Tool::Place => self.do_place(gx, gz),
            }
        }
    }

    /// 采矿：从矿点采出原矿入货舱（§20 mine 动作），不可再生。
    fn do_mine(&mut self, gx: i32, gz: i32) {
        let info = iso::tile_at(gx, gz);
        let kind = match info.ore_kind {
            Some(k) => k,
            None => { self.push_log(format!("({},{}) 无矿脉", gx, gz)); return; }
        };
        let kg = self.deposits.mine(gx, gz);
        if kg <= 0.0 {
            self.push_log(format!("{} @ ({},{}) 已枯竭", kind.label(), gx, gz));
            return;
        }
        use crate::inventory::ItemState;
        let got = self.world.cargo.add(crate::types::ItemId::new(kind.item_id()), kg, ItemState::default())
            .unwrap_or(0.0);
        let left = self.deposits.reserve(gx, gz);
        self.push_log(format!("开采 {} {:.1}kg（品位 {}%）→ 货舱，余 {:.0}kg",
            kind.label(), got, info.ore_pct, left));
    }

    /// 挖掘：降低地形高度一层，可穿过矿脉并留下改造记录。
    fn do_dig(&mut self, gx: i32, gz: i32) {
        let base = iso::tile_at(gx, gz);
        let cur = self.edits.height(gx, gz, base.height);
        if cur <= -3 { self.push_log(format!("({},{}) 已到最低层", gx, gz)); return; }
        self.edits.apply(gx, gz, TileEdit { height_delta: cur - 1 - base.height, place: None });
        self.push_log(format!("挖掘 ({},{}) y{} → y{}", gx, gz, cur, cur - 1));
    }

    /// 放置方块：抬高地形一层并铺指定地形（§14 分层建造）。
    fn do_place(&mut self, gx: i32, gz: i32) {
        let base = iso::tile_at(gx, gz);
        let cur = self.edits.height(gx, gz, base.height);
        if cur >= 8 { self.push_log(format!("({},{}) 已到最高层", gx, gz)); return; }
        self.edits.apply(gx, gz, TileEdit { height_delta: cur + 1 - base.height,
                                            place: Some(self.place_terrain) });
        self.push_log(format!("放置 {} @ ({},{}) y{} → y{}",
            terrain_label(self.place_terrain), gx, gz, cur, cur + 1));
    }

    fn on_right_down(&mut self, mx: i32, my: i32) {
        if my >= VIEW_TOP && my < WIN_H - TRAY_H {
            let (gx, gz) = iso::unproject(mx, my, self.cam.layer, &self.cam, CX, CY);
            let key = CellKey(gx, self.cam.layer, gz);
            if self.buildings.remove(&key).is_some() {
                self.push_log(format!("拆除 @ ({}, y{}, {})", gx, self.cam.layer, gz));
            }
        }
    }

    fn advance_day(&mut self) {
        let eff = self.world.advance_day();
        self.day_phase = 0.25;
        self.push_log(format!("DAY {} 结算：能量 {:+.1} kWh，质量 {:+.1} kg，守恒错误 {}",
            self.world.day, eff.energy_delta_kwh, eff.mass_delta_kg, self.world.conservation_errors.len()));
    }

    fn toggle_music(&mut self) {
        self.music_on = !self.music_on;
        if self.music_on {
            let p = crate::audio::music_path();
            if p.exists() {
                unsafe { crate::audio::play_loop(&p); }
                self.push_log("音乐: 开始播放 (AI BGM)".into());
            } else { self.push_log("音乐: 未找到素材".into()); self.music_on = false; }
        } else {
            unsafe { crate::audio::stop(); }
            self.push_log("音乐: 停止".into());
        }
    }

    fn update_input(&mut self) {
        unsafe {
            let pan = 0.35 / self.cam.zoom;
            // WASD / 方向键平移（屏幕方向映射到等距世界轴）
            if GetAsyncKeyState(0x57) < 0 || GetAsyncKeyState(0x26) < 0 { // W / Up
                self.cam.cx -= pan; self.cam.cz -= pan;
            }
            if GetAsyncKeyState(0x53) < 0 || GetAsyncKeyState(0x28) < 0 { // S / Down
                self.cam.cx += pan; self.cam.cz += pan;
            }
            if GetAsyncKeyState(0x41) < 0 || GetAsyncKeyState(0x25) < 0 { // A / Left
                self.cam.cx -= pan; self.cam.cz += pan;
            }
            if GetAsyncKeyState(0x44) < 0 || GetAsyncKeyState(0x27) < 0 { // D / Right
                self.cam.cx += pan; self.cam.cz -= pan;
            }
        }
    }
}

// ---- 绘制辅助 ---------------------------------------------------------------
fn terrain_label(t: Terrain) -> &'static str {
    match t { Terrain::Grass => "草地", Terrain::Sand => "沙地", Terrain::Rock => "岩地",
              Terrain::Water => "水", Terrain::Forest => "林地", Terrain::Snow => "雪原",
              Terrain::DeepWater => "深水", Terrain::Ore => "矿脉" }
}

unsafe fn text(hdc: HDC, s: &str, x: i32, y: i32, color: COLORREF, bold: bool) {
    let w = utf16(s);
    let old = SetTextColor(hdc, color);
    let old_bk = SetBkMode(hdc, 1); // TRANSPARENT：避免文字带白色背景块
    TextOutW(hdc, x, y, w.as_ptr(), (w.len() - 1) as i32);
    SetTextColor(hdc, old);
    SetBkMode(hdc, old_bk);
    let _ = bold;
}

unsafe fn rect_fill(hdc: HDC, x: i32, y: i32, w: i32, h: i32, color: COLORREF) {
    let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
    let b = CreateSolidBrush(color);
    FillRect(hdc, &r, b as HGDIOBJ);
    DeleteObject(b as HGDIOBJ);
}

unsafe fn frame(hdc: HDC, x: i32, y: i32, w: i32, h: i32, color: COLORREF) {
    let pen = CreatePen(0, 1, color);
    let old = SelectObject(hdc, pen as HGDIOBJ);
    let oldb = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    Rectangle(hdc, x, y, x + w, y + h);
    SelectObject(hdc, oldb);
    SelectObject(hdc, old);
    DeleteObject(pen as HGDIOBJ);
}

// ---- 世界渲染 ---------------------------------------------------------------

/// 计算当前视野内需要绘制的格范围（根据投影反推，随缩放自适应）。
fn visible_range(cam: &Camera) -> (i32, i32, i32, i32) {
    // 屏幕四角反投影到当前层，取包围盒并留边距
    let corners = [(0, VIEW_TOP), (WIN_W, VIEW_TOP), (0, VIEW_TOP + VIEW_H), (WIN_W, VIEW_TOP + VIEW_H)];
    let mut minx = i32::MAX; let mut maxx = i32::MIN;
    let mut minz = i32::MAX; let mut maxz = i32::MIN;
    for (sx, sy) in corners {
        let (gx, gz) = iso::unproject(sx, sy, cam.layer, cam, CX, CY);
        minx = minx.min(gx); maxx = maxx.max(gx);
        minz = minz.min(gz); maxz = maxz.max(gz);
    }
    let pad = 3;
    (minx - pad, maxx + pad, minz - pad, maxz + pad)
}

unsafe fn draw_world(hdc: HDC, app: &App) {
    // 天空/背景
    rect_fill(hdc, 0, VIEW_TOP, WIN_W, VIEW_H, SKY);

    let (minx, maxx, minz, maxz) = visible_range(&app.cam);
    let layer = app.cam.layer;

    // 按等距深度排序：x+z 从小到大（远 → 近）。逐对角线绘制保证正确遮挡。
    let dmin = minx + minz;
    let dmax = maxx + maxz;
    for d in dmin..=dmax {
        for gx in minx..=maxx {
            let gz = d - gx;
            if gz < minz || gz > maxz { continue; }
            let info = iso::tile_at(gx, gz);
            // 应用地形改造（挖低/垫高/放置）
            let gh = app.edits.height(gx, gz, info.height) as i16;
            let terrain = app.edits.terrain(gx, gz, info.terrain);
            // 只画地表层附近的地形（当前层 ± 1），实现分层视觉
            if gh < layer - 1 || gh > layer + 2 { continue; }

            let mut col = terrain.color();
            let mut ore_col = None;
            // 矿脉高亮：用矿种专属颜色
            if info.ore_grade > 0 {
                if let Some(k) = info.ore_kind { ore_col = Some(k.color()); }
                col = ore_col.unwrap_or(0x7A_6A_4A);
            }
            // 昼夜调光（白天足够亮，夜晚保留可见度）
            let light = 0.82 + 0.18 * (app.day_phase * core::f32::consts::TAU).sin().max(0.0);
            let thickness = ((gh - layer + 2).max(0) * 8) as i32;
            iso::draw_tile(hdc, gx, gz, layer, &app.cam, CX, CY, shade_c(col, light), thickness, false);

            // 矿点标记（小菱形 + 品位点）；枯竭矿点变暗
            if info.ore_grade > 0 && gh == layer {
                let (px, py) = iso::project(gx, gz, layer, &app.cam, CX, CY);
                let r = 3 + info.ore_grade as i32 / 2;
                let depleted = *app.deposits.depleted.get(&(gx, gz)).unwrap_or(&false);
                let oc = if depleted { 0x50_50_50 } else { ore_col.unwrap_or(AMBER) };
                let pts = [POINT{x:px,y:py-r}, POINT{x:px+r,y:py}, POINT{x:px,y:py+r}, POINT{x:px-r,y:py}];
                let b = CreateSolidBrush(oc);
                let old = SelectObject(hdc, b as HGDIOBJ);
                Polygon(hdc, pts.as_ptr(), 4);
                SelectObject(hdc, old);
                DeleteObject(b as HGDIOBJ);
            }

            // 该格建筑
            if let Some(b) = app.buildings.get(&CellKey(gx, layer, gz)) {
                iso::draw_cube(hdc, gx, gz, layer, b.kind.height(), &app.cam, CX, CY,
                               b.kind.color(), app.selected_cell == Some(CellKey(gx, layer, gz)));
            }
        }
    }

    // 动物层：在世界瓦片之后绘制，按深度排序保证遮挡关系。
    // 用屏幕投影做真正的视口裁剪（等距投影下方块半径≠可见范围），只画落在屏幕内的。
    let animals = app.fauna.visible(app.cam.cx, app.cam.cz, 40.0);
    let mut adraw: Vec<(i32, i32, i32, AnimalKind)> = Vec::new();
    for a in animals {
        let (ax, az) = a.pos(app.tick);
        let gx = ax as i32; let gz = az as i32;
        // 跳过水域上的动物（游走可能越界到水里）
        let info = iso::tile_at(gx, gz);
        if matches!(info.terrain, Terrain::DeepWater | Terrain::Water) { continue; }
        let gh = app.edits.height(gx, gz, info.height) as i16;
        let (px, py) = iso::project_f(ax, az, gh, &app.cam, CX, CY);
        if px < 8 || px > WIN_W - 8 || py < VIEW_TOP + 8 || py > WIN_H - TRAY_H - 8 { continue; }
        adraw.push((gx + gz, px, py, a.kind));
    }
    adraw.sort_by_key(|v| v.0);
    for (_, px, py, kind) in adraw {
        draw_animal(hdc, px, py, kind, app.cam.zoom);
    }

    // 悬停格高亮
    if let Some((gx, gz)) = app.hover {
        let (px, py) = iso::project(gx, gz, layer, &app.cam, CX, CY);
        let hw = ((iso::TW as f64 / 2.0) * app.cam.zoom) as i32;
        let hh = ((iso::TH as f64 / 2.0) * app.cam.zoom) as i32;
        let pen = CreatePen(0, 2, if app.selected_build.is_some() { ACCENT } else { TEXT });
        let old = SelectObject(hdc, pen as HGDIOBJ);
        MoveToEx(hdc, px, py - hh, core::ptr::null_mut());
        LineTo(hdc, px + hw, py); LineTo(hdc, px, py + hh);
        LineTo(hdc, px - hw, py); LineTo(hdc, px, py - hh);
        SelectObject(hdc, old); DeleteObject(pen as HGDIOBJ);

        // 悬停预览建筑（半透明用亮线框代替）
        if let Some(k) = app.selected_build {
            iso::draw_cube(hdc, gx, gz, layer, k.height(), &app.cam, CX, CY, k.color(), true);
        }
    }
}

/// 画一只动物：椭圆身体 + 头 + 腿，带轻微上下浮动。
unsafe fn draw_animal(hdc: HDC, px: i32, py: i32, kind: AnimalKind, zoom: f64) {
    let s = ((kind.size() as f64) * zoom).max(2.0) as i32;
    let bob = ((py as f64 * 0.7) as i32) % 2; // 用坐标做轻微相位差，免全局状态
    let cy = py - s - bob;
    let col = kind.color();
    // 腿
    let pen = CreatePen(0, 1, shade_c(col, 0.7));
    let oldp = SelectObject(hdc, pen as HGDIOBJ);
    MoveToEx(hdc, px - s / 2, cy + s, core::ptr::null_mut());
    LineTo(hdc, px - s / 2, cy + s + 3);
    MoveToEx(hdc, px + s / 2, cy + s, core::ptr::null_mut());
    LineTo(hdc, px + s / 2, cy + s + 3);
    SelectObject(hdc, oldp); DeleteObject(pen as HGDIOBJ);
    // 身体 + 头（同一画刷）
    let b = CreateSolidBrush(col);
    let old = SelectObject(hdc, b as HGDIOBJ);
    Ellipse(hdc, px - s, cy - s / 2, px + s, cy + s);
    let hs = (s * 2 / 3).max(2);
    Ellipse(hdc, px + s - hs / 2, cy - s / 2 - hs / 2, px + s + hs / 2, cy - s / 2 + hs / 2);
    SelectObject(hdc, old); DeleteObject(b as HGDIOBJ);
}

unsafe fn shade_c(c: COLORREF, f: f32) -> COLORREF {
    let r = (((c & 0xFF) as f32) * f).clamp(0.0, 255.0) as u32;
    let g = ((((c >> 8) & 0xFF) as f32) * f).clamp(0.0, 255.0) as u32;
    let b = ((((c >> 16) & 0xFF) as f32) * f).clamp(0.0, 255.0) as u32;
    r | (g << 8) | (b << 16)
}

// ---- HUD --------------------------------------------------------------------

unsafe fn draw_hud(hdc: HDC, app: &App) {
    // 顶部状态栏
    rect_fill(hdc, 0, 0, WIN_W, STATUS_H, PANEL);
    frame(hdc, 0, STATUS_H - 1, WIN_W, 1, LINE);
    let p = &app.world.power;
    let cen = &app.fauna.last_census;
    let daytxt = format!("远岸 FAR SHORE   │   DAY {:03} {:02}:00   │   电 {:.0}kWh   水 {:.0}L   货舱 {:.0}kg   │   层 y{} {:.1}x   │   动物 鸡{} 羊{} 牛{}",
        app.world.day, (app.day_phase * 24.0) as i32,
        p.stored_kwh, app.world.water.tank_capacity_l, app.world.cargo.total_kg(),
        app.cam.layer, app.cam.zoom, cen[0], cen[1], cen[2]);
    text(hdc, &daytxt, 16, 8, ACCENT, true);
    let hint = "WASD 移动 · 滚轮缩放 · Q/E 切层 · 空格推进一天 · 1查看 2采矿 3挖掘 4放置 · 右键拆除";
    text(hdc, hint, 16, 32, DIM, false);

    // 工具栏（状态栏下方）
    draw_bar(hdc, app);

    // 选中格信息卡（右上）
    if let Some(CellKey(gx, gy, gz)) = app.selected_cell {
        let info = iso::tile_at(gx, gz);
        let bx = WIN_W - 300; let by = VIEW_TOP + 14;
        rect_fill(hdc, bx, by, 286, 150, PANEL2);
        frame(hdc, bx, by, 286, 150, LINE);
        text(hdc, "格信息 / CELL", bx + 12, by + 10, ACCENT, true);
        let ore_line = if let Some(k) = info.ore_kind {
            let left = app.deposits.reserve_cloned(gx, gz);
            format!("矿脉  {} {}% · 余 {:.0}kg", k.label(), info.ore_pct, left)
        } else { "矿脉  无".into() };
        let lines = [
            format!("坐标  ({}, y{}, {})", gx, gy, gz),
            format!("地形  {}", terrain_label(app.edits.terrain(gx, gz, info.terrain))),
            format!("资源带  {}", info.zone.label()),
            ore_line,
            format!("建筑  {}", app.buildings.get(&CellKey(gx, gy, gz))
                .map(|b| b.kind.label().to_string()).unwrap_or_else(|| "空".into())),
            format!("工具  {}", app.tool.label()),
        ];
        for (i, l) in lines.iter().enumerate() { text(hdc, l, bx + 12, by + 36 + i as i32 * 18, TEXT, false); }
    }

    // 小地图（右下，俯视）
    draw_minimap(hdc, app);

    // 最近日志（左下，音乐开关上方）：带深色背景框，避免与地图线条混叠。
    let logx = 12; let logy = WIN_H - TRAY_H - 122;
    let recent: Vec<&String> = app.log.iter().rev().take(5).collect();
    rect_fill(hdc, logx - 6, logy - 6, 420, 5 * 18 + 10, PANEL2);
    frame(hdc, logx - 6, logy - 6, 420, 5 * 18 + 10, LINE);
    for (i, l) in recent.iter().enumerate() {
        text(hdc, l, logx, logy + i as i32 * 18, if i == 0 { ACCENT } else { DIM }, false);
    }

    // 底部建造托盘
    let ty = WIN_H - TRAY_H;
    rect_fill(hdc, 0, ty, WIN_W, TRAY_H, PANEL);
    frame(hdc, 0, ty, WIN_W, 1, LINE);
    text(hdc, "建造:", 16, ty + 34, ACCENT, true);
    let kinds = BuildKind::all();
    let bw = 108; let start = 180;
    for (i, k) in kinds.iter().enumerate() {
        let x = start + i as i32 * bw;
        let sel = app.selected_build == Some(*k);
        let bg = if sel { PANEL2 } else { BG };
        rect_fill(hdc, x, ty + 8, bw - 6, TRAY_H - 16, bg);
        frame(hdc, x, ty + 8, bw - 6, TRAY_H - 16, if sel { ACCENT } else { LINE });
        // 颜色方块示意
        rect_fill(hdc, x + 8, ty + 20, 20, 20, k.color());
        text(hdc, k.label(), x + 34, ty + 24, if sel { ACCENT } else { TEXT }, sel);
    }
    // 音乐开关
    let mlabel = if app.music_on { "音乐: 开" } else { "音乐: 关" };
    rect_fill(hdc, 12, ty + 8, 130, TRAY_H - 16, if app.music_on { PANEL2 } else { BG });
    frame(hdc, 12, ty + 8, 130, TRAY_H - 16, if app.music_on { ACCENT } else { LINE });
    text(hdc, mlabel, 24, ty + 34, if app.music_on { ACCENT } else { DIM }, app.music_on);
}

/// 工具栏：1查看 2采矿 3挖掘 4放置 + 放置方块类型选择。
unsafe fn draw_bar(hdc: HDC, app: &App) {
    rect_fill(hdc, 0, STATUS_H, WIN_W, BAR_H, PANEL2);
    frame(hdc, 0, VIEW_TOP - 1, WIN_W, 1, LINE);
    let tools = [Tool::Inspect, Tool::Mine, Tool::Dig, Tool::Place];
    let bw = 96; let start = 300;
    for (i, t) in tools.iter().enumerate() {
        let x = start + i as i32 * bw;
        let sel = app.tool == *t;
        rect_fill(hdc, x, STATUS_H + 5, bw - 6, BAR_H - 10, if sel { PANEL } else { BG });
        frame(hdc, x, STATUS_H + 5, bw - 6, BAR_H - 10, if sel { ACCENT } else { LINE });
        let label = format!("{} {}", t.hotkey(), t.label());
        text(hdc, &label, x + 12, STATUS_H + 13, if sel { ACCENT } else { TEXT }, sel);
    }
    // 放置类型色块
    let px0 = 300 + 4 * bw + 20;
    let kinds = [Terrain::Grass, Terrain::Sand, Terrain::Rock, Terrain::Water,
                 Terrain::Forest, Terrain::Snow];
    text(hdc, "方块:", px0 - 52, STATUS_H + 13, DIM, false);
    let cur_idx = app.place_kind_index();
    for (i, k) in kinds.iter().enumerate() {
        let x = px0 + i as i32 * 46;
        rect_fill(hdc, x, STATUS_H + 7, 42, BAR_H - 14, k.color());
        if app.tool == Tool::Place && i == cur_idx {
            frame(hdc, x - 2, STATUS_H + 5, 46, BAR_H - 10, ACCENT);
        } else { frame(hdc, x, STATUS_H + 7, 42, BAR_H - 14, LINE); }
    }
    // 右侧提示当前工具
    let tip = format!("当前: {}", app.tool.label());
    text(hdc, &tip, WIN_W - 120, STATUS_H + 13, ACCENT, true);
}

unsafe fn draw_minimap(hdc: HDC, app: &App) {
    let size = 176;
    let mx = WIN_W - size - 12;
    let my = VIEW_TOP + 156;
    rect_fill(hdc, mx, my, size, size, BG);
    frame(hdc, mx, my, size, size, LINE);
    // 以相机为中心，1 像素 ≈ 3 格
    let scale = 3.0;
    for py in 0..size {
        for px in 0..size {
            let gx = (app.cam.cx + (px - size / 2) as f64 * scale) as i32;
            let gz = (app.cam.cz + (py - size / 2) as f64 * scale) as i32;
            let info = iso::tile_at(gx, gz);
            let c = if info.ore_grade > 0 { AMBER } else { shade_c(info.terrain.color(), 0.9) };
            SetPixel(hdc, mx + px, my + py, c);
        }
    }
    // 中心十字 = 相机
    let cxp = mx + size / 2; let cyp = my + size / 2;
    let pen = CreatePen(0, 1, RED);
    let old = SelectObject(hdc, pen as HGDIOBJ);
    MoveToEx(hdc, cxp - 6, cyp, core::ptr::null_mut());
    LineTo(hdc, cxp + 6, cyp);
    MoveToEx(hdc, cxp, cyp - 6, core::ptr::null_mut());
    LineTo(hdc, cxp, cyp + 6);
    SelectObject(hdc, old); DeleteObject(pen as HGDIOBJ);
    text(hdc, "小地图 · 俯视", mx + 6, my + 6, TEXT, false);
}

unsafe fn draw(hdc: HDC, app: &App) {
    rect_fill(hdc, 0, 0, WIN_W, WIN_H, BG);
    draw_world(hdc, app);
    draw_hud(hdc, app);
}

// ---- 消息循环 ---------------------------------------------------------------

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let memdc = CreateCompatibleDC(hdc);
            let hbm = CreateCompatibleBitmap(hdc, WIN_W, WIN_H);
            let oldbm = SelectObject(memdc, hbm);
            app_with!(|a: &App| draw(memdc, a));
            BitBlt(hdc, 0, 0, WIN_W, WIN_H, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, oldbm);
            DeleteObject(hbm);
            DeleteDC(memdc);
            EndPaint(hwnd, &ps); 0
        },
        WM_TIMER => {
            app_with!(|a: &mut App| {
                a.update_input();
                a.tick += 1;
                // 相机附近区块按需生成动物（无限地图适配）
                if a.tick % 15 == 0 { a.fauna.ensure_near(a.cam.cx, a.cam.cz); }
                if !a.paused && a.tick % 120 == 0 { // 每 ~60s 推进一个昼夜刻
                    a.day_phase = (a.day_phase + 1.0 / 96.0) % 1.0;
                }
            });
            InvalidateRect(hwnd, core::ptr::null(), FALSE); 0
        },
        WM_MOUSEMOVE => {
            let x = loword(lp); let y = hiword(lp);
            app_with!(|a: &mut App| {
                if a.dragging {
                    let dx = x - a.last_mouse.0;
                    let dy = y - a.last_mouse.1;
                    let pan = 1.0 / a.cam.zoom;
                    a.cam.cx -= ((dx - dy) as f64 * pan) / iso::TW as f64 * 2.0;
                    a.cam.cz += ((dx + dy) as f64 * pan) / iso::TW as f64 * 2.0;
                }
                a.last_mouse = (x, y);
                if y >= VIEW_TOP && y < WIN_H - TRAY_H {
                    a.hover = Some(iso::unproject(x, y, a.cam.layer, &a.cam, CX, CY));
                } else { a.hover = None; }
            });
            InvalidateRect(hwnd, core::ptr::null(), FALSE); 0
        },
        WM_LBUTTONDOWN => {
            let x = loword(lp); let y = hiword(lp);
            // 世界区拖动平移（未按建筑时）
            let placing = app_with!(|a: &App| a.selected_build.is_some());
            if !placing && y >= VIEW_TOP && y < WIN_H - TRAY_H {
                app_with!(|a: &mut App| { a.dragging = true; a.last_mouse = (x, y); });
                SetCapture(hwnd);
            }
            app_with!(|a: &mut App| a.on_left_down(x, y));
            InvalidateRect(hwnd, core::ptr::null(), FALSE); 0
        },
        WM_LBUTTONUP => {
            app_with!(|a: &mut App| a.dragging = false);
            ReleaseCapture(); 0
        },
        WM_RBUTTONDOWN => {
            let x = loword(lp); let y = hiword(lp);
            app_with!(|a: &mut App| a.on_right_down(x, y));
            InvalidateRect(hwnd, core::ptr::null(), FALSE); 0
        },
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) as i16) as f64;
            app_with!(|a: &mut App| {
                a.cam.zoom = (a.cam.zoom + delta * 0.001).clamp(0.35, 3.0);
            });
            InvalidateRect(hwnd, core::ptr::null(), FALSE); 0
        },
        WM_KEYDOWN => {
            match wp as i32 {
                0x20 => app_with!(|a: &mut App| a.advance_day()),          // Space
                0x51 => app_with!(|a: &mut App| a.cam.layer = (a.cam.layer - 1).max(-3)), // Q
                0x45 => app_with!(|a: &mut App| a.cam.layer = (a.cam.layer + 1).min(8)),  // E
                0x1B => app_with!(|a: &mut App| { a.selected_build = None; a.tool = Tool::Inspect; }), // Esc
                0x31 => app_with!(|a: &mut App| { a.tool = Tool::Inspect; a.selected_build = None; }), // 1
                0x32 => app_with!(|a: &mut App| { a.tool = Tool::Mine; a.selected_build = None; }),    // 2
                0x33 => app_with!(|a: &mut App| { a.tool = Tool::Dig; a.selected_build = None; }),     // 3
                0x34 => app_with!(|a: &mut App| { a.tool = Tool::Place; a.selected_build = None; }),   // 4
                _ => {}
            }
            InvalidateRect(hwnd, core::ptr::null(), FALSE); 0
        },
        WM_DESTROY => { unsafe { crate::audio::stop(); } PostQuitMessage(0); 0 },
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn run() {
    unsafe {
        APP = Some(App::new());
        let h_inst = get_module_handle();
        let cls = utf16("FarShoreIsoWindow");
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
        let title = utf16("远岸 FAR SHORE — 2.5D 等距沙盒");
        let hwnd = CreateWindowExW(0, cls.as_ptr(), title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE, 40, 30, WIN_W, WIN_H + 38,
            core::ptr::null_mut(), core::ptr::null_mut(), h_inst, core::ptr::null_mut());
        if hwnd.is_null() { return; }
        ShowWindow(hwnd, SW_SHOW); UpdateWindow(hwnd);
        SetTimer(hwnd, TIMER_ID, 32, core::ptr::null_mut()); // ~30 FPS
        let mut msg: MSG = core::mem::zeroed();
        while GetMessageW(&mut msg, core::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg); DispatchMessageW(&msg);
        }
    }
}

#[link(name = "kernel32")]
extern "system" { fn GetModuleHandleA(lp: *const i8) -> HINSTANCE; }

unsafe fn get_module_handle() -> HINSTANCE { GetModuleHandleA(core::ptr::null()) }
