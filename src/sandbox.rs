/* ============================================================
 * FAR SHORE / 沙盒运行时实体层（纯 std）
 *
 * 承载"会变化、需存储"的沙盒状态，与 iso.rs 的"静态纯函数地形"分工：
 *   1. Animal      —— 程序化生成的动物（§6 鸡/羊/牛），缓慢游走
 *   2. OreDeposits —— 矿点剩余储量（开采消耗，枯竭后不再产出）
 *   3. TerrainEdits—— 方块交互的地形改造（挖低/垫高/放置）
 * 全部用 BTreeMap，规避自制 CRT 桩下 HashMap 的 TLS 崩溃。
 * ============================================================ */
use std::collections::BTreeMap;
use crate::iso::{self, Terrain, Zone};

// ---- 动物（§6.3 动物表）----------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimalKind { Chicken, Sheep, Cattle }

impl AnimalKind {
    pub fn label(self) -> &'static str {
        match self { AnimalKind::Chicken => "鸡", AnimalKind::Sheep => "羊", AnimalKind::Cattle => "牛" }
    }
    pub fn color(self) -> u32 {
        match self { AnimalKind::Chicken => 0xE8_D8_A8, AnimalKind::Sheep => 0xD8_D8_D0,
                     AnimalKind::Cattle => 0x8A_6A_52 }
    }
    pub fn size(self) -> i32 {
        match self { AnimalKind::Chicken => 5, AnimalKind::Sheep => 7, AnimalKind::Cattle => 10 }
    }
    /// 日产出的说明文字（§6.3）
    pub fn product(self) -> &'static str {
        match self { AnimalKind::Chicken => "蛋 4 枚/天", AnimalKind::Sheep => "奶 3L·毛",
                     AnimalKind::Cattle => "奶 10L/天" }
    }
}

/// 单只动物：锚点格 + 游走相位。真实位置由 tick 确定性推导，无需逐帧存坐标。
#[derive(Clone)]
pub struct Animal {
    pub id: u32,
    pub kind: AnimalKind,
    pub ax: f64,          // 锚点格坐标 x
    pub az: f64,          // 锚点格坐标 z
    pub speed: f64,       // 游走速度系数
    pub phase: f64,       // 相位偏移
}

impl Animal {
    /// 当前世界格坐标（确定性缓慢游走，范围在锚点 ±1.2 格内）。
    pub fn pos(&self, tick: u32) -> (f64, f64) {
        let t = tick as f64 * 0.004 * self.speed + self.phase;
        let x = self.ax + t.sin() * 1.2;
        let z = self.az + (t * 1.3 + self.phase).cos() * 1.2;
        (x, z)
    }
}

/// 动物群管理器：以"区块"为单位确定性生成，相机走到哪生成到哪，天然适配无限地图。
pub struct Fauna {
    pub animals: Vec<Animal>,
    spawned_chunks: BTreeMap<(i32, i32), bool>, // 已生成过的区块
    next_id: u32,
    pub last_census: [u32; 3], // 鸡/羊/牛数量统计
}

impl Fauna {
    pub fn new() -> Self {
        Fauna { animals: Vec::new(), spawned_chunks: BTreeMap::new(), next_id: 1,
                last_census: [0, 0, 0] }
    }

