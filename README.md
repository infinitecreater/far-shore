# 远岸 FAR SHORE · M0 原型

Rust + macroquad 实现的 2.5D 等距工业生存原型。纯程序化几何，无音乐与美术资源。

## 快速开始

```bash
cargo test        # 37 项单元与守恒测试
cargo build
cargo run         # 启动游戏
```

工具链固定在 `.cargo/config.toml` 与 `rust-toolchain.toml`（GNU + MinGW-w64），用于规避本机 MSVC 缺少 Windows SDK Lib 的链接问题。存档写入项目根目录的 `far_shore_save.ron`（F5 保存 / F9 载入）。

## 代码地图

| 文件 | 职责 | 什么时候改它 |
| --- | --- | --- |
| `main.rs` | 窗口配置、主循环、主菜单/游戏状态切换、鼠标拾取与放置/拆除 | 渲染顺序、相机、帧级流程 |
| `menu.rs` | 主页面（标题、任务简报、开始/继续按钮、操作说明） | 改主菜单外观与按钮 |
| `input.rs` | **所有键位绑定**、动作分发、移动输入、顶栏提示文本 | 新增/改快捷键、新增 UI 动作 |
| `ui.rs` | HUD、面板、按钮、`UiAction`/`UiState` 定义 | 新增界面元素、面板布局 |
| `render.rs` | 相机投影、地形柱与建筑绘制、统一字号缩放 | 视觉表现、投影规则 |
| `world.rs` | 世界状态、`Command` 唯一写入口、库存取用、日结算、断言与存档序列化 | 新增游戏命令、核心规则 |
| `player.rs` | 玩家状态、体积、跳跃与重力物理 | 新增移动能力（冲刺/攀爬等） |
| `collision.rs` | AABB 碰撞、地形陡坎、建筑体积、支撑高度 | 碰撞规则 |
| `build.rs` | 放置校验、建筑实例与朝向 | 新增放置限制、占地规则 |
| `farm.rs` | 作物定义、田块状态、生长/灌溉/收获 | 新增作物或农事机制 |
| `sim.rs` | 时钟、天气、电力网格 | 环境系统 |
| `inventory.rs` | 库存容器与质量守恒 | 库存规则 |
| `types.rs` | 坐标、确定性哈希、近带/远带矿脉、水域、地形高度 | 地形生成、水体分布、远带资源 |
| `data/items.ron`, `data/buildings.ron` | 物品与建筑的数据定义 | **加物品/建筑优先改这里** |

## 数据流

```
键盘/鼠标 → input::poll_actions() → UiAction
          → input::handle_action() → World::execute(Command) → Effect
          → 事件日志 + HUD 浮动提示
```

`World::execute` 是**唯一写入口**：前置检查 → 扣源 → 加目标 → 守恒断言 → 日志。任何新游戏行为都应走 `Command`，不要直接改 `World` 字段，否则守恒断言与测试会失效。

## 如何添加内容

**新物品**：在 `data/items.ron` 加一条定义（id / 名称 / 质量 / 颜色 / 类别），无需改代码。

**新建筑**：在 `data/buildings.ron` 加一条定义即可，`build_order` 由 `Defs::load()` 从建筑列表自动生成，无需手改。若尺寸/占位逻辑有特殊需求，再改 `build.rs`；若需特殊产出，在 `world.rs` 的 `settle_day` 中加分支。

**新作物**：在 `farm.rs` 的 `CropKind` 加变体并实现其生长参数方法，再补种子定义与测试。

**新按键**：只需三步——
1. `input.rs` 的 `key_bindings()` 加一行 `(KeyCode::X, UiAction::NewAction)`；
2. `ui.rs` 的 `UiAction` 加变体，`input.rs` 的 `handle_action()` 加分支；
3. 更新 `input.rs` 的 `HELP_TEXT`（UI 顶栏自动引用，不要改 `ui.rs` 里的字符串）。

**新游戏命令**：在 `world.rs` 的 `Command` 枚举加变体 → `execute()` 加分派 → 实现私有处理函数（内部用 `take`/`store` 操作库存）→ 补测试断言资源守恒。

**新玩家能力**：在 `player.rs` 加状态字段与 `impl World` 物理方法；需要存档持久化的字段不要加 `#[serde(skip)]`。

**新地形/矿脉**：`types.rs` 的 `near_band_node`（近带手工矿点）、`far_band_node`（远带按种子程序化生成）与 `water_at`（确定性湖泊），改完补一个确定性测试。新地形类型需同步 `TerrainKind` 的 `label`/`color` 与 `collision.rs` 的通行判定。

**取水**：靠近水格按 F（`Command::CollectWater`）把水装进水袋/背包；水格不可通行也不可建造。

## 约定与已知取舍

- 坐标约定：**格子中心 = 整数坐标**，玩家出生在 `(0,0)`，地面高度按 `round` 取值。
- 启动进入主页面（开始新游戏/继续），游戏中按 Esc 返回主菜单；存档未丢失。
- 地图无限：地形以玩家为中心滚动渲染 45×45 格；远带矿脉按种子生成，越远品位越高。
- 水域按种子确定性生成（出生点 12 格内无水），水面低于陆地、带波纹；不可通行/建造，可靠近按 F 取水。
- 背包 40 kg 与货舱 1200 kg 分离：采集/进食优先背包，拆除/拆解回货舱，`Command::Stash` 需靠近着陆舱。
- 跳跃：仅着地可起跳，最高约 1.3 m；相机不再有层高，高度直接体现在投影上。
- 标记了 `#[allow(dead_code)]` 的字段/方法是有意的扩展点（数据定义字段、寻路查询、层投影等），不要当作死代码删除。
- 新增逻辑后请跑 `cargo test`；`execute()` 末尾的 `invariants()` 会在调试模式下拦截库存/占位不一致。
