# FAR SHORE / 远岸 —— Rust 桌面游戏

《远岸》设计文档 v5.2 的 Rust 实现：**可运行的 Windows 桌面游戏**（原生 Win32 窗口 + GDI 工业终端 UI），底层是确定性引擎。M0—M6 全系统核心逻辑 + 数据驱动资源填充位。

## 快速开始

```bash
# 环境：Rust 1.100+（本机 ~/.cargo/bin 未在 PATH，需先 export）
export PATH="$HOME/.cargo/bin:$PATH"
cd far-shore

cargo build                                  # 编译
cargo run -- gui                             # ★ 启动桌面游戏窗口
cargo run -- info                            # 查看命令
cargo run -- selftest                        # 9 项 headless 自检
cargo run -- simulate --days 60              # 60 天模拟
cargo run -- simulate --days 60 --csv out/sim60.csv --seed 12345
```

自检结果：9/9 通过（确定性对拍 ×2、零守恒错误、逐日账本、物品目录、元素表、快进时间口径）。

## 桌面游戏（§13/§14 · 2.5D 等距沙盒）

按设计文档 v5.2 第 4 行「Rust + 2.5D 等距」实现的可玩沙盒（纯 Rust + Win32 GDI，零外部 crate）：

- **无限地图**：确定性 fBm 噪声程序化生成，走到哪算到哪，无需预生成；地形含深水/浅水/沙地/草地/林地/岩地/雪原，随距离呈现**资源带梯度**（近 0-80 / 中 80-250 / 远 250-800 / 极远 800-3000 格），矿点密度与品位随距离提升
- **2.5D 等距视角**：2:1 菱形瓦片 + 立方体建筑，按 `x+z` 对角线深度排序保证遮挡；`GridPos{x,y,z}` 的 y 层高（§14.1，y=-3..8）
- **操作**：`WASD`/方向键平移，鼠标拖拽平移，**滚轮缩放**（0.35x—3x），`Q`/`E` 切层，空格推进一天（引擎 06:00 结算链），右键拆除建筑
- **自由建造**：底部 9 种建筑托盘（农田/畜栏/太阳能/电池/水泵/冶炼炉/温室/仓库/信标），选中后点击格子放置，不同高度/颜色；点击格子显示坐标/地形/资源带/矿脉信息卡
- **矿物系统**（§13.1）：14 种矿按资源带分布——近带金属矿/矿物/石灰石/硅砂，中带煤/硫/磷，远带铝土/锂/钛/铬/镍，极远带稀土/铀；每处矿点有**品位百分比**（Fe 45→72%）与**储量**（金属 65→400kg），用矿种专属颜色的菱形标记
- **动物系统**（§6）：鸡/羊/牛按地形确定性程序生成于草地/林地/沙地，缓慢游走，动物数量随距离变化；顶部实时统计鸡/羊/牛数量
- **方块交互**（工具栏 1-4）：
  - `1 查看`：点格子看信息卡
  - `2 采矿`：点矿点开采，原矿入货舱（`cargo`），储量递减直至枯竭（不可再生，§20 mine 动作）
  - `3 挖掘`：降低地形一层（y-1）
  - `4 放置`：抬高一并铺设指定方块（草地/沙地/岩地/水/林地/雪原）
  - 地形改造持久化在 `TerrainEdits`，小地图与信息卡实时反映
- **小地图**：右下角俯视缩略图，实时反映地形与相机位置
- **引擎联动**：顶部 DAY/电量/水量/货舱来自确定性引擎 `World`，建造与结算互不干扰
- **音乐**：左下角开关，播放 **AI 生成的 BGM** `assets/audio/bgm.mp3`（科幻工业荒原纯音乐，约 3.5 分钟，MCI 循环）；缺失时回退 `bgm.wav`
- **美术**：AI 生成的工业线稿图标在 `assets/icons/*.bmp`（早期页签 UI 保留素材，当前沙盒建造托盘用彩色方块标识建筑）

截图：`out/game-screenshot.bmp`（`python tools/screenshot.py` 可重截）、`out/build-test.png`（建造验证）、`out/mine-test.png`（采矿验证：货舱 0→25kg + 矿种/品位日志）。

> 实现模块：`src/iso.rs`（等距投影 + 无限地形 + 矿种 + GDI 原语）、`src/sandbox.rs`（动物群/矿点储量/地形改造运行时状态）、`src/client.rs`（沙盒客户端 + 工具交互）。调试命令：`./far-shore-sim mapinfo`（地形分布）、`faunainfo`（动物统计）、`orepos`（矿点屏幕坐标）。

### AI 图标素材

`assets/icons/raw/` 是 ImageGen 原始 PNG（512×512，带水印），`assets/icons/*.bmp` 是裁掉水印、缩放到 28×28 的 GDI 可用位图。重生成流程：

```bash
# 1. 用 ImageGen 按 assets/icons/raw 的 prompt 生成 PNG（工业线稿风格）
# 2. 转 BMP（纯 Python 标准库，无需 PIL）
python tools/png2bmp.py
```

7 个图标：overview(雷达) / farm(幼苗) / ranch(动物) / industry(齿轮工厂) / bio(烧瓶) / inventory(货箱) / log(终端)。
启动时 `load_icons()` 用 `LoadImageW(..., 28, 28, LR_LOADFROMFILE)` 加载；BMP 必须是**标准底向上**格式（顶向下负高度不被 LoadImage 接受）。

## 架构（§22.4）

