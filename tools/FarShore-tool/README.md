# FarShore-tool

**一个独立的、图形化的、中文积木 Rust 代码编辑器** —— 拖积木，实时生成**普通 Rust 源码**，
**生成的源码可以随意手改**（也能从零直接写 Rust），点一下「编译」就调用本机 `rustc` 编译并运行；
还能「打开 .rs / 打开项目 / 浏览文件夹」，再用「编译项目」把整个 Cargo 或多文件项目交给本机 `cargo` / `rustc`。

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
- 「编译项目」按钮可用：整个项目交给 `cargo build` 或 `rustc` 多文件编译
- 顶栏右侧会显示 `编译服务：已连接 · rustc 1.100.1`
- 快捷键 `Ctrl+Enter` = 编译积木生成的单文件

> 浏览器本身不能调用 `rustc`，所以编译按钮需要这个本机服务。
> 服务是 Python 标准库写的、零依赖、不联网、不对外暴露，按 `Ctrl+C` 停止。
>
> 重复双击 `start.bat` 不会报错：检测到 8787 已有服务在跑，会直接打开页面。
> 服务异常退出时窗口**不会闪退**，会显示退出码和报错内容并停住等你按键。
> 想换端口：`python serve.py 8888`，页面加 `?port=8888`。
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
| 打开 .rs | 多选 `.rs` / `Cargo.toml` / `Cargo.lock` 读进「项目文件」tab，并联动左侧积木 |
| 打开项目 | 填本机绝对路径，由编译服务读入真实 Rust 项目（记住最近项目），入口文件直接还原成左侧积木 |
| 浏览文件夹 | 浏览器选目录，读入全部 `.rs` / `Cargo.toml` / `.blockly.json`（会剥掉顶层文件夹名） |
| **编译项目** | 整个项目交给本机 `cargo`（有 Cargo.toml）或 `rustc` 多文件编译 |
| **编译** | 把「Rust 源码」tab 里**当前的源码**（含你的手改）发给本机服务调 `rustc`（`Ctrl+Enter`） |
| 同时运行 | 编译成功后运行程序，把 stdout / stderr 显示在「编译输出」 |
| 复制 / 下载 .rs | 拿走当前源码 |
| 从零写 | 清空源码成一个空 `main`，直接手写任意 Rust |
| 恢复生成 | 放弃手改，回到积木生成的代码 |

五个 tab：**Rust 源码** / **项目文件** / **编译输出** / **校验报告** / **使用说明**。

### 1.1 随意修改 Rust 源码

「Rust 源码」tab **不再是只读预览，而是可编辑的源码框**：

- 生成的代码可以直接改、删、重写，甚至点「**从零写**」清空后从零写任意 Rust；
- 「**编译**」「复制」「下载 .rs」「加入生成源码」用的都是**你改后的内容**；
- 副标题行有状态徽章：`由积木生成` / `已手动修改 · 编译用你的代码`；
- 手改源码存 `localStorage`（`far-shore-rust-source-v1`），刷新页面不丢；
- **手改期间动积木不会覆盖你写的代码**，要同步就点「恢复生成」；
- 换工作区（载入示例 / 导入工作区 / 清空）时会问一次「保留还是放弃手改源码」；
- 源码框里 `Tab` 插入 4 空格缩进，`Ctrl+Enter` 直接编译；
- 源码框本身与左侧积木工作区独立保存；**想让积木跟着文件走，去「项目文件」点开那个 `.rs`**。

工具自身的代码也是纯文本：`blocks.js` 加积木、`index.html` 加工具箱项、
`generators.js` 加生成分支，改完刷新页面即生效（见 §6 扩展点）。

> 浏览器放大（125% / 150%）或窗口较窄时，页面自动切成上下布局，预览面板不会被挤出屏幕。

---

## 2. 这一轮改了什么

### 2.1 加了一个「编译」按钮

| 新增文件 | 作用 |
|---|---|
| `serve.py` | 本机编译服务。`GET /api/health` 报 rustc / cargo 版本；`POST /api/compile` 收 `{code, run}`，在临时目录里跑 `rustc --edition 2021`，可选运行程序，回传 stdout / stderr / 退出码 / 耗时；顺带把静态页面也 serve 出来（后续新增的 `/api/compile-project` 见 §2.4） |
| `start.bat` | Windows 一键启动，自动开浏览器 |
| `index.html` | 顶栏「编译」按钮 + 「同时运行」勾选 + 编译服务状态徽章 + 第四个 tab「编译输出」 |
| `app.js` | 编译交互、结果格式化、Ctrl+Enter、服务健康检查 |

安全与边界：

- 只绑定 `127.0.0.1`；CORS 只放行本机来源与 `file://`（`null`），读盘接口还会主动拒绝跨站请求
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
`rs_join` / `rs_join_text` / `rs_join_value` / `rs_field_get` / `rs_code_value`。
它们各有独立的连接类型，放错槽会在校验报告里明确报错。

