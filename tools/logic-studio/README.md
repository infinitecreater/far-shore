# FAR SHORE Logic Studio

《远岸 FAR SHORE》**独立的开发期可视化 Rust 编程器** —— 用 Blockly 拖积木搭游戏逻辑，
生成可直接贴进 `far-shore` / `far-shore-framework-demo` 的 **Rust 源码**。

> **它是什么 / 不是什么**
>
> - ✅ 是：**另外一个独立运行的编辑器程序**，帮你（开发者）写游戏逻辑代码。
> - ✅ 产出：Rust 源码 —— `DaySystem` 实现、机器人程序函数、`selftest` 注册项。
> - ❌ 不是：游戏内容编辑器（不编辑物品 / 配方 / 建筑 / 地图数据）。
> - ❌ 不是：游戏内 UI 或运行时脚本引擎；它跑在浏览器里，跟游戏进程完全分开。
> - ❌ 不是：通用 Rust IDE；它只生成与本项目引擎 API 对齐的逻辑片段。
>
> 上一轮做的 `far-shore-blockly-editor`（给 demo 填 `data/*.txt` 的内容编辑器）是另一个东西；
> 本工具与它**互不依赖**，可以单独用。

---

## 1. 快速开始

**双击 `index.html`** 即可。纯静态、完全离线、零 npm、零构建、零服务：

- Blockly 9.3.3 已内置在 `vendor/`
- 不需要 `python serve.py`，不需要联网，不读写游戏的 `data/` 目录
- 工作区自动存浏览器 `localStorage`，关掉再开接着拖

打开就有一份示例程序：一个「阴雨天启动灌溉」的 `DaySystem`、一个机器人巡检程序、一个自检项；
右侧实时显示生成的 Rust。改积木 → 源码立刻变。

| 按钮 | 作用 |
|---|---|
| 载入示例 | 恢复内置示例（灌溉系统 + 巡检 + 自检） |
| 导入 / 导出工作区 | `.json` 存/取积木状态，可提交到仓库做版本管理 |
| 清空 | 清空工作区 |
| 复制 / 下载 .rs | 拿走生成的 Rust 源码 |

三个 tab：**Rust 源码** / **校验报告** / **使用说明**。

---

## 2. 三种入口积木 = 三种 Rust 结构

| 积木 | 生成 | 粘贴位置 |
|---|---|---|
| 每日系统 | `pub struct XxxSystem;` + `impl DaySystem`（`id` / `priority` / `tick`） | `src/systems.rs`；末尾注释给出 `w.add_system(...)` 那一行 |
| 机器人程序 | `pub fn xxx(w: &mut World) -> Vec<String>` | `src/systems.rs`；对应 §16 机器人脚本骨架 |
| 自检项 | `suite.add(name, \|w\| { ... Ok(()) })` | `main.rs::run_selftest()` |

语句积木：如果 / 否则、重复 N 次、当…循环、跳出、设置变量（设/加/减/乘）、
设置库存、生产、机器人动作、写日志、注释。
值积木：数字、变量、库存、世界状态（day / seed / 天气 / 电池 / 错误数）、
比较、与/或、非、四则运算、确定性随机、传感器。

---

## 3. 生成的 Rust 对齐真实 API（不是伪代码）

工具读的是 `far-shore-framework-demo/src/engine.rs` / `systems.rs` / `selftest.rs` 的真实签名：

```rust
w.get(item) / w.var(key) / w.set_var(key, v)
w.execute(Command::Set { item, kg })
w.execute(Command::Produce { recipe, times })
w.day / w.seed / w.invariant_errors / w.snapshot()
hash64(w.seed, w.day, id64(tag), seq)      // §22.2
DaySystem::{ id, priority, tick }
Suite::add(name, |w| -> Result<(), String>)
```

生成的代码**不含** `rand()`、系统时间、文件 IO、`println!`；所有状态变更走 `Command` 单一写入口
（§22.1）；`use` 行按实际引用生成，不会产生未使用的 import。

### 自动护栏（写进生成器，不靠人记）