```
src/
  types.rs       统一 ID / ActionError / Effect 账本 / 元素表 / 时间常量
  rng.rs         SplitMix64 确定性 RNG；hash(seed,day,id,seq)；天气
  data.rs        KEY_ITEMS 占位目录 + RON 文本读取（资源填充入口）
  inventory.rs   ItemDef/ItemState/StateMask/Matter/Inventory/Device/Registry
  industry.rs    配方、电力网、水网、沼气、发电机/电池/耗电设备
  farm.rs        作物、地块、虫害、留种、pending_effects、收获结算
  ranch.rs       畜栏、饲料、粪肥溢出警告、动物日结算
  bio.rs         菌种、发酵、染菌、温控、8h/天窗口
  metallurgy.rs  高炉/转炉/连铸、钢级、电解铝、副产物回路
  chemical.rs    硫酸/氯碱/炸药/水泥/玻璃/精细化工
  electronics.rs PCB 蚀刻、光刻机、超净车间、芯片（D13）
  energy.rs      太阳能/电池/离心/辐射/核反应堆（D10）
  world.rs       World + Command 单一写入口 + 06:00 固定结算顺序
  sim.rs         headless 模拟器、CSV 账本、确定性对拍
  win32.rs       纯 std 的 Win32 API 声明（user32/gdi32/winmm，零外部依赖）
  iso.rs         2.5D 等距核心：投影双向变换、无限程序化地形（fBm）、资源带、14 种矿、GDI 瓦片/立方体
  sandbox.rs     运行时实体：动物程序化生成与游走、矿点储量（开采消耗）、地形改造（挖掘/放置）
  client.rs      2.5D 沙盒客户端：无限平移/缩放/切层、建造、工具交互（采矿/挖掘/放置）、小地图、引擎联动
  audio.rs       winmm 播放：MCI 循环 MP3（AI BGM）+ 合成 WAV 兜底
  main.rs        CLI: gui / info / selftest / simulate / mapinfo(地形诊断)
```

## 核心契约

| 契约 | 实现 |
|---|---|
| 单一写入口 | 所有状态变更经 `World::execute(Command)`，禁止外部直接改字段 |
| 确定性 | 随机只来自 `hash(seed, day, id, seq)`；相同 seed 两次对拍逐日一致 |
| 守恒 | 每条命令返回 `Effect` 账本；纯转移强制 `assert_transfer_conserved()` |
| 固定顺序 | `World::advance_day()` 严格按 §22.3：生物→电/沼气→水→农业→畜牧→能源→设备 |
| 无负库存 | `Inventory::remove` 不足即报错；容量满返回 `StorageFull` |

## 资源填充位（未来扩展）

**所有数值与资源都集中在 `data/` 与 `src/data.rs`，改数据不改代码：**

| 文件 | 用途 |
|---|---|
| `data/items.ron` | 物品总表：质量、状态掩码、标签、相态、元素组成；`UNFILLED` 标记待填 |
| `data/recipes.ron` | 配方：输入输出、工时、电量、磨损；含 D8/D11 锚点 |
| `data/crops.ron` | 作物：生育期、耗水耗肥、产量、留种规则 |
| `data/animals.ron` | 动物：数量、日耗、产出、粪肥、成熟天 |
| `data/buildings.ron` | 建筑：建材、电力、分层、占地；含 D14 天线 |
| `data/reactions.ron` | 化工/生物反应 + 勘探白名单（D7） |
| `data/products.ron` | D1—D14 故意难度契约：显示值 / 结算真值 / 发现途径 |
| `src/data.rs::KEY_ITEMS` | 内置物品目录（RON 缺失时回落） |
| `assets/icons/` | 图标占位；放 `<id>.png` 后 UI 自动替换字形回退 |

当前 `ron` crate 未启用（本环境无完整 MSVC Build Tools，proc-macro 无法可靠构建），RON 文件作为**数据源模板**由手写解析器读取。`data.rs::load_ron_text()` 已预留加载入口；在完整工具链环境可启用 `ron` 依赖做结构化反序列化。

## 关于本机工具链

本机 Rust 1.100.1 已安装在 `~/.cargo/bin`（自己的下载），但缺少 VS C++ Build Tools（无 `link.exe`、无 Windows SDK Lib）。项目通过 `tools/` 下的自建链接方案工作：

- `tools/make_import_libs.py`：从系统 DLL 导出表生成 `.lib` 导入库
- `tools/make_crt_stub.py`：生成最小 COFF CRT 启动桩（EXE + DLL 双模式）
- `tools/lldwrap.rs`：包装 `rust-lld`，自动识别 `/DLL` 并选择桩

因此 `cargo build` / `cargo run` 正常；`cargo test` 因 libtest harness 依赖完整 CRT 的 `#[thread_local]` 析构器而无法运行（链接成功但运行时 TLS 初始化失败）。**所有逻辑验证已迁移到 `cargo run -- selftest` 的 headless 自检**。在装有 VS C++ Build Tools 的环境，删除 `.cargo/config.toml` 的 `linker` 覆盖即可恢复标准 `cargo test`。

**关键兼容修复**：新版本 Rust std 的 `HashMap` 依赖 `ProcessPrng` + `#[thread_local]`，自制 CRT 桩无 TLS 目录会导致一用 HashMap 就段错误。引擎已全面改用 `BTreeMap`（所有 key 类型实现 `Ord`），彻底绕开该依赖，桌面 GUI 与 headless 均稳定。`.cargo/config.toml` 用 `lld-link.exe` 直接链接（无需包装器）。

## 设计文档锚点

- D1 休眠 2.0 s/天、tick 不压缩；D7 催化剂仅勘探；D8 发酵 8h/天=72 kWh
- D10 辐射 μSv/h 真值；D11 备件 0.5→1.0 kg；D13 蚀刻 0.5 L/块
- D14 天线电子件缺口 38—43；D19 粪肥第 15 天警告、60 天盈余 32
- 06:00 固定结算；清醒 720 s/天；10 Hz tick = 7200/游戏日
