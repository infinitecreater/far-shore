# FarShore-tool

**一个独立的、离线的图形化 Rust 代码编辑器** —— 拖积木，实时生成**普通 Rust 源码**。

它不连游戏运行时、不读写 `data/`、不嵌进 `far-shore` 工程；生成的文件只用标准库，可以直接：

```bash
rustc --edition 2021 generated.rs -o generated
```

开发游戏时用它快速搭函数 / 结构体 / 循环 / 机器人行为逻辑，再把生成的代码放进模块、
在 `DaySystem::tick` 里调用即可。

> **它是什么 / 不是什么**
>
> - ✅ 是：帮开发者写「普通 Rust 代码」的可视化编程器（fn / struct / impl / 控制流 / 表达式）。
> - ✅ 产出：一份完整、独立、可编译的 `.rs` 文件。
> - ❌ 不是：游戏内容编辑器（不碰物品 / 配方 / 建筑 / 地图数据）。
> - ❌ 不是：游戏内脚本引擎或运行时；它跑在浏览器里，跟游戏进程完全分开。

---

## 1. 快速开始

**双击 `index.html`** 即可。纯静态、完全离线、零 npm、零构建、零服务：

- Blockly 9.3.3 已内置在 `vendor/`，图标 sprite 也在本地 `vendor/media/`（不联网）
- 不需要 `serve.py`，不读写游戏的 `data/` 目录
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

> 浏览器放大（125% / 150%）或窗口较窄时，页面自动切成上下布局，预览面板不会被挤出屏幕。

---

## 2. 本次修复的问题

| 现象 | 根因 | 修复 |
|---|---|---|
| 工具箱里只有一个分类看得见，其余分类文字淡到几乎看不见 | `.blocklyToolboxCategory` 默认背景透明、文字继承页面浅色 `#d8dee6`，画在 Blockly 自带浅灰 `#ddd` 工具箱上；只有选中项有行内底色 | `style.css` 显式覆盖：深底 + 亮字 + 每类一条彩色边条 + hover / selected 态 |
| 画布右下角出现几块浅绿半透明碎图 | Blockly 的缩放 / 垃圾桶图标默认引用外链 `https://blockly-demo.appspot.com/static/media/sprites.png`，离线加载失败变成破碎图占位 | 图标下载到 `vendor/media/`，`Blockly.inject` 指定 `media: 'vendor/media/'`，并给 dark 主题下的图标加反色 |
| 深色顶栏 + 白色点阵画布割裂，flyout 半透明叠在工具箱上像幽灵 | Blockly 自带亮色主题 | 统一覆盖 `.blocklySvg` / `.blocklyFlyout` / `.blocklyWorkspaceBackground` 为深灰，网格点改成可见的灰蓝 |
| 浏览器放大后右侧预览面板整个消失 | `.right` 固定 `min-width: 340px`，窄 CSS 视口下横向溢出 | `@media (max-width: 960px)` 改成上下布局 |
| 带返回值的函数末尾总多出 `0.0f64`，即使已经写了 `return total;` | `fnBody` 无条件追加默认尾表达式 | 仅当函数体末尾不是 `rs_return` 时才补兜底值（`return` 是 `!` 类型，rustc 能正确推断） |
| 把 `impl` 方法 / 顶层积木误拖进函数体时只给提示 | `stmt()` 的 default 分支一律 warning | 升级为**错误**，明确提示「请放到最外层，或放进 impl 的 DO 槽」 |

> 截图里积木上的「?」不是乱码：是下拉箭头 / 复选框在低分辨率截图里的压缩伪影，字段本身正常。

---

## 3. 与游戏框架版的区别：改成「普通 Rust」

| 游戏框架片段（旧） | 现在（普通 Rust） |
|---|---|
| `use crate::engine::{World, Command};` | 无任何 `use`，只用标准库 |
| `w.get()` / `w.set_var()` / `w.execute(Command::...)` | `let` / `x += ...` / 普通函数调用 |
| `impl DaySystem` / `suite.add(...)` | `fn` / `struct` / `impl` / `fn main()` |
| 浮点 `==` 自动改 `(a-b).abs() < 1e-4` | 生成标准 `==` / `!=` |
| 除法自动加 `f32::EPSILON` | 生成标准 `/` |
| `while` 自动插预算、`repeat` 截到 10000 | 普通 `while` / `for`，无预算注入 |
| 机器人动作生成 `TODO(P2 §16)` 占位 | 无占位，全部是真实 Rust |
| 产出必须粘进 `src/systems.rs` / `main.rs` | 产出独立文件，可编译、可运行、可贴进任何项目 |

**一句话**：难度与工程约束是游戏设计文档的事；这个编辑器只负责把积木翻译成
干净、普通、能编译的 Rust。

---

## 4. 积木清单（32 种）

