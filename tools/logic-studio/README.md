# FAR SHORE Logic Studio · 普通 Rust 模式

**另外一个独立运行的开发期编辑器**：拖积木 → 生成**普通 Rust 源码**。
生成的文件只用标准库，可以直接 `rustc --edition 2021 generated.rs` 编译运行，
**不依赖 `far-shore` 引擎、`World` / `Command` / `DaySystem` / `hash64` / `Suite`，不依赖任何外部 crate**。

> **它是什么 / 不是什么**
>
> - ✅ 是：帮开发者写「普通 Rust 代码」的可视化编程器（fn / struct / impl / 控制流 / 表达式）。
> - ✅ 产出：一份完整、独立、可编译的 `.rs` 文件。
> - ❌ 不是：游戏内容编辑器（不碰物品 / 配方 / 建筑 / 地图数据）。
> - ❌ 不是：游戏内脚本引擎或运行时；它跑在浏览器里，跟游戏进程完全分开。
> - ❌ 不再绑定游戏框架 API —— 这是 v2 的调整重点，见 §2。

---

## 1. 快速开始

**双击 `index.html`** 即可。纯静态、完全离线、零 npm、零构建、零服务：

- Blockly 9.3.3 已内置在 `vendor/`
- 不需要 `serve.py`，不需要联网，不读写游戏的 `data/` 目录
- 工作区自动存浏览器 `localStorage`，关掉再开接着拖

打开就有一份示例程序：`struct Robot` + `impl Robot { fn move_by }` +
`fn simulate(days, start) -> f64` + `fn main()`，右侧实时显示生成的 Rust。

| 按钮 | 作用 |
|---|---|
| 载入示例 | 恢复内置示例 |
| 导入 / 导出工作区 | `.json` 存/取积木状态，可提交到仓库做版本管理 |
| 清空 | 清空工作区 |
| 复制 / 下载 .rs | 拿走生成的 Rust 源码 |

三个 tab：**Rust 源码** / **校验报告** / **使用说明**。

**编译生成的文件：**

```bash
rustc --edition 2021 generated.rs -o generated
./generated          # Windows: generated.exe
```

---

## 2. 与上一版的区别：改成「普通 Rust」

| 上一版（生成游戏框架片段） | 这一版（普通 Rust） |
|---|---|
| `use crate::engine::{World, Command};` | 无任何 `use`，只用标准库 |
| `w.get()` / `w.set_var()` / `w.execute(Command::...)` | `let` / `x += ...` / 普通函数调用 |
| `impl DaySystem` / `suite.add(...)` | `fn` / `struct` / `impl` / `fn main()` |
| `hash64(w.seed, w.day, id64(tag), seq)` | 无；需要随机就自己写 |
| 浮点 `==` 自动改 `(a-b).abs() < 1e-4` | 生成标准 `==` / `!=` |
| 除法自动加 `f32::EPSILON` | 生成标准 `/`（f64 除以 0 得 `inf`，不 panic） |
| `while` 自动插 `--budget`、`repeat` 截到 10000 | 普通 `while` / `for`，无预算注入 |
| 机器人动作生成 `TODO(P2 §16)` 占位 | 无占位，全部是真实 Rust |
| 字段出现 `rand()` 直接报错（§22.2 禁令） | 只提示「标准库没有 rand()，需要外部 crate」 |
| 产出必须粘进 `src/systems.rs` / `main.rs` | 产出独立文件，可编译、可运行、可贴进任何项目 |

**一句话**：难度与工程约束是游戏设计文档的事；这个编辑器只负责把积木翻译成
干净、普通、能编译的 Rust。要接回游戏，把生成代码放进模块，在 `DaySystem::tick` 里调用即可。

积木标签也换成 Rust 语法本身（`fn main() {` / `let x = ...;` / `if ... {` /
`for i in a..b` / `println!` / `vec!` / `format!`），所见即所得。

---

## 3. 积木清单（32 种）

| 分类 | 积木 → 生成的 Rust |
|---|---|
| **结构 · Rust item** | `fn main()`；`fn name(params) -> ret`；`struct Name { fields }`（自动 `#[derive(Debug, Clone)]`）；`impl Name { ... }` |
| **方法 · impl 内** | `fn method(&self / &mut self, ...) -> ret` |
| **语句 · 控制流** | `if / else`、`for i in a..b`（step>1 → `.step_by()`）、`for x in <可迭代值>`、`while`、`break`、`continue`、`return`、`// 注释` |
| **语句 · 变量与输出** | `let [mut] x[: type] = expr;`、`x = / += / -= / *= /= expr;`、`println!`、`assert!`、`fn(args);` |
| **值 · 字面量与复合值** | f64 / i32 / bool / `String::from("...")` / 变量、`vec![...]`（空则 `Vec::<T>::new()`）、结构体字面量、`format!`、`.len()`、函数调用表达式 |
| **值 · 运算** | `+ - * / %`、`== != < <= > >=`、`&& || !`、`as` 数值转换 |