    /// 确保相机附近的动物已生成（确定性：同一格永远同一结果）。
    /// 直接遍历相机周围格窗口，每格用 hash 决定是否投放，锚点天然落在视口菱形内。
    /// spawned_chunks 记录已处理过的"格窗口"，相机移动后处理新窗口，天然适配无限地图。
    pub fn ensure_near(&mut self, cx: f64, cz: f64) {
        let step = 6; // 相机每移动 6 格处理一个新窗口
        let wx = (cx / step as f64).floor() as i32;
        let wz = (cz / step as f64).floor() as i32;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let key = (wx + dx, wz + dz);
                if self.spawned_chunks.contains_key(&key) { continue; }
                self.spawned_chunks.insert(key, true);
                self.spawn_window(key.0 * step, key.1 * step, step, cx, cz);
            }
        }
        self.census();
    }

    /// 在 [ox, ox+step) × [oz, oz+step) 的格窗口内投放动物，锚点受相机视口菱形约束。
    fn spawn_window(&mut self, ox: i32, oz: i32, step: i32, camx: f64, camz: f64) {
        for gx in ox..ox + step {
            for gz in oz..oz + step {
                let t = iso::tile_at(gx, gz);
                // 只投放在可栖息地形
                if !matches!(t.terrain, Terrain::Grass | Terrain::Forest | Terrain::Sand) { continue; }
                // 相对相机的视口菱形约束（等距投影可见区）
                let rx = gx as f64 - camx;
                let rz = gz as f64 - camz;
                if (rx - rz).abs() > 15.0 || (rx + rz).abs() > 10.0 { continue; }
                // 确定性 hash：约 12% 的宜居格有动物
                let h = ((gx as i64) * 0x9E37_79B9 + (gz as i64) * 0xC2B2_AE3D + 0x4641_5253_484F_5245i64) as u64;
                let mut s = h ^ (h >> 30);
                s = s.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                s ^= s >> 27;
                let roll = (s & 0xFFFF) as f64 / 65535.0;
                if roll > 0.12 { continue; }

                let kind = match t.zone {
                    Zone::Near | Zone::Mid => if roll < 0.07 { AnimalKind::Chicken } else { AnimalKind::Sheep },
                    _ => if roll < 0.05 { AnimalKind::Chicken }
                         else if roll < 0.10 { AnimalKind::Sheep } else { AnimalKind::Cattle },
                };
                self.animals.push(Animal {
                    id: self.next_id, kind,
                    ax: gx as f64 + 0.5, az: gz as f64 + 0.5,
                    speed: 0.6 + ((s >> 16) & 0xFF) as f64 / 255.0 * 0.8,
                    phase: ((s >> 32) & 0xFFFF) as f64 / 65535.0 * 6.283,
                });
                self.next_id += 1;
            }
        }
    }

    fn census(&mut self) {
        let mut c = [0u32; 3];
        for a in &self.animals {
            let i = match a.kind { AnimalKind::Chicken => 0, AnimalKind::Sheep => 1, AnimalKind::Cattle => 2 };
            c[i] += 1;
        }
        self.last_census = c;
    }

    /// 视野裁剪：只返回相机附近 N 格内的动物引用。
    pub fn visible<'a>(&'a self, cx: f64, cz: f64, radius: f64) -> Vec<&'a Animal> {
        self.animals.iter().filter(|a| (a.ax - cx).abs() < radius && (a.az - cz).abs() < radius).collect()
    }
}

// ---- 矿点运行时储量 --------------------------------------------------------
/// key = (gx, gz)。首次访问某矿点时按静态储量初始化，之后记录开采后的剩余量。
pub struct OreDeposits {
    pub remaining: BTreeMap<(i32, i32), f32>,
    pub depleted: BTreeMap<(i32, i32), bool>,
}

impl OreDeposits {
    pub fn new() -> Self { OreDeposits { remaining: BTreeMap::new(), depleted: BTreeMap::new() } }

    pub fn reserve(&mut self, gx: i32, gz: i32) -> f32 {
        if let Some(&v) = self.remaining.get(&(gx, gz)) { return v; }
        let info = iso::tile_at(gx, gz);
        let v = info.ore_reserve;
        self.remaining.insert((gx, gz), v);
        v
    }

    /// 只读查询剩余储量（未初始化时返回静态值，不修改状态）。
    pub fn reserve_cloned(&self, gx: i32, gz: i32) -> f32 {
        self.remaining.get(&(gx, gz)).copied()
            .unwrap_or_else(|| iso::tile_at(gx, gz).ore_reserve)
    }

    /// 开采：返回实际采出 kg；枯竭后返回 0。
    pub fn mine(&mut self, gx: i32, gz: i32) -> f32 {
        if *self.depleted.get(&(gx, gz)).unwrap_or(&false) { return 0.0; }
        let cur = self.reserve(gx, gz);
        if cur <= 0.0 { self.depleted.insert((gx, gz), true); return 0.0; }
        let (take, left) = iso::mine_yield(cur, iso::tile_at(gx, gz).ore_pct);
        self.remaining.insert((gx, gz), left);
        if left <= 0.01 { self.depleted.insert((gx, gz), true); }
        take
    }
}

// ---- 地形改造（挖低 / 垫高 / 放置方块）------------------------------------
#[derive(Clone, Copy)]
pub struct TileEdit {
    pub height_delta: i8,  // 相对静态地形的层高变化
    pub place: Option<Terrain>, // 放置的方块地形（挖掘时为 None）
}

pub struct TerrainEdits {
    pub edits: BTreeMap<(i32, i32), TileEdit>,
}

impl TerrainEdits {
    pub fn new() -> Self { TerrainEdits { edits: BTreeMap::new() } }

    pub fn apply(&mut self, gx: i32, gz: i32, edit: TileEdit) {
        self.edits.insert((gx, gz), edit);
    }

    /// 计算某格最终高度（静态 + 改造）。
    pub fn height(&self, gx: i32, gz: i32, base: i8) -> i8 {
        let d = self.edits.get(&(gx, gz)).map(|e| e.height_delta).unwrap_or(0);
        (base + d).clamp(-3, 8)
    }

    /// 计算某格最终地形（放置方块会覆盖）。
    pub fn terrain(&self, gx: i32, gz: i32, base: Terrain) -> Terrain {
        self.edits.get(&(gx, gz)).and_then(|e| e.place).unwrap_or(base)
    }
}
