# FarShore-tool

**一个独立的、图形化的、中文积木 Rust 代码编辑器** —— 拖积木，实时生成**普通 Rust 源码**，
点一下「编译」就能调用本机 `rustc` 编译并运行。

它不连游戏运行时、不读写 `data/`、不嵌进 `far-shore` 工程；生成的文件只用标准库，可以直接：

```bash
rustc --edition 2021 generated.rs -o generated
```

开发游戏时用它快速搭函数 / 结构体 / 循环 / 机器人行为逻辑，再把生成的代码放进模块、
在 `DaySystem::tick` 里调用即可。

> **它是什么 / 不是什么**
>
> - ✅ 是：帮开发者写「普通 Rust 代码」的可视化编程器（fn / struct / impl / 控制流 / 表达式）。
> - ✅ 产出：一份完整、独立、可编译、可运行的 `.rs` 文件。
> - ❌ 不是：游戏内容编辑器（不碰物品 / 配方 / 建筑 / 地图数据）。
> - ❌ 不是：游戏内脚本引擎或运行时；它跑在浏览器里，跟游戏进程完全分开。

---

## 1. 快速开始

### 推荐：双击 `start.bat`

它会启动一个**只监听 127.0.0.1** 的本机小服务（`python serve.py`），并自动打开
`http://127.0.0.1:8787/`。这时：

- 「编译」按钮可用：调本机 `rustc`，可勾选「同时运行」，结果在「编译输出」tab
- 顶栏右侧会显示 `编译服务：已连接 · rustc 1.100.1`
- 快捷键 `Ctrl+Enter` = 编译

> 浏览器本身不能调用 `rustc`，所以编译按钮需要这个本机服务。
> 服务是 Python 标准库写的、零依赖、不联网、不对外暴露，按 `Ctrl+C` 停止。
>
> ⚠️ **localStorage 按来源隔离**：如果之前一直双击 `index.html`（`file://`）在用，
> 换到 `start.bat`（`http://127.0.0.1:8787/`）后旧工作区不会自动出现。
> 先在旧方式里点「导出工作区」存成 `.json`，再在新页面「导入工作区」
> （导入时会自动把旧积木迁移成中文子积木）。

### 也可以：双击 `index.html`

纯静态离线，积木 / 预览 / 复制 / 下载 / 导入导出全部可用。
只有「编译」会提示「双击 start.bat 启动服务」——这是浏览器沙箱的限制，不是工具坏了。

| 按钮 | 作用 |
|---|---|
| 载入示例 | 恢复内置的中文积木示例，并自动整理布局 |
| 导入 / 导出工作区 | `.json` 存/取积木状态，可提交到仓库做版本管理 |
| 清空 | 清空工作区 |
| **编译** | 把生成的 Rust 发给本机服务，调 `rustc`（`Ctrl+Enter`） |
| 同时运行 | 编译成功后运行程序，把 stdout / stderr 显示在「编译输出」 |
| 复制 / 下载 .rs | 拿走生成的 Rust 源码 |

四个 tab：**Rust 源码** / **编译输出** / **校验报告** / **使用说明**。

> 浏览器放大（125% / 150%）或窗口较窄时，页面自动切成上下布局，预览面板不会被挤出屏幕。

---

## 2. 这一轮改了什么

### 2.1 加了一个「编译」按钮

| 新增文件 | 作用 |
|---|---|
| `serve.py` | 本机编译服务。`GET /api/health` 报 rustc 版本；`POST /api/compile` 收 `{code, run}`，在临时目录里跑 `rustc --edition 2021`，可选运行程序，回传 stdout / stderr / 退出码 / 耗时；顺带把静态页面也 serve 出来 |
| `start.bat` | Windows 一键启动，自动开浏览器 |
| `index.html` | 顶栏「编译」按钮 + 「同时运行」勾选 + 编译服务状态徽章 + 第四个 tab「编译输出」 |
| `app.js` | 编译交互、结果格式化、Ctrl+Enter、服务健康检查 |

安全与边界：

- 只绑定 `127.0.0.1`，`Access-Control-Allow-Origin: *` 只为让 `file://` 页面也能调用
- 不用 shell，`subprocess` 传参数列表；临时目录用完即删
- 编译 40s / 运行 6s 硬超时；源码长度上限 200 KB；静态目录禁止 `..` 穿越
- 编译失败时把**rustc 原始报错**完整显示（含 `generated.rs:行号`），不吞信息

### 2.2 积木中文化：只填名字，其它全选

用户反馈「不想写太多英文，顶多就是命名」。所以这轮把**所有需要手敲 Rust 语法的文本框**换成了
中文标签 + 下拉 + 子积木：

| 以前要手敲 | 现在 |
|---|---|
| `fn simulate(days: i32, start: f64) -> f64` 里的 `days: i32, start: f64` | 「定义函数」里加两条「**参数 名字 类型**」积木，类型下拉选 |
| `struct Robot { x: f64, y: f64 }` 里的 `x: f64, y: f64` | 「定义结构体」里加两条「**字段 名字 类型**」积木 |
| `Robot { x: 0.0, y: 0.0 }` | 「造一个 Robot」里加两条「**字段 x = 值**」积木 |
| `vec![1.0, 2.0]` | 「列表」里加两条「**一项 值**」积木 |
| `format!("结果={}", total)` 里的 `{}` 模板 | 「**拼接文本**」里加「固定文字」+「插入值」片段 |
| `fn / let / if / while / println! / assert! / vec!` 等英文标签 | 主程序 / 定义函数 / 新建变量 / 如果 / 当…时重复 / 打印 / 断言 / 列表 |
| `+ - * / == != &&` 等符号下拉 | 加 / 减 / 乘 / 除 / 等于 / 不等于 / 并且 / 或者 |
| `f64 / i32 / bool / String` 类型下拉 | 小数 f64 / 整数 i32 / 真假 bool / 文本 String（值仍是标准 Rust 类型） |