---

## 4. 生成器帮你守住的编译护栏

目标不是「看着像 Rust」，而是 `rustc` 真能编译。生成器只做必要的事：

| 风险 | 生成器做的事 |
|---|---|
| `i32` 与 `f64` 混算 | 自动 `as f64`，避免类型不匹配 |
| 显式类型标注与值不符 | 报错；`let x: f64 = 3i32` 自动转 `(3i32) as f64` |
| 给未勾 `mut` 的变量赋值 | 报错（否则 Rust 编译失败） |
| `break` / `continue` 在循环外 | 报错（上一版只是提示） |
| `return` 与函数返回类型不符 | 报错；有返回值的函数自动补默认尾表达式 |
| 非法 Rust 标识符 / 重复定义 / 顶层游离积木 | 报错 |
| 没有 `fn main()` | 自动补一个空的，保证独立文件可直接编译 |
| `format!` 有 `{}` 但没参数 / `rand()` / 空输入 | 提示，不阻止 |

**刻意不做**的事：不加容差比较、不加除零保护、不加操作预算、不加 `TODO` 占位、
不引 `hash64`。这些都是游戏框架层的策略，不属于普通 Rust。

---

## 5. 校验报告

写进项目前的前置闸门：

- **错误**（阻止使用）：缺/多 `fn main()`、非法标识符、重复顶层名称、顶层游离积木、
  类型不匹配、非 `mut` 赋值、循环外 `break`/`continue`、`return` 与返回类型不符、
  `impl` 里放了非方法积木。
- **提示**（不阻止）：`rand()` 需要外部 crate、`format!` 参数为空、空表达式输入、
  `for` 区间为空、结构体 / impl 目标未在本工作区定义、字段格式可疑。

---

## 6. 三个扩展点，每个只改一处

| 想加什么 | 改哪里 |
|---|---|
| 一种积木 | `blocks.js` 的 `DEFS` + `index.html` 的 toolbox + `generators.js` 的 `val()` 或 `stmt()` |
| 一种 Rust 顶层结构 | `generators.js` 的 `itemOf()` 加一个 case |
| 一条校验规则 | `generators.js` 的 `validate()` 加几行 |

关键设计：**生成器只读 `Blockly.serialization.workspaces.save()` 的纯 JSON**，不碰 Blockly 对象。
所以能在 Node 里单测，也能把生成结果直接交给 `rustc` 编译验证，不受 Blockly 版本升级影响。
`app.js` 同样可被 Node `require`，单测用的就是页面里那份 `DEMO_STATE`。

---

## 7. 目录与验证

```
far-shore-logic-studio/
├── index.html          页面 + 工具箱（扩展点 1b）
├── style.css           §21.1 视觉（深灰 / 琥珀 / 薄荷 / 暗红）
├── blocks.js           32 种积木定义（扩展点 1a）
├── generators.js       纯 JSON -> 普通 Rust + 校验（扩展点 2 / 3）
├── app.js              装配 / 三个 tab / 复制下载 / 工作区导入导出 / DEMO_STATE
├── tests/run.js        node tests/run.js（20 项）
├── vendor/             Blockly 9.3.3 离线包（Apache-2.0，原样分发）
└── README.md
```

已实跑的验证：

```bash
node tests/run.js                    # 20/20 通过
rustc --edition 2021 demo.rs         # rc=0，零警告，运行输出 Robot moved / 达标 / 模拟结果 4.5
rustc --edition 2021 coverage.rs     # rc=0，零警告，覆盖几乎全部积木类型并运行成功
无头 Edge 打开 index.html            # 启动无 fatal，Blockly SVG 注入，六个工具箱分类齐全
```

生成文件里**不会**出现：`crate::`、`World`、`Command::`、`DaySystem`、`hash64`、
`id64`、`Suite`、`TODO(P2`、`f32::EPSILON`、`1e-4`、`__budget`、`__ops`

本地位置：`C:\Users\Administrator\Desktop\far-shore-logic-studio\`
仓库位置：`infinitecreater/far-shore` → 分支 `feature/game-logic-studio` → `tools/logic-studio/`

> 上一轮理解偏差做的「内容编辑器」分支 `feature/blockly-editor` 已删除；
> 本工具是独立项目，与它互不依赖。