| 分类 | 积木 → 生成的 Rust |
|---|---|
| **结构 · Rust item** | `fn main()`；`fn name(params) -> ret`；`struct Name { fields }`（自动 `#[derive(Debug, Clone)]`）；`impl Name { ... }` |
| **方法 · impl 内** | `fn method(&self / &mut self, ...) -> ret` |
| **语句 · 控制流** | `if / else`、`for i in a..b`（step>1 → `.step_by()`）、`for x in <可迭代值>`、`while`、`break`、`continue`、`return`、`// 注释` |
| **语句 · 变量与输出** | `let [mut] x[: type] = expr;`、`x = / += / -= / *= /= expr;`、`println!`、`assert!`、`fn(args);` |
| **值 · 字面量与复合值** | f64 / i32 / bool / `String::from("...")` / 变量、`vec![...]`（空则 `Vec::<T>::new()`）、结构体字面量、`format!`、`.len()`、函数调用表达式 |
| **值 · 运算** | `+ - * / %`、`== != < <= > >=`、`&& || !`、`as` 数值转换 |

积木标签直接用 Rust 语法本身，所见即所得。

---

## 5. 生成器帮你守住的编译护栏

| 风险 | 生成器做的事 |
|---|---|
| `i32` 与 `f64` 混算 | 自动 `as f64`，避免类型不匹配 |
| 显式类型标注与值不符 | 报错；`let x: f64 = 3i32` 自动转 `(3i32) as f64` |
| 给未勾 `mut` 的变量赋值 | 报错 |
| `break` / `continue` 在循环外 | 报错 |
| `return` 与函数返回类型不符 | 报错；有返回值的函数按需补默认尾表达式 |
| 顶层 / 方法积木放进函数体 | 报错 |
| 非法 Rust 标识符 / 重复定义 / 顶层游离积木 | 报错 |
| 没有 `fn main()` | 自动补一个空的，保证独立文件可直接编译 |
| `format!` 有 `{}` 但没参数 / `rand()` / 空输入 | 提示，不阻止 |

**刻意不做**：不加容差比较、不加除零保护、不加操作预算、不加 `TODO` 占位、不引 `hash64`。
这些都是游戏框架层的策略，不属于普通 Rust。

---

## 6. 三个扩展点，每个只改一处

| 想加什么 | 改哪里 |
|---|---|
| 一种积木 | `blocks.js` 的 `DEFS` + `index.html` 的 toolbox + `generators.js` 的 `val()` / `stmt()` |
| 一种 Rust 顶层结构 | `generators.js` 的 `itemOf()` 加一个 case |
| 一条校验规则 | `generators.js` 的 `validate()` 加几行 |

关键设计：**生成器只读 `Blockly.serialization.workspaces.save()` 的纯 JSON**，不碰 Blockly 对象。
所以能在 Node 里单测，也能把生成结果直接交给 `rustc` 编译验证，不受 Blockly 版本升级影响。

---

## 7. 目录与验证

```
FarShore-tool/
├── index.html          页面 + 工具箱（扩展点 1b）
├── style.css           深色主题 + Blockly 亮色兜底覆盖 + 窄屏上下布局
├── blocks.js           32 种积木定义（扩展点 1a）
├── generators.js       纯 JSON -> 普通 Rust + 校验（扩展点 2 / 3）
├── app.js              装配 / 三个 tab / 复制下载 / 工作区导入导出 / DEMO_STATE
├── tests/run.js        node tests/run.js（22 项）
├── vendor/             Blockly 9.3.3 离线包（Apache-2.0，原样分发）
│   └── media/          本地图标 sprite（sprites.png / sprites.svg）
└── README.md
```

已实跑的验证：

```bash
node tests/run.js                    # 22/22 通过
rustc --edition 2021 demo.rs         # rc=0，零警告，运行输出 Robot moved / 达标 / 模拟结果 4.5
rustc --edition 2021 coverage.rs     # rc=0，零警告，覆盖几乎全部积木类型并运行成功
无头 Edge 打开 index.html            # 启动无 fatal，六个工具箱分类可读，图标本地加载
```

生成文件里**不会**出现：`crate::`、`World`、`Command::`、`DaySystem`、`hash64`、
`id64`、`Suite`、`TODO(P2`、`f32::EPSILON`、`1e-4`、`__budget`、`__ops`

---

## 8. 位置

- 本地：`C:\Users\Administrator\Desktop\FarShore-tool\`
- 仓库：`infinitecreater/far-shore` → 分支 `feature/game-logic-studio` → `tools/FarShore-tool/`

> 分支名沿用创建时的 `feature/game-logic-studio`（Git 标识，非工具名）；
> 工具显示名、本地目录、仓库内路径均已改为 `FarShore-tool`。

`vendor/` 里是 Blockly 9.3.3 离线包，不要删。