| 风险 | 生成器做的事 |
|---|---|
| f32 用 `==` / `!=` | 改成 `(a-b).abs() < 1e-4f32` 容差比较 |
| 除以 0 | 改成 `((b).max(f32::EPSILON))` |
| 休眠期 tick 死循环 | `while` 自动插入 `__budget = 10000`（§16 沙箱 10,000 操作/tick） |
| 机器人程序失控 | 按 `BUDGET` 逐条计数，超出即 `return log` |
| `repeat` 次数过大 | 截到 10000 |
| 字符串里的 `{` `}` | 自动转义成 `{{` `}}`，不破坏 `format!` |
| 文本字段出现 `rand()` | 校验直接报错（§22.2） |
| `break` 在循环外 | 校验提示（否则 Rust 编译失败） |
| 未用变量 | 入口函数加 `let _ = &w;`，避免 unused warning |

**§16 机器人动作**目前生成的是带 `TODO(P2 §16)` 注释的**可编译占位**（`log.push(...)`）——
因为框架 demo 和主仓库还没有机器人模块（ROADMAP P2，W15—W26）。P2 实现后把注释换成真实调用即可，
不需要重搭积木。传感器同理：读 `w.var("sensor_x")`，由 P2 的引擎写入。

---

## 4. 校验报告

写进项目前的前置闸门：

- **错误**（阻止使用）：缺入口积木、非法 Rust 标识符（变量 key / 物品 id / 配方 id）、
  字段里出现 `rand()`、自检项名为空。
- **提示**（不阻止）：空表达式输入（按 `0f32` 处理）、游离积木、浮点相等已改容差、
  除法已加保护、循环已加预算、机器人动作是 P2 占位、传感器需 P2 写入、
  估算操作量超过单 tick 预算。

---

## 5. 三个扩展点，每个只改一处

| 想加什么 | 改哪里 |
|---|---|
| 一种积木 | `blocks.js` 的 `DEFS` + `index.html` 的 toolbox + `generators.js` 的 `valueOf()` 或 `stmtOf()` |
| 一种 Rust 结构 | `generators.js` 的 `topOf()` 加一个 case |
| 一条校验规则 | `generators.js` 的 `validate()` 加几行 |

关键设计：**生成器只读 `Blockly.serialization.workspaces.save()` 的纯 JSON**，不碰 Blockly 对象。
所以能在 Node 里单测（`node tests/run.js`，13 项），也能把生成结果塞进真实 crate 用 `rustc` 编译验证，
不受 Blockly 版本升级影响。

---

## 6. 与 ROADMAP 的对应

| 本工具 | 对应 |
|---|---|
| 每日系统 / 机器人程序生成 | P2 机器人与编程（W15—W26）、P1 数据填充后的系统层 |
| `DaySystem` / `Command` / `hash64` 约束 | §22 工程底座、§22.6 契约测试 |
| 自检项生成 | §6「周日收尾 selftest 全绿」 |
| 容差比较 / 除零保护 / 操作预算 | §16 沙箱、§24 硬约束 |
| 传感器 / 代测占位 | P4 测量体系、P2 传感器 |
| 纯静态离线、零依赖 | 周末制：不引入新工具链负担 |

**刻意留白**：不做存档回放、不做 GUI 渲染层、不做关卡编辑、不生成资源账 —— 这些分别属于
ROADMAP P7 / P6 / P3，不该塞进一个轻量开发期工具里。

---

## 7. 目录与验证

```
far-shore-logic-studio/
├── index.html          页面 + 工具箱（扩展点 1b）
├── style.css           §21.1 视觉（深灰 / 琥珀 / 薄荷 / 暗红）
├── blocks.js           23 种积木定义（扩展点 1a）
├── generators.js       纯 JSON -> Rust + 校验（扩展点 2 / 3）
├── app.js              装配 / 三个 tab / 复制下载 / 工作区导入导出
├── tests/run.js        node tests/run.js
├── vendor/             Blockly 9.3.3 离线包（Apache-2.0，原样分发）
└── README.md
```

验证方式：

```bash
node tests/run.js        # 14 项：三种入口 / 真实 API / 容差 / 除零 / hash64 / 预算 / 校验…
```

另外可把生成结果塞进真实 crate 用 `rustc --crate-type lib` 编译，确认不是「看着像 Rust」而是真能编译。

本地位置：`C:\Users\Administrator\Desktop\far-shore-logic-studio\`
仓库位置：`infinitecreater/far-shore` → 分支 `feature/game-logic-studio` → `tools/logic-studio/`