**唯一还要敲键盘的地方就是「命名」**（变量名 / 函数名 / 结构体名 / 字段名），
而且名称输入框挂了 `datalist` 自动补全：敲一两个字母就能选工作区里已声明的名字
（顶栏下方也会列出「已声明：…」）。

新增辅助积木：`rs_param` / `rs_field_def` / `rs_field_set` / `rs_item` /
`rs_join` / `rs_join_text` / `rs_join_value` / `rs_field_get` / `rs_raw`。
它们各有独立的连接类型，放错槽会在校验报告里明确报错。

`rs_raw`（原样 Rust 表达式）是高级逃生口，工具箱里不露出；旧工作区迁移时会用到。

### 2.3 旧工作区自动迁移

`app.js` 的 `migrateState()` 会把旧版文本框自动升级成新子积木：
`PARAMS` / `EXTRA` / `FIELDS` / `ITEMS` → `rs_param` / `rs_field_def` / `rs_field_set` / `rs_item`，
旧 `return` 补上 `MODE`。生成器本身也同时兼容两代形状（旧 JSON 不迁移也能生成）。
另外，若检测到所有顶层积木都挤在 (0,0)，会自动调 `workspace.cleanUp()` 整理布局。

---

## 3. 与游戏框架版的区别：仍然是「普通 Rust」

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

## 4. 积木清单（6 大类 / 42 种）

| 分类 | 积木 → 生成的 Rust |
|---|---|
| **① 程序结构** | 主程序 `fn main()`；定义函数 `fn name(..) -> ret`；参数；定义结构体（自动 `#[derive(Debug, Clone)]`）；字段；为 X 添加方法 `impl` |
| **② 方法** | 方法 `fn m(&self / &mut self, ..)`；额外参数 |
| **③ 流程控制** | 如果 / 否则、循环 i 从 a 到 b（step>1 → `.step_by()`）、遍历列表、当…时重复、`break`、`continue`、`return`、`// 备注` |
| **④ 变量与输出** | 新建变量 `let [mut] x[: type] = ..;`、`把 x 设为/加上/减去/乘上/除以 ..`、`println!`、`assert!`、调用 |
| **⑤ 数据** | 小数 f64 / 整数 i32 / 真假 bool / 文本 String / 变量 / 取字段、列表 + 一项、造结构体 + 字段值、拼接文本 + 固定文字/插入值、长度、调用并取结果 |
| **⑥ 运算** | 加减乘除取余、小于/小于等于/大于/大于等于/等于/不等于、并且/或者、不是、转成（数值类型） |

工具箱里全是中文；生成的仍是普通 Rust 语法。

---

## 5. 生成器帮你守住的编译护栏

| 风险 | 生成器做的事 |
|---|---|
| `i32` 与 `f64` 混算 | 自动 `as f64`；列表元素也会按元素类型自动转换 |
| 显式类型标注与值不符 | 报错；`let x: f64 = 3i32` 自动转 `(3i32) as f64` |
| 没勾「可修改」就赋值 | 报错 |
| 「跳出循环」在循环外 | 报错 |
| `return` 与函数返回类型不符 | 报错；有返回值的函数按需补默认尾表达式（`Vec` → `Vec::new()`） |
| 顶层 / 方法 / 辅助子积木放错槽 | 报错，并指明应该放哪个槽 |
| 非法 Rust 标识符 / 重复定义 / 顶层游离积木 | 报错 |
| 没有主程序 | 自动补一个空的，保证独立文件可直接编译 |
| `format!` 模板 / `rand()` / 空输入 | 提示，不阻止 |
| 拼接文本里的 `{` `}` | 自动转义成 `{{` `}}`，不会破坏 `format!` |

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
名称自动补全用自定义 `field_fsname` 字段（`Blockly.fieldRegistry` 注册），注册失败会自动退化成
普通输入框，不影响功能。

---

## 7. 目录与验证

```
FarShore-tool/
├── index.html          页面 + 工具箱 + 编译按钮 + 四个 tab（扩展点 1b）
├── style.css           深色主题 + Blockly 亮色兜底覆盖 + 窄屏上下布局
├── blocks.js           42 种中文积木定义 + 名称自动补全字段（扩展点 1a）
├── generators.js       纯 JSON -> 普通 Rust + 校验（扩展点 2 / 3）
├── app.js              装配 / 编译交互 / 工作区迁移与导入导出 / DEMO_STATE
├── serve.py            本机编译服务（Python 标准库，零依赖）
├── start.bat           Windows 一键启动
├── tests/
│   ├── run.js          node tests/run.js（38 项）
│   └── test_compile.js node tests/test_compile.js（8 项，起真服务调真 rustc）
├── vendor/             Blockly 9.3.3 离线包（Apache-2.0，原样分发）
│   └── media/          本地图标 sprite（sprites.png / sprites.svg）
└── README.md
```

已实跑的验证：

```bash
node tests/run.js            # 38/38 通过
node tests/test_compile.js   # 8/8 通过（健康检查 / 静态页 / 编译并运行 / 编译失败 / CORS）
rustc --edition 2021 demo.rs # rc=0，零警告，运行输出：机器人已移动 / 达标 / 模拟结果=4.5，列表长度=3
无头 Edge 打开 index.html    # 启动无 fatal，六个中文分类可读，四个 tab，状态徽章「已连接」
无头 Edge 自动点「编译」     # 编译成功 + 运行成功，输出完整显示在「编译输出」tab
宽屏 1440px / 窄屏 760px    # 窄屏自动上下布局，积木自动整理不重叠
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
