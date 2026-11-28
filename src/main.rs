//! FAR SHORE headless 引擎 CLI。
//!   cargo run -- simulate --days 60 [--seed 12345] [--csv out.csv]
//!   cargo run -- selftest
//!   cargo run -- info

use far_shore::sim::{self, DayRow, SimConfig};
use far_shore::world::DEFAULT_SEED;
use far_shore::{data, types};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn simulate(args: &[String]) {
    let days: u32 = arg(args, "--days").and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed: u64 = arg(args, "--seed").and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_SEED);
    let csv_path = arg(args, "--csv");

    let cfg = SimConfig { seed, days, demo_actions: arg(args, "--idle").is_none() };
    let report = sim::run(&cfg);

    println!("FAR SHORE 模拟完成: seed={} days={}", seed, days);
    println!("  守恒错误: {}   命令错误: {}", report.conservation_errors, report.command_errors);
    println!("  最终快照: {}", report.final_snapshot);
    if let Some(p) = csv_path {
        let mut out = String::from(DayRow::csv_header());
        out.push('\n');
        for r in &report.rows { out.push_str(&r.csv()); out.push('\n'); }
        if let Some(parent) = std::path::Path::new(&p).parent() {
            if !parent.as_os_str().is_empty() { std::fs::create_dir_all(parent).expect("创建 CSV 目录失败"); }
        }
        std::fs::write(&p, out).expect("写 CSV 失败");
        println!("  CSV 已写入: {p}");
    } else {
        println!("  首日: {:?}", report.rows.first().map(|r| &r.snapshot));
        println!("  末日: {:?}", report.rows.last().map(|r| &r.snapshot));
    }
}

fn selftest() {
    println!("FAR SHORE 自检（headless）");
    let mut pass = 0;
    let mut fail = 0;
    macro_rules! check {
        ($name:expr, $cond:expr) => {
            if $cond { println!("  [PASS] {}", $name); pass += 1; }
            else { println!("  [FAIL] {}", $name); fail += 1; }
        };
    }

    check!("确定性对拍 (seed=12345, 30天)", sim::deterministic(12345, 30));
    check!("确定性对拍 (seed=999, 14天)", sim::deterministic(999, 14));
    let r = sim::run(&SimConfig { seed: DEFAULT_SEED, days: 60, demo_actions: true });
    check!("60 天零守恒错误", r.conservation_errors == 0);
    check!("逐日账本行数 = 60", r.rows.len() == 60);
    check!("关键物品目录覆盖", data::KEY_ITEMS.len() >= 100);
    check!("元素表 16 项", types::ELEMENT_NAMES.len() == 16);
    check!("清醒 12min/天", (types::AWAKE_REAL_SECONDS_PER_DAY - 720.0).abs() < 1e-3);
    check!("休眠 2.0s/天", (types::DORMANCY_REAL_SECONDS_PER_DAY - 2.0).abs() < 1e-3);
    check!("10Hz tick = 7200/天", types::TICKS_PER_GAME_DAY_AWAKE == 7200);

    println!("\n结果: {} 通过, {} 失败", pass, fail);
    if fail > 0 { std::process::exit(1); }
}

fn info() {
    println!("FAR SHORE / 远岸 —— 设计文档 v5.2 的 Rust 确定性引擎");
    println!("  物品占位条目: {}", data::KEY_ITEMS.len());
    println!("  数据目录: {}", data::data_dir().display());
    println!("  默认种子: 0x{DEFAULT_SEED:016X}");
    println!("\n命令:");
    println!("  simulate --days N [--seed S] [--csv FILE] [--idle]");
    println!("  selftest");
    println!("  info");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("simulate") => simulate(&args[1..]),
        Some("selftest") => selftest(),
        Some("info") => info(),
        Some("gui") | None => {
            // 生成回退音乐（若 AI 素材不存在），保证开箱有声。
            let p = far_shore::audio::music_path();
            if !p.exists() {
                if let Some(parent) = p.parent() { let _ = std::fs::create_dir_all(parent); }
                let _ = far_shore::audio::generate_fallback_wav(&p);
            }
            far_shore::client::run();
        },
        Some("faunainfo") => {
            // 调试：输出相机附近生成的动物数量与种类统计。
            use far_shore::sandbox::Fauna;
            let mut f = Fauna::new();
            f.ensure_near(0.0, 0.0);
            println!("动物合计 {} 只：鸡 {} / 羊 {} / 牛 {}",
                f.animals.len(), f.last_census[0], f.last_census[1], f.last_census[2]);
        },
        Some("orepos") => {
            // 调试：输出视口内矿点的屏幕（客户端）坐标与矿种，供点击验证。
            use far_shore::iso::{self, Camera};
            let cam = Camera::new();
            let cx = 600; let cy = 92 + (620 - 92 - 92) / 2;
            let mut n = 0;
            for gx in -12..=12 {
                for gz in -12..=12 {
                    let t = iso::tile_at(gx, gz);
                    if t.ore_grade == 0 { continue; }
                    let (px, py) = iso::project(gx, gz, 0, &cam, cx, cy);
                    if px > 20 && px < 1180 && py > 110 && py < 500 {
                        let k = t.ore_kind.map(|k| k.label()).unwrap_or("?");
                        println!("矿 ({},{}) {} 品位{}% 储量{:.0}kg screen=({},{})",
                            gx, gz, k, t.ore_pct, t.ore_reserve, px, py);
                        n += 1;
                        if n >= 12 { break; }
                    }
                }
                if n >= 12 { break; }
            }
        },
        Some("mapinfo") => {
            use far_shore::iso::tile_at;
            use std::collections::BTreeMap;
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            let mut ores = 0usize;
            let mut hs: Vec<f64> = Vec::new();
            for x in -30..=30 {
                for z in -30..=30 {
                    let t = tile_at(x, z);
                    *counts.entry(t.terrain.label()).or_insert(0) += 1;
                    if t.ore_grade > 0 { ores += 1; }
                }
            }
            // 用公共采样近似高度分布（tile 不直接暴露 h，这里只列地形）
            println!("中心 61x61 地形分布:");
            for (k, v) in &counts { println!("  {}: {}", k, v); }
            println!("矿点: {} / {}", ores, 61*61);
            for x in -40..=40 {
                for z in -40..=40 {
                    hs.push(far_shore::iso::debug_height(x, z));
                }
            }
            hs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            if !hs.is_empty() {
                println!("高度分位: min={:.3} p10={:.3} p25={:.3} p50={:.3} p75={:.3} p90={:.3} max={:.3}",
                    hs[0], hs[hs.len()/10], hs[hs.len()/4], hs[hs.len()/2],
                    hs[hs.len()*3/4], hs[hs.len()*9/10], hs[hs.len()-1]);
            }
        },
        Some("genaudio") => {
            let p = far_shore::audio::music_path();
            if let Some(parent) = p.parent() { let _ = std::fs::create_dir_all(parent); }
            match far_shore::audio::generate_fallback_wav(&p) {
                Ok(_) => println!("回退环境音已生成: {}", p.display()),
                Err(e) => eprintln!("生成失败: {}", e),
            }
        },
        Some(other) => {
            eprintln!("未知命令: {other}");
            std::process::exit(2);
        }
    }
}