复杂语法（位运算、方法链、宏、match、闭包等）统一用 `rs_code_value` /
`rs_code_stmt` / `rs_code_item` 三种**带中文语义标签的代码积木**承载，
放在工具箱「代码（复杂语法）」分类里；标签可改、代码可直接编辑，生成时原样写回。
旧版 `rs_raw` / `rs_stmt_raw` / `rs_item_raw` 已彻底删除；载入旧工作区时会自动升级成代码积木。

### 2.3 旧工作区自动迁移

`app.js` 的 `migrateState()` 会把旧版文本框自动升级成新子积木：
`PARAMS` / `EXTRA` / `FIELDS` / `ITEMS` → `rs_param` / `rs_field_def` / `rs_field_set` / `rs_item`，
旧 `return` 补上 `MODE`。生成器本身也同时兼容两代形状（旧 JSON 不迁移也能生成）。
另外，若检测到所有顶层积木都挤在 (0,0)，会自动调 `workspace.cleanUp()` 整理布局。

### 2.4 打开 rust 文件 / 编译整个项目

顶栏新增三个按钮，右侧新增第 5 个 tab「项目文件」：

| 按钮 | 作用 |
|---|---|
| 打开 .rs | 多选源码文件，读进项目文件列表 |
| 打开项目文件夹 | 选一个目录，把里面所有 `.rs` / `Cargo.toml` / `Cargo.lock` 一次读入，保留 `src/main.rs` 这样的相对路径 |
| 编译项目 | 把整个项目 POST 给本机服务：有 `Cargo.toml` 走 `cargo build` + `cargo run`，否则 `rustc --edition 2021 <入口> -o project.exe` |

「项目文件」tab 里可以逐个查看、直接改内容，还能新建 / 删除 / 保存当前文件 / 导入导出项目 `.json`。
底部「入口」下拉选 rustc 模式的入口文件（Cargo 模式自动禁用）。项目列表也存浏览器本地缓存，刷新不丢。

**服务端 `POST /api/compile-project`**：

- 请求 `{ files:[{path,content}], entry, run }`，全部写进临时目录，用完即删
- 路径严格校验：拒绝绝对路径、盘符、`..`、空段；最多 60 个文件 / 单文件 200 KB / 总计 1.5 MB
- cargo 与项目 rustc 120s、运行 6s 硬超时；失败时回传原始 rustc / cargo stderr
- 入口自动挑：优先最浅的 `main.rs` / `generated.rs`，否则最浅的 `.rs`
- 同目录其它 `.rs` 由 `mod` 声明自动带上，不需要逐个列进命令

**「编译」与「编译项目」的区别**：

- 「编译」= 只编积木生成的单文件 `generated.rs`（`Ctrl+Enter`）
- 「编译项目」= 编「项目文件」tab 里的整个项目
- 「加入生成源码」把积木产物作为 `generated.rs` 放进项目，两者就能合流

### 2.5 点开项目文件 → 左侧工作区直接显示积木

这是「打开项目」最常用的一条路径，由 `importer.js` 完成 Rust → Blockly 的反向还原：

- 在「项目文件」列表里点开任意 `.rs`，**左侧积木工作区立即换成这个文件对应的积木**；
- 顶部「打开项目」/「浏览文件夹」/「打开 .rs」/「导入项目」完成后，会**自动把入口文件**送进左侧；
- 项目里若有 `.blockly.json` / `rust-blocks-workspace.json`（导出过的工作区），优先用它还原，因为它最完整；
- 函数、结构体、`impl`、语句尽量拆成**真正的中文积木**：`pub` 是「公开」勾选项，`///` 文档注释进「注释」框，
  关联函数（没有 `self`）选「无自身（关联函数）」，参数不会被凭空加 `&self` 或丢掉；
- 文件头的 `//!` 说明、`use` 引入、`mod` 模块、`const` 常量也都有专门积木，不再堆成一坨「原样顶层 Rust 代码」；
  `trait`、`enum`、`impl Trait for X`、单元结构体同样有专门积木；实测 `main.rs` 与 `systems.rs` **零个原样顶层块**；
- 源码里出现、但下拉没预置的类型（如 `PathBuf`、`&Path`、`Result<(), String>`）会**自动补进类型下拉**，
  派生属性同理，不用手写英文；
- 工作区里**不会出现任何「原样 Rust」积木**：暂时没有专属积木的复杂语法，一律用带中文语义标签的
  「表达式 · 位运算」「语句 · 分支匹配」「顶层代码 · 结构体字面量」等代码积木承载，代码可直接编辑；
- 列表里当前联动的文件带 `●` 和一个绿色边条，底部状态也会显示 `左侧积木 ← xxx.rs`。

### 2.6 快速 Git 推送

顶栏「Git 推送」把当前「项目文件」里的源码一键提交到 GitHub 分支：

- 填一次「所有者 / 仓库 / 分支 / 仓库内目录」就会记住，下次只需填提交说明；
- 只推 `.rs` / `Cargo.toml` / `Cargo.lock`，可勾选连 `.blockly.json` 工作区一起推；
- 用本机 `git` 已保存的凭据（先在本机成功 `git push` 一次让 git 记住），token 只在本机服务里用，不回传浏览器；
- 需要 `start.bat` 起的服务；推送成功后给出提交链接。

项目面板里还有两个配合按钮：

| 按钮 | 作用 |
|---|---|
| 生成积木 | 手动把当前重新还原一次（编辑完文件内容后想刷新左侧时用） |
| 写回文件 | 把「Rust 源码」tab 的当前内容写回选中的 `.rs`（只改浏览器里的项目副本，不动磁盘） |

> **保真优先**：导入器内置「往返闸门」——任何积木若生成回去和原句不完全一致，
> 就改用带中文标签的代码积木承载。已实测把 v5.7 demo 全部 6 个 `.rs` 还原成积木再生成，
> `cargo build` 零错误零警告，`main.rs` 与 `systems.rs` 从文件头到函数全部是可编辑的中文积木。
> 自动打开项目时一定重新解析 `.rs`：项目里即使有以前导出的旧工作区 JSON，也不会再盖掉新的积木结果。
> 全项目零个「原样 Rust」积木；极少数复杂语法以带中文语义标签的代码积木承载，代码可直接编辑。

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
├── index.html          页面 + 工具箱 + 编译/项目按钮 + 五个 tab + 可编辑源码框 + 项目面板（扩展点 1b）
├── style.css           深色主题 + Blockly 亮色兜底覆盖 + 窄屏上下布局 + 源码框 / 项目面板
├── blocks.js           44 种中文积木定义 + 名称自动补全字段（扩展点 1a）
├── generators.js       纯 JSON -> 普通 Rust + 校验（扩展点 2 / 3）
├── importer.js         普通 Rust -> Blockly 工作区 JSON（含往返保真闸门，扩展点 4）
├── app.js              装配 / 手改源码状态机 / 编译交互 / 项目文件区与积木联动 / DEMO_STATE
├── serve.py            本机编译服务（/api/compile 单文件 + /api/compile-project + /api/open-project）
├── start.bat           Windows 一键启动（CRLF，端口占用 / 异常退出都有友好提示）
├── tests/
│   ├── run.js               node tests/run.js（38 项，生成器）
│   ├── test_compile.js      node tests/test_compile.js（8 项，单文件编译）
│   ├── test_project.js      node tests/test_project.js（16 项，多文件 / Cargo 项目）
│   ├── test_open_project.js node tests/test_open_project.js（16 项，按路径打开真实项目 / 工作区 JSON）
│   ├── test_rust_source.js  node tests/test_rust_source.js（11 项，手改源码状态机）
│   └── test_import.js       node tests/test_import.js（16 项，零原样积木 / 中文积木化 / trait、impl、文件头 / 旧工作区优先级 / cargo build）
├── vendor/             Blockly 9.3.3 离线包（Apache-2.0，原样分发）
│   └── media/          本地图标 sprite（sprites.png / sprites.svg）
└── README.md
```

已实跑的验证：

```bash
node tests/run.js              # 38/38 通过
node tests/test_compile.js     # 8/8 通过（单文件：健康检查 / 静态页 / 编译运行 / 编译失败 / CORS）
node tests/test_project.js     # 16/16 通过（rustc 多文件 / Cargo 项目 / 入口 / 错误 / 路径穿越 / 上限）
node tests/test_open_project.js# 16/16 通过（真实项目读取 / 工作区 JSON / 忽略 target / 入口推荐 / 拒绝跨站）
node tests/test_rust_source.js # 11/11 通过（手改源码状态机 / 代码积木迁移 / 恢复）
node tests/test_import.js      # 16/16 通过（零原样积木 / 中文积木化 / trait、impl、旧工作区优先级 / cargo build）
rustc --edition 2021 demo.rs   # rc=0，零警告，运行输出：机器人已移动 / 达标 / 模拟结果=4.5，列表长度=3
无头 Edge 打开 index.html      # 启动无 fatal，六个中文分类可读，五个 tab，状态徽章「已连接」
无头 Edge 自动点「编译」        # 单文件编译成功 + 运行成功，输出完整显示在「编译输出」tab
无头 Edge 自动点「编译项目」    # 多文件项目编译成功 + 运行输出「浏览器项目=42」
无头 Edge 手改源码再编译        # 编的是手改内容，运行输出「手写代码生效=42」；切 tab / 刷新不丢
无头 Edge 改积木后查手改源码    # 未被覆盖；「恢复生成」回到 1246 字节积木源码；「从零写」生效
宽屏 1440px / 窄屏 760px       # 窄屏自动上下布局，项目面板工具条不换行、文件列表与编辑器均可见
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
