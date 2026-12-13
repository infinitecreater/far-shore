/*!
 * app.js — 装配层：积木 -> 可随意手改的普通 Rust 源码 -> 复制 / 下载 / 一键编译 / 工作区存取。
 *          另有「项目文件」区：打开项目 / 浏览文件夹 / 打开 .rs -> 编辑 -> 编译整个项目。
 *          Rust 源码手改层：rustOverride 不为 null 时，编译/复制/下载/加入项目都用手改内容，
 *          积木变化不覆盖它；「恢复生成」清除覆盖，「从零写」直接给空 main。
 *
 * 两种打开方式：
 *   1) 双击 start.bat（推荐）：本机小服务 + http://127.0.0.1:8787/ ，「编译」按钮可用
 *   2) 双击 index.html：纯静态离线，积木 / 预览 / 导入导出全部可用，
 *      「编译」会提示去启动 start.bat（浏览器本身不能调用 rustc）
 *
 * 生成的是【普通 Rust】：只用标准库，可直接 rustc 编译，不依赖游戏引擎。
 */
(function () {
  'use strict';

  var uid = 0;
  function b(type, fields, inputs) {
    var o = { type: type, id: 'demo_' + (++uid) };
    if (fields) o.fields = fields;
    if (inputs) o.inputs = inputs;
    return o;
  }
  function V(node) { return { block: node }; }
  function chain(nodes) {
    for (var i = 0; i < nodes.length - 1; i++) nodes[i].next = { block: nodes[i + 1] };
    return nodes[0];
  }

  /* ── 内置示例：全中文积木搭出来的、能直接编译运行的小程序 ──────────
     struct Robot + impl(移动) + fn simulate(..) -> f64 + fn main()
     覆盖：参数积木 / 字段积木 / 列表项 / 字段赋值 / 文本拼接 / 取字段 / 控制流
  */
  var DEMO_STATE = {
    blocks: {
      languageVersion: 0,
      blocks: [
        b('rs_struct', { NAME: 'Robot' }, {
          FIELDS: V(chain([
            b('rs_field_def', { NAME: 'x', TYPE: 'f64' }),
            b('rs_field_def', { NAME: 'y', TYPE: 'f64' }),
            b('rs_field_def', { NAME: 'battery', TYPE: 'f64' })
          ]))
        }),

        b('rs_impl', { NAME: 'Robot' }, {
          DO: V(b('rs_method',
            { NAME: 'move_by', RECEIVER: 'mutref', RET: 'none' },
            {
              EXTRA: V(chain([
                b('rs_param', { NAME: 'dx', TYPE: 'f64' }),
                b('rs_param', { NAME: 'dy', TYPE: 'f64' })
              ])),
              DO: V(chain([
                b('rs_assign', { NAME: 'self.x', OP: 'add' }, { VALUE: V(b('rs_var', { NAME: 'dx' })) }),
                b('rs_assign', { NAME: 'self.y', OP: 'add' }, { VALUE: V(b('rs_var', { NAME: 'dy' })) }),
                b('rs_print', { LABEL: '机器人已移动，x=' }, {
                  VALUE: V(b('rs_field_get', { NAME: 'x' }, { VALUE: V(b('rs_var', { NAME: 'self' })) }))
                })
              ]))
            }))
        }),

        b('rs_fn', { NAME: 'simulate', RET: 'f64' }, {
          PARAMS: V(chain([
            b('rs_param', { NAME: 'days', TYPE: 'i32' }),
            b('rs_param', { NAME: 'start', TYPE: 'f64' })
          ])),
          DO: V(chain([
            b('rs_let', { MUT: 'TRUE', NAME: 'total', TYPE: 'f64' },
              { VALUE: V(b('rs_var', { NAME: 'start' })) }),
            b('rs_for', { VAR: 'day', START: 0, END: 5, STEP: 1 }, {
              DO: V(chain([
                b('rs_let', { MUT: 'FALSE', NAME: 'gain', TYPE: 'auto' }, {
                  VALUE: V(b('rs_arith', { OP: 'MUL' }, {
                    A: V(b('rs_number', { NUM: 0.35 })),
                    B: V(b('rs_var', { NAME: 'day' }))
                  }))
                }),
                b('rs_assign', { NAME: 'total', OP: 'add' },
                  { VALUE: V(b('rs_var', { NAME: 'gain' })) }),
                b('rs_if', {}, {
                  COND: V(b('rs_compare', { OP: 'GT' }, {
                    A: V(b('rs_var', { NAME: 'total' })),
                    B: V(b('rs_number', { NUM: 3.0 }))
                  })),
                  DO: V(b('rs_print', { LABEL: '达标' },
                    { VALUE: V(b('rs_var', { NAME: 'total' })) }))
                })
              ]))
            }),
            b('rs_return', { MODE: 'val' }, { VALUE: V(b('rs_var', { NAME: 'total' })) })
          ]))
        }),

        b('rs_main', {}, {
          DO: V(chain([
            b('rs_let', { MUT: 'TRUE', NAME: 'r', TYPE: 'auto' }, {
              VALUE: V(b('rs_struct_lit', { NAME: 'Robot' }, {
                FIELDS: V(chain([
                  b('rs_field_set', { NAME: 'x' }, { VALUE: V(b('rs_number', { NUM: 0 })) }),
                  b('rs_field_set', { NAME: 'y' }, { VALUE: V(b('rs_number', { NUM: 0 })) }),
                  b('rs_field_set', { NAME: 'battery' }, { VALUE: V(b('rs_number', { NUM: 1 })) })
                ]))
              }))
            }),
            b('rs_call', { NAME: 'r.move_by', ARGS: '1.5, 2.5' }),
            b('rs_let', { MUT: 'FALSE', NAME: 'result', TYPE: 'auto' }, {
              VALUE: V(b('rs_call_expr', { NAME: 'simulate', ARGS: '5, 1.0' }))
            }),
            b('rs_let', { MUT: 'FALSE', NAME: 'xs', TYPE: 'auto' }, {
              VALUE: V(b('rs_vec', { TYPE: 'f64' }, {
                ITEMS: V(chain([
                  b('rs_item', {}, { VALUE: V(b('rs_number', { NUM: 1 })) }),
                  b('rs_item', {}, { VALUE: V(b('rs_number', { NUM: 2 })) }),
                  b('rs_item', {}, { VALUE: V(b('rs_number', { NUM: 3 })) })
                ]))
              }))
            }),
            b('rs_print', { LABEL: '' }, {
              VALUE: V(b('rs_join', {}, {
                PARTS: V(chain([
                  b('rs_join_text', { TEXT: '模拟结果=' }),
                  b('rs_join_value', {}, { VALUE: V(b('rs_var', { NAME: 'result' })) }),
                  b('rs_join_text', { TEXT: '，列表长度=' }),
                  b('rs_join_value', {}, {
                    VALUE: V(b('rs_len', {}, { VALUE: V(b('rs_var', { NAME: 'xs' })) }))
                  })
                ]))
              }))
            }),
            b('rs_assert', {}, {
              COND: V(b('rs_compare', { OP: 'GT' }, {
                A: V(b('rs_var', { NAME: 'result' })),
                B: V(b('rs_number', { NUM: 0.0 }))
              }))
            })
          ]))
        })
      ]
    },
    variables: []
  };

  var HELP = [
    'FarShore-tool — 中文积木 Rust 编程器',
    '',
    '【核心原则】只填名字，其它全靠下拉和子积木。',
    '  需要敲键盘的地方只有「命名」：变量名 / 函数名 / 结构体名 / 字段名。',
    '  名称输入框带自动补全，敲一两个字母就能选已声明的名字。',
    '  类型、运算符、真假、接收者……全部下拉选，不用写 Rust 关键字。',
    '',
    '【自由改代码】想直接写 Rust 也完全可以',
    '  · 「Rust 源码」tab 是可编辑的源码框，生成的代码随便改、随便删、从零重写。',
    '  · 改完后「编译」「复制」「下载 .rs」「加入生成源码」用的都是你改后的内容。',
    '  · 「从零写」清空成一个空 main；「恢复生成」放弃手改、回到积木生成结果。',
    '  · 手改源码会存 localStorage，刷新不丢；期间改积木不会覆盖你写的代码。',
    '  · 想让左侧积木跟着文件走：去「项目文件」点开那个 .rs，左侧会还原成积木。',
    '  · Tab 键在源码框里插入缩进，Ctrl+Enter 直接编译当前代码。',
    '',
    '【一键编译】',
    '  · 双击 start.bat 启动本机小服务（只监听 127.0.0.1，不联网），',
    '    浏览器会自动打开 http://127.0.0.1:8787/ 。',
    '  · 点「编译」或按 Ctrl+Enter，页面把生成的 Rust 发给服务，',
    '    服务调 rustc 编译；勾「同时运行」还会跑一遍并把输出显示出来。',
    '  · 结果在「编译输出」tab：编译阶段 / 运行阶段 / 程序输出 / rustc 报错。',
    '  · 直接双击 index.html 也能用，但浏览器不能调 rustc，编译按钮会提示启动 start.bat。',
    '  · 注意：localStorage 按来源隔离。若之前是双击 index.html（file://）用的，',
    '    换到 start.bat（http://127.0.0.1:8787/）后旧工作区不会自动出现；',
    '    请先在旧方式里「导出工作区」，再在新页面「导入工作区」（会自动迁移旧积木）。',
    '',
    '【打开项目 / 编译整个项目】',
    '  · 「打开项目」填本机项目文件夹的绝对路径（例如桌面上的 far-shore-v57-demo），',
    '    服务会读入全部 .rs / Cargo.toml / Cargo.lock / .blockly.json，自动跳过 target/、.git/ 等产物，',
    '    并记住最近打开的项目，下次点一下就能再打开。需要 start.bat 起的服务。',
    '  · 「浏览文件夹」是浏览器选目录的方式（不依赖服务），会自动剥掉顶层文件夹名，',
    '    保证 Cargo.toml 落在项目根、能直接 cargo build。',
    '  · 「打开 .rs」可多选源码文件；三种方式都会进「项目文件」tab。',
    '  · 「项目文件」tab 能逐个查看、直接改内容，还能新建 / 删除 / 保存 / 导入导出。',
    '  · 点开列表里的 .rs（或 .blockly.json 工作区文件），左侧工作区立即显示对应积木；',
    '    认不出的 Rust 语法用带中文标签的代码积木保留，一字不改地写回。',
    '  · 「生成积木」手动刷新左侧；「写回文件」把当前 Rust 源码写回当前项目文件（只改浏览器副本）。',
    '  · 「编译项目」把整个项目交给本机服务：有 Cargo.toml 就 cargo build，',
    '    没有就按「入口」用 rustc 编译（同目录其它 .rs 通过 mod 自动带上）。',
    '  · 「加入生成源码」把积木生成的 Rust 作为 generated.rs 放进项目再编。',
    '  · 项目里的 .rs 可以还原成积木，但复杂语法会保留为带中文标签的代码积木，不会丢代码。',
    '  · 顶栏「编译」只编积木生成的单文件；「编译项目」才编整个项目。',
    '  · 「Git 推送」把当前项目文件快速提交到 GitHub 分支：填提交说明即可，',
    '    仓库 / 分支 / 目录会记住；用的是本机 git 已保存的凭据，只在本机服务里使用。',
    '    项目文件也有本地缓存，刷新页面不会丢；清浏览器缓存前记得导出项目 .json。',
    '',
    '── ① 程序结构 ──',
    '  主程序            程序入口 fn main()，全文件有且只有一个（没放会自动补空的）',
    '  定义函数          名字 + 返回类型下拉 + 「参数」子积木 + 执行体',
    '  参数              名字 + 类型下拉，一条一个，不写冒号',
    '  定义结构体        名字 + 「字段」子积木',
    '  字段              名字 + 类型下拉',
    '  为 X 添加方法     impl 块，里面放「方法」积木',
    '  方法              名字 + 只读/可改自身 + 返回类型 + 额外参数 + 执行体',
    '',
    '── ③ 流程控制 ──',
    '  如果 / 否则、循环 i 从 a 到 b（不含终点）、遍历列表、当…时重复',
    '  跳出循环、进入下一轮、返回、备注（可以写中文）',
    '',
    '── ④ 变量与输出 ──',
    '  新建变量（可修改 / 类型下拉 / 初始值）、把 x 设为/加上/减去…',
    '  打印、断言、调用（参数填数字或变量名，逗号分隔）',
    '',
    '── ⑤ 数据 ──',
    '  小数 / 整数 / 真假 / 文本 / 变量 / 取字段',
    '  列表（一条「一项」积木一个元素）、造一个结构体（「字段 = 值」逐条填）',
    '  拼接文本（「固定文字」+「插入值」片段，不用写 {} 模板）、长度、调用并取结果',
    '',
    '── ⑥ 运算 ──',
    '  加减乘除取余、大于/小于/等于…、并且/或者、不是、转成（数值类型）',
    '',
    '── 生成器帮你守住的编译护栏 ──',
    '  · 整数与小数混算自动 as f64，避免类型不匹配',
    '  · 显式类型标注会校验值类型；没勾「可修改」就赋值会报错',
    '  · 「跳出循环」放在循环外、返回值与函数类型不符会报错',
    '  · 非法 Rust 标识符、重复定义、游离的顶层积木会报错',
    '  · 没有主程序会自动补一个空的，保证独立文件可直接编译',
    '',
    '注意：这是「普通 Rust」模式 —— 没有容差比较、没有除零保护、',
    '没有 tick 预算、没有 TODO 占位。难度与工程约束是游戏设计文档的事。',
    '',
    '── 保存工作 ──',
    '  工作区自动存浏览器 localStorage；「导出工作区」存成 .json 可版本化。',
    '  旧版本工作区会自动迁移到新的中文积木（参数/字段/列表项不再是一串文本）。',
    '',
    '扩展：blocks.js 加积木定义 + index.html 加 toolbox 项 + generators.js 加生成分支。',
    '单测：node tests/run.js（纯 Node）；编译服务：node tests/test_compile.js / test_project.js / test_open_project.js。'
  ].join('\n');

  var TABS = [
    { id: 'rust', label: 'Rust 源码', sub: '可直接编辑 · 编译/复制/下载都用改后的代码', dl: 'generated.rs' },
    { id: 'project', label: '项目文件', sub: '点开 .rs 即在左侧显示积木 · 编译整个项目', dl: null },
    { id: 'output', label: '编译输出', sub: '点「编译」或「编译项目」看结果', dl: null },
    { id: 'report', label: '校验报告', sub: '积木层面的静态检查', dl: null },
    { id: 'help', label: '使用说明', sub: '怎么用 / 怎么扩展', dl: null }
  ];

  // 换过积木体系，缓存 key 必须变，否则旧的 gl_* 工作区会让 Blockly 加载失败
  var STORE = 'far-shore-rust-blocks-v2';
  var IN_BROWSER = (typeof location !== 'undefined' && typeof document !== 'undefined');
  var COMPILE_PORT = (function () {
    try { return (IN_BROWSER && new URLSearchParams(location.search).get('port')) || '8787'; }
    catch (e) { return '8787'; }
  }());
  var COMPILE_BASE = (IN_BROWSER && /^https?:$/.test(location.protocol))
    ? '' : 'http://127.0.0.1:' + COMPILE_PORT;

  var workspace = null, active = 'rust', last = null, timer = null;
  var compileLog = '', serverInfo = '';

  /* ── Rust 源码手改层（纯状态，可在 Node 下单测） ─────────────────
     rustOverride === null  -> 用积木生成的 last.rust
     否则                   -> 用手动编辑的源码；积木变化不会覆盖它        */
  var RUST_STORE = 'far-shore-rust-source-v1';
  var rustOverride = null;
  function rustSource() {
    return rustOverride !== null ? rustOverride : (last ? last.rust : '');
  }
  function rustIsEdited() { return rustOverride !== null; }
  function rustSetSource(text) {
    rustOverride = (text === null || text === undefined) ? null : String(text);
    if (IN_BROWSER) {
      try { localStorage.setItem(RUST_STORE, JSON.stringify(rustOverride)); } catch (e) { /* 隐私模式 */ }
    }
  }
  function rustRestore() { rustSetSource(null); }
  function rustLoadSource() {
    if (!IN_BROWSER) return;
    try {
      var raw = localStorage.getItem(RUST_STORE);
      if (raw === null) return;
      var v = JSON.parse(raw);
      rustOverride = (typeof v === 'string') ? v : null;
    } catch (e) { rustOverride = null; }
  }

  /* ── 项目文件区：点开文件 → 左侧工作区显示对应积木 ──────────────
     .rs 用 FSImport 尽力还原成中文积木，认不出的语法装进带中文标签的代码积木；
     .blockly.json / 导出的工作区 JSON 直接载入。项目 → 积木由此打通。   */
  var projectFiles = [];      // [{ path, content }]，path 为项目内相对路径
  var projectCurrent = -1;    // 当前在编辑器里打开的下标
  var projectEntry = '';      // rustc 模式的入口文件
  var projectBound = -1;      // 当前与左侧工作区联动的文件下标
  var lastBindNote = '';      // 最近一次还原的说明，用于状态栏
  var PROJECT_STORE = 'far-shore-project-v1';
  var RECENT_STORE = 'far-shore-recent-projects-v1';  // 「打开项目」最近打开的本机路径

  var $ = function (id) { return document.getElementById(id); };

  /* ── 旧工作区迁移：把「文本框写 Rust 语法」升级成子积木 ───────── */
  function migrateState(state) {
    var n = 0;
    function nid() { return 'mig_' + (++n); }
    function nb(type, fields, inputs) {
      var o = { type: type, id: nid() };
      if (fields) o.fields = fields;
      if (inputs) o.inputs = inputs;
      return o;
    }
    function V2(x) { return { block: x }; }
    function ch(ns) {
      for (var i = 0; i < ns.length - 1; i++) ns[i].next = { block: ns[i + 1] };
      return ns[0] || null;
    }
    function split(s) {
      return String(s || '').split(/[,\n]/).map(function (x) {
        return x.trim().replace(/,$/, '').trim();
      }).filter(Boolean);
    }
    var TYPES = {
      f64: 1, i32: 1, bool: 1, String: 1,
      'Vec<f64>': 1, 'Vec<i32>': 1, 'Vec<String>': 1
    };
    function declList(text, kind) {
      return split(text).map(function (p) {
        var m = p.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.+)$/);
        var name = m ? m[1] : (p.replace(/[^A-Za-z0-9_]/g, '') || 'x');
        var type = m ? m[2].trim() : 'f64';
        if (!TYPES[type]) type = 'f64';
        return nb(kind, { NAME: name, TYPE: type });
      });
    }
    function walk(node) {
      if (!node || typeof node !== 'object') return;
      // 旧版三种「原样 Rust」积木已删除：自动升级成带中文标签的代码积木
      if (node.type === 'rs_raw') { node.type = 'rs_code_value'; }
      if (node.type === 'rs_stmt_raw') { node.type = 'rs_code_stmt'; }
      if (node.type === 'rs_item_raw') { node.type = 'rs_code_item'; }
      var f = node.fields = node.fields || {};
      var ins = node.inputs = node.inputs || {};
      if (/^rs_code_/.test(node.type) && f.LABEL === undefined) f.LABEL = '代码';
      switch (node.type) {
        case 'rs_fn':
          if (f.PARAMS !== undefined) {
            var ps = declList(f.PARAMS, 'rs_param'); delete f.PARAMS;
            if (ps.length) ins.PARAMS = V2(ch(ps));
          }
          break;
        case 'rs_method':
          if (f.EXTRA !== undefined) {
            var es = declList(f.EXTRA, 'rs_param'); delete f.EXTRA;
            if (es.length) ins.EXTRA = V2(ch(es));
          }
          break;
        case 'rs_struct':
          if (f.FIELDS !== undefined) {
            var fs = declList(f.FIELDS, 'rs_field_def'); delete f.FIELDS;
            if (fs.length) ins.FIELDS = V2(ch(fs));
          }
          break;
        case 'rs_struct_lit':
          if (f.FIELDS !== undefined) {
            var sets = split(f.FIELDS).map(function (p) {
              var m = p.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.+)$/);
              return nb('rs_field_set', { NAME: m ? m[1] : 'x' },
                { VALUE: V2(nb('rs_code_value', { CODE: m ? m[2].trim() : p, LABEL: '代码' })) });
            });
            delete f.FIELDS;
            if (sets.length) ins.FIELDS = V2(ch(sets));
          }
          break;
        case 'rs_vec':
          if (f.ITEMS !== undefined) {
            var items = split(f.ITEMS).map(function (x) {
              return nb('rs_item', {}, { VALUE: V2(nb('rs_code_value', { CODE: x, LABEL: '代码' })) });
            });
            delete f.ITEMS;
            if (items.length) ins.ITEMS = V2(ch(items));
          }
          break;
        case 'rs_return':
          if (f.MODE === undefined) f.MODE = ins.VALUE ? 'val' : 'void';
          break;
      }
      Object.keys(ins).forEach(function (k) {
        var i = ins[k];
        if (i && (i.block || i.shadow)) walk(i.block || i.shadow);
      });
      if (node.next && node.next.block) walk(node.next.block);
    }
    try {
      ((state.blocks && state.blocks.blocks) || []).forEach(walk);
    } catch (e) { /* 迁移失败就交给 Blockly 的容错加载 */ }
    return state;
  }

  /* ── 名称自动补全：收集工作区里所有已声明的名字 ───────────────── */
  var NAME_BLOCKS = {
    rs_let: 1, rs_param: 1, rs_field_def: 1, rs_field_set: 1, rs_field_get: 1,
    rs_fn: 1, rs_struct: 1, rs_impl: 1, rs_method: 1, rs_for: 1, rs_for_each: 1
  };
  function collectNames(state) {
    var names = {}, seen = new Set();
    function walk(n) {
      if (!n || typeof n !== 'object' || seen.has(n)) return;
      seen.add(n);
      var f = n.fields || {};
      if (NAME_BLOCKS[n.type]) {
        var v = f.NAME || f.VAR;
        if (v && /^[A-Za-z_][A-Za-z0-9_]*$/.test(String(v))) names[String(v)] = 1;
      }
      if (n.inputs) Object.keys(n.inputs).forEach(function (k) {
        var i = n.inputs[k]; walk(i && (i.block || i.shadow));
      });
      walk(n.next && n.next.block);
    }
    ((state.blocks && state.blocks.blocks) || []).forEach(walk);
    return Object.keys(names).sort();
  }
  function updateNameList(names) {
    var dl = $('fs-name-list'), hint = $('hintbar');
    if (dl) {
      dl.innerHTML = '';
      names.forEach(function (n) {
        var o = document.createElement('option');
        o.value = n; dl.appendChild(o);
      });
    }
    if (hint) {
      hint.textContent = names.length
        ? '只填名字，其它全靠下拉和子积木。已声明：' + names.slice(0, 14).join('、') +
          (names.length > 14 ? ' …' : '') + '（名称框可自动补全）。点「编译」直接调 rustc。'
        : '只填名字，其它全靠下拉和子积木；右侧实时生成【普通 Rust】，点「编译」直接调 rustc。';
    }
  }

  /* ── 编译 ───────────────────────────────────────────────────── */
  function shortRustc(s) {
    var m = String(s || '').match(/rustc\s+[\d.]+/);
    return m ? m[0] : (s || '已连接');
  }
  function checkServer() {
    var badge = $('server-badge');
    if (!badge) return;
    badge.className = 'badge';
    badge.textContent = '编译服务：检测中…';
    fetch(COMPILE_BASE + '/api/health', { method: 'GET' })
      .then(function (r) { if (!r.ok) throw new Error('HTTP ' + r.status); return r.json(); })
      .then(function (j) {
        serverInfo = j.rustc || '';
        if (j.ok && j.rustcFound) {
          badge.className = 'badge ok';
          badge.textContent = '编译服务：已连接 · ' + shortRustc(j.rustc);
        } else {
          badge.className = 'badge off';
          badge.textContent = '编译服务：已连接，但没找到 rustc';
        }
      })
      .catch(function () {
        badge.className = 'badge off';
        badge.textContent = '编译服务：未启动（双击 start.bat）';
      });
  }
  function formatCompileLog(j, report) {
    var out = [];
    out.push('========== FarShore-tool 编译结果 ==========');
    if (j.error) {
      out.push('状态：失败 —— ' + j.error);
      out.push('');
      out.push('提示：浏览器不能直接调用 rustc，编译按钮需要本机小服务。');
      out.push('      双击 start.bat，再用 http://127.0.0.1:' + COMPILE_PORT + '/ 打开本工具。');
      return out.join('\n');
    }
    out.push('状态：' + (j.ok ? '成功' : '失败') +
      '   |   耗时 ' + (j.ms != null ? j.ms + ' ms' : '?'));
    out.push('rustc：' + (j.rustc || '未知'));
    if (j.cargo) out.push('cargo：' + j.cargo);
    out.push('编译模式：' + (j.mode === 'cargo' ? 'Cargo 项目' :
      j.mode === 'rustc' ? 'rustc 多文件（入口 ' + (j.entry || '自动') + '）' :
      '单文件 generated.rs'));
    out.push('编译命令：' + (j.command || 'rustc --edition 2021 generated.rs -o generated'));
    out.push('源码来源：' + (report ? '积木生成' : '手动编辑（可直接在「Rust 源码」tab 改任意 Rust）'));
    out.push('积木校验：' + (report ? (report.ok ? '通过' :
      report.errors.length + ' 个错误（仅供参考，以 rustc 为准）') : '未运行（手改模式下以 rustc 为准）'));
    out.push('');
    var c = j.compile || {};
    out.push('---- ① 编译阶段 ----');
    out.push(c.ok ? '[OK] ' + (j.command || 'rustc --edition 2021 generated.rs -o generated')
      : '[FAIL] 编译退出码 ' + c.exitCode);
    if (c.stderr && c.stderr.trim()) out.push(c.stderr.replace(/\s+$/, ''));
    if (c.stdout && c.stdout.trim()) out.push(c.stdout.replace(/\s+$/, ''));
    if (c.timedOut) out.push('（编译超时，已中止）');
    out.push('');
    out.push('---- ② 运行阶段 ----');
    if (!c.ok) out.push('（编译未通过，跳过运行）');
    else if (!j.run) out.push('（未勾选「同时运行」）');
    else {
      var r = j.run || {};
      out.push(r.ok ? '[OK] 程序退出码 0'
        : '[FAIL] 程序退出码 ' + r.exitCode + (r.timedOut ? '（运行超时）' : ''));
      if (r.stdout && r.stdout.trim()) {
        out.push(''); out.push('程序输出：'); out.push(r.stdout.replace(/\s+$/, ''));
      }
      if (r.stderr && r.stderr.trim()) {
        out.push(''); out.push('程序错误输出：'); out.push(r.stderr.replace(/\s+$/, ''));
      }
      if (!r.stdout && !r.stderr) out.push('（程序没有输出）');
    }
    out.push('');
    out.push('---- 小提示 ----');
    out.push('· rustc 报错里的 generated.rs:行号，可切到「Rust 源码」tab 对照。');
    out.push('· 改完积木直接再点「编译」，或按 Ctrl+Enter。');
    out.push('· 生成的是普通 Rust，也可以复制出来自己 rustc 编译。');
    if (j.mode === 'cargo') {
      out.push('· 这是 Cargo 项目：rustc 报错里的路径对应「项目文件」tab 里的文件。');
      out.push('· 依赖较多时 cargo 首次构建会久一些（上限 120 秒）。');
    } else if (j.mode === 'rustc') {
      out.push('· 多文件项目靠 mod 声明关联；入口在「项目文件」tab 底部选。');
    }
    return out.join('\n');
  }
  function offlineHelp(e) {
    return [
      '========== FarShore-tool 编译结果 ==========',
      '状态：无法连接本地编译服务',
      '',
      '原因：浏览器（尤其 file:// 打开时）不能直接调用本机的 rustc。',
      '解决：双击本目录下的 start.bat，它会自动：',
      '      1) 启动一个只监听 127.0.0.1 的小服务（python serve.py）',
      '      2) 用浏览器打开 http://127.0.0.1:' + COMPILE_PORT + '/',
      '      然后回到页面点「编译」即可。',
      '',
      '也可以手动： python serve.py',
      '端口被占用时： python serve.py 8888  （页面加 ?port=8888）',
      '',
      '错误信息：' + String((e && e.message) || e)
    ].join('\n');
  }
  function doCompile() {
    if (!last) return;
    var btn = $('btn-compile');
    var run = $('chk-run') ? $('chk-run').checked : true;
    btn.disabled = true;
    btn.textContent = '编译中…';
    setStatus('正在调用本机 rustc 编译…', false);
    active = 'output';
    compileLog = '编译中…（如果一直没反应，检查 start.bat 是否已启动）';
    render(); updateTabs();
    fetch(COMPILE_BASE + '/api/compile', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code: rustSource(), run: run })
    })
      .then(function (r) { return r.json(); })
      .then(function (j) {
        compileLog = formatCompileLog(j, rustIsEdited() ? null : last.report);
        setStatus(j.ok ? '编译成功' + (j.run && j.run.ok ? '，程序已运行' : '') :
          '编译失败，请看「编译输出」', !j.ok);
      })
      .catch(function (e) {
        compileLog = offlineHelp(e);
        setStatus('编译服务未启动（双击 start.bat）', true);
      })
      .then(function () {
        btn.disabled = false;
        btn.textContent = '编译';
        render(); updateTabs();
      });
  }

  /* ── 「打开项目」：按本机路径读入真实 Rust 项目 ────────────────── */
  function recentProjects() {
    try {
      var a = JSON.parse(localStorage.getItem(RECENT_STORE) || '[]');
      return Array.isArray(a)
        ? a.filter(function (x) { return x && typeof x.path === 'string'; })
        : [];
    } catch (e) { return []; }
  }
  function pushRecent(path, name) {
    var list = recentProjects().filter(function (x) { return x.path !== path; });
    list.unshift({ path: path, name: name || path.split(/[\\/]/).pop() });
    list = list.slice(0, 8);
    try { localStorage.setItem(RECENT_STORE, JSON.stringify(list)); } catch (e) { /* 隐私模式忽略 */ }
  }
  function renderRecent() {
    var box = $('dlg-recent');
    if (!box) return;
    box.innerHTML = '';
    var list = recentProjects();
    if (!list.length) return;
    var title = document.createElement('div');
    title.className = 'dlg-recent-title';
    title.textContent = '最近打开（点一下直接打开）';
    box.appendChild(title);
    list.forEach(function (x) {
      var b = document.createElement('button');
      b.type = 'button';
      b.textContent = x.name + '  —  ' + x.path;
      b.title = x.path;
      b.onclick = function () {
        $('dlg-path').value = x.path;
        doOpenDiskProject();
      };
      box.appendChild(b);
    });
  }
  /* ── Git 推送：把当前「项目文件」推到 GitHub 分支 ────────────────── */
  var GIT_STORE = 'far-shore-git-push-v1';
  function showGitDialog() {
    if (!$('dlg-git')) return;
    var cfg = {};
    try { cfg = JSON.parse(localStorage.getItem(GIT_STORE) || '{}') || {}; } catch (e) {}
    $('git-owner').value = cfg.owner || 'infinitecreater';
    $('git-repo').value = cfg.repo || 'far-shore';
    $('git-branch').value = cfg.branch || 'feature/game-logic-studio';
    $('git-prefix').value = cfg.prefix || '';
    $('git-include-blockly').checked = !!cfg.withBlocks;
    $('git-msg-box').textContent = '';
    $('dlg-git').hidden = false;
    setTimeout(function () { $('git-msg').focus(); }, 0);
  }
  function closeGitDialog() {
    if ($('dlg-git')) $('dlg-git').hidden = true;
  }
  function doGitPush() {
    var msgBox = $('git-msg-box'), btn = $('git-ok');
    var message = ($('git-msg').value || '').trim();
    if (!message) { msgBox.textContent = '请先填提交说明'; return; }
    if (!projectFiles.length) {
      msgBox.textContent = '当前项目文件是空的，请先「打开项目」或「浏览文件夹」';
      return;
    }
    var cfg = {
      owner: ($('git-owner').value || '').trim(),
      repo: ($('git-repo').value || '').trim(),
      branch: ($('git-branch').value || '').trim(),
      prefix: ($('git-prefix').value || '').trim(),
      withBlocks: !!$('git-include-blockly').checked
    };
    try { localStorage.setItem(GIT_STORE, JSON.stringify(cfg)); } catch (e) {}
    var includeBlocks = cfg.withBlocks;
    var files = projectFiles.filter(function (f) {
      return /\.(rs|toml|lock)$/i.test(f.path) ||
        (includeBlocks && /\.json$/i.test(f.path));
    }).map(function (f) { return { path: f.path, content: f.content }; });
    if (!files.length) { msgBox.textContent = '项目里没有 .rs / Cargo.toml 等可推送的文件'; return; }
    btn.disabled = true;
    btn.textContent = '推送中…';
    msgBox.textContent = '正在提交 ' + files.length + ' 个文件…';
    fetch(COMPILE_BASE + '/api/git-push', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        owner: cfg.owner, repo: cfg.repo, branch: cfg.branch,
        prefix: cfg.prefix, message: message, files: files
      })
    })
      .then(function (r) { return r.json(); })
      .then(function (j) {
        if (!j.ok) throw new Error(j.error || '推送失败');
        msgBox.textContent = '已推送 ' + j.count + ' 个文件 · ' + (j.sha || '').slice(0, 12);
        setStatus('Git 推送成功：' + (j.sha || '').slice(0, 12), false);
        if (j.url) {
          var a = document.createElement('a');
          a.href = j.url; a.target = '_blank'; a.rel = 'noopener';
          a.textContent = '查看提交';
          a.style.marginLeft = '8px'; a.style.color = 'var(--mint)';
          msgBox.appendChild(a);
        }
      })
      .catch(function (e) {
        msgBox.textContent = '推送失败：' + (e.message || e);
        setStatus('Git 推送失败', true);
      })
      .then(function () { btn.disabled = false; btn.textContent = '推送'; });
  }

  function showOpenProjectDialog() {
    if (!$('dlg-open')) return;
    $('dlg-msg').textContent = '';
    renderRecent();
    $('dlg-open').hidden = false;
    setTimeout(function () { $('dlg-path').focus(); }, 0);
  }
  function closeOpenProjectDialog() {
    if ($('dlg-open')) $('dlg-open').hidden = true;
  }
  function doOpenDiskProject() {
    var input = $('dlg-path'), msg = $('dlg-msg'), btn = $('dlg-ok');
    var p = (input.value || '').trim();
    if (!p) { msg.textContent = '请先填项目文件夹的绝对路径'; return; }
    btn.disabled = true;
    btn.textContent = '读取中…';
    msg.textContent = '';
    fetch(COMPILE_BASE + '/api/open-project', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path: p })
    })
      .then(function (r) {
        if (!r.ok) throw new Error('HTTP ' + r.status);
        return r.json();
      })
      .then(function (j) {
        if (!j.ok || !Array.isArray(j.files)) {
          throw new Error(j.error || '服务没有返回项目文件');
        }
        // 「打开项目」是切换项目：替换项目文件区（不改动磁盘上的任何文件）
        projectFiles = j.files.map(function (f) {
          return { path: f.path, content: f.content };
        });
        projectEntry = j.entry || '';
        projectCurrent = projectFiles.length ? 0 : -1;
        saveProjectStore();
        pushRecent(j.root || p, j.name || p.split(/[\\/]/).pop());
        active = 'project';
        closeOpenProjectDialog();
        render(); updateTabs();
        syncBlocksFromProject();
        setStatus('已打开项目「' + j.name + '」：' + projectFiles.length + ' 个文件'
          + (j.skipped ? ' · 跳过 ' + j.skipped + ' 个' : '')
          + (j.hasCargo ? ' · Cargo 项目' : ' · rustc 多文件')
          + (lastBindNote ? ' | 左侧积木 ← ' + lastBindNote : '')
          + ' → 可点「编译项目」', false);
      })
      .catch(function (e) {
        var offline = /Failed to fetch|NetworkError|Load failed|fetch/i.test(e.message || '');
        msg.textContent = offline
          ? '连不上本机服务：请双击 start.bat，再用 http://127.0.0.1:' + COMPILE_PORT + '/ 打开本工具。'
          : '打开失败：' + e.message;
        setStatus('打开项目失败：' + e.message, true);
      })
      .then(function () {
        btn.disabled = false;
        btn.textContent = '打开';
      });
  }

  /* ── 项目文件区：打开 / 编辑 / 编译整个项目 ───────────────────── */
  function projectPaths() {
    return projectFiles.map(function (f) { return f.path; });
  }
  function hasCargo() {
    return projectPaths().some(function (p) {
      return p === 'Cargo.toml' || /\/Cargo\.toml$/.test(p);
    });
  }
  function projectModeText() {
    if (!projectFiles.length) return '尚未载入项目文件';
    return hasCargo() ? '检测到 Cargo.toml → 用 cargo build' : '无 Cargo.toml → 用 rustc 按入口编译';
  }
  function saveProjectStore() {
    try {
      localStorage.setItem(PROJECT_STORE, JSON.stringify({
        files: projectFiles, entry: projectEntry
      }));
    } catch (e) { /* 隐私模式 / 容量满，忽略 */ }
  }
  function loadProjectStore() {
    try {
      var raw = localStorage.getItem(PROJECT_STORE);
      if (!raw) return;
      var o = JSON.parse(raw);
      if (o && Array.isArray(o.files)) {
        projectFiles = o.files.filter(function (f) {
          return f && typeof f.path === 'string' && typeof f.content === 'string';
        });
        projectEntry = typeof o.entry === 'string' ? o.entry : '';
        projectCurrent = projectFiles.length ? 0 : -1;
      }
    } catch (e) { /* 损坏缓存忽略 */ }
  }
  /* ── 项目文件 → 左侧积木工作区 ──────────────────────────────── */
  /** 只认工具自己导出的工作区文件名，避免把 package.json 之类混进项目。 */
  function isWorkspaceFileName(name) {
    return /\.blockly\.json$/i.test(name) || /rust-blocks-workspace\.json$/i.test(name);
  }
  function isBlocksFile(f) {
    return !!f && (/\.rs$/i.test(f.path) ||
      (/\.json$/i.test(f.path) && FSImport.isWorkspaceJson(f.content)));
  }
  function pickBlocksIndex(entry) {
    var i;
    // 一定优先用当前导入器重新解析 .rs：项目里可能留着以前导出的旧工作区 JSON，
    // 自动优先读它会让新的积木化结果完全显示不出来（用户看到满屏「原样顶层 Rust 代码」）。
    // 工作区 JSON 仍然支持，但要用户在「项目文件」列表里手动点它才载入。
    if (entry) {
      for (i = 0; i < projectFiles.length; i++) {
        if (projectFiles[i].path === entry && /\.rs$/i.test(projectFiles[i].path)) return i;
      }
    }
    for (i = 0; i < projectFiles.length; i++) {
      if (/(^|\/)(main|generated)\.rs$/.test(projectFiles[i].path)) return i;
    }
    for (i = 0; i < projectFiles.length; i++) {
      if (/\.rs$/i.test(projectFiles[i].path)) return i;
    }
    for (i = 0; i < projectFiles.length; i++) {
      if (/\.json$/i.test(projectFiles[i].path) && FSImport.isWorkspaceJson(projectFiles[i].content)) return i;
    }
    return -1;
  }
  function loadBlocksFromProject(i) {
    var f = projectFiles[i];
    if (!f) return false;
    var state = null, note = '';
    if (/\.json$/i.test(f.path) && FSImport.isWorkspaceJson(f.content)) {
      try {
        state = migrateState(JSON.parse(f.content));
        note = '工作区 JSON 已直接载入左侧';
      } catch (e) { setStatus('工作区文件读取失败：' + e.message, true); return false; }
    } else if (/\.rs$/i.test(f.path)) {
      var r = FSImport.rustToState(f.content);
      state = r.state;
      note = '已还原 ' + r.stats.items + ' 个顶层项 / ' + r.stats.statements + ' 条语句' +
        (r.stats.raws ? '，其中 ' + r.stats.raws + ' 处用带中文标签的代码积木保留' : '');
    } else return false;
    projectBound = i;
    lastBindNote = f.path + '：' + note;
    load(state, true);
    setStatus('左侧工作区 ← ' + lastBindNote, false);
    return true;
  }
  /** 打开项目 / 浏览文件夹 / 导入项目后，把最合适的文件送进左侧工作区。 */
  function syncBlocksFromProject() {
    var i = pickBlocksIndex(projectEntry);
    if (i < 0) return false;
    projectCurrent = i;
    return loadBlocksFromProject(i);
  }

  function renderProject() {
    var list = $('proj-list'), ed = $('proj-editor'), sel = $('proj-entry');
    if (!list || !ed || !sel) return;
    list.innerHTML = '';
    if (!projectFiles.length) {
      var empty = document.createElement('div');
      empty.className = 'proj-empty';
      empty.innerHTML = '还没有项目文件。<br><br>点顶栏「打开项目」填本机路径，<br>'
        + '或「浏览文件夹」整个读进来。<br><br>'
        + '也可以点「加入生成源码」<br>把积木生成的 Rust 放进来。';
      list.appendChild(empty);
    }
    projectFiles.forEach(function (f, i) {
      var btn = document.createElement('button');
      btn.className = 'proj-item' + (i === projectCurrent ? ' active' : '') +
        (i === projectBound ? ' bound' : '');
      btn.textContent = (i === projectBound ? '● ' : '') + f.path + '  (' + f.content.length + ')';
      btn.title = f.path;
      btn.onclick = function () { selectProject(i); };
      list.appendChild(btn);
    });
    sel.innerHTML = '';
    var rs = projectFiles.filter(function (f) { return /\.rs$/.test(f.path); });
    if (!rs.length) {
      var o0 = document.createElement('option');
      o0.value = ''; o0.textContent = '（无 .rs 文件）'; sel.appendChild(o0);
    } else {
      rs.forEach(function (f) {
        var o = document.createElement('option');
        o.value = f.path; o.textContent = f.path; sel.appendChild(o);
      });
      var valid = rs.some(function (f) { return f.path === projectEntry; });
      projectEntry = valid ? projectEntry : rs[0].path;
      sel.value = projectEntry;
    }
    sel.disabled = hasCargo();
    ed.value = projectCurrent >= 0 ? projectFiles[projectCurrent].content : '';
    ed.disabled = projectCurrent < 0;
    $('proj-meta').textContent = projectFiles.length
      ? projectFiles.length + ' 个文件 · ' + (hasCargo() ? 'Cargo 项目' : 'rustc 多文件')
      : '';
    $('proj-mode').textContent = projectModeText() +
      (projectBound >= 0 && projectFiles[projectBound]
        ? ' · 左侧积木 ← ' + projectFiles[projectBound].path : '');
  }
  function selectProject(i) {
    projectCurrent = i;
    // 点开查看项目文件 → 左侧工作区直接显示对应的 blockly 代码
    if (isBlocksFile(projectFiles[i])) {
      if (loadBlocksFromProject(i)) return;
    }
    renderProject(); render();
  }
  function addProjectFile(path, content) {
    path = String(path || '').replace(/\\/g, '/').replace(/^\/+/, '');
    if (!path) return;
    var idx = -1;
    for (var i = 0; i < projectFiles.length; i++) {
      if (projectFiles[i].path === path) { idx = i; break; }
    }
    if (idx >= 0) { projectFiles[idx].content = content; projectCurrent = idx; }
    else { projectFiles.push({ path: path, content: content }); projectCurrent = projectFiles.length - 1; }
    saveProjectStore();
  }
  function readProjectFiles(fileList) {
    var files = Array.prototype.slice.call(fileList || []);
    var wanted = files.filter(function (f) {
      return /\.(rs|toml|lock)$/i.test(f.name) || isWorkspaceFileName(f.name);
    });
    if (!wanted.length) { setStatus('没找到 .rs / Cargo.toml / 工作区 .json 文件', true); return; }
    var pending = wanted.length, loaded = 0;
    wanted.forEach(function (f) {
      var reader = new FileReader();
      reader.onload = function () {
        var raw = (f.webkitRelativePath || f.name || '').replace(/\\/g, '/');
        // 浏览器选文件夹时 webkitRelativePath 会带一层顶层目录名，
        // 例如 far-shore-v57-demo/src/main.rs。项目内路径必须以项目根为基准，
        // 否则 Cargo.toml 会变成 far-shore-v57-demo/Cargo.toml，cargo build 找不到 manifest。
        var p = raw;
        if (f.webkitRelativePath && raw.indexOf('/') >= 0) {
          p = raw.slice(raw.indexOf('/') + 1);
        }
        addProjectFile(p, String(reader.result || ''));
        loaded++;
        if (--pending === 0) {
          active = 'project';
          renderProject(); render(); updateTabs();
          syncBlocksFromProject();
          renderProject();
          setStatus('已载入 ' + loaded + ' 个项目文件'
            + (lastBindNote ? ' · 左侧积木 ← ' + lastBindNote : '')
            + ' → 可点「编译项目」', false);
        }
      };
      reader.onerror = function () {
        if (--pending === 0) { renderProject(); render(); }
        setStatus('读取失败：' + f.name, true);
      };
      reader.readAsText(f, 'utf-8');
    });
  }
  function projectSummary() {
    if (!projectFiles.length) {
      return '【项目文件】空\n\n点顶栏「打开项目」填本机项目路径，\n'
        + '或「浏览文件夹」/「打开 .rs」载入源码，\n'
        + '也可以点「加入生成源码」把积木生成的 Rust 放进来。';
    }
    var out = [];
    out.push('【项目文件】' + projectFiles.length + ' 个 · ' + projectModeText());
    out.push('入口：' + (projectEntry || '自动'));
    out.push('');
    projectFiles.forEach(function (f, i) {
      out.push((i === projectCurrent ? '* ' : '  ') + f.path + '  (' + f.content.length + ' 字符)');
    });
    out.push('');
    out.push('点开任意 .rs / 工作区 .json，左侧工作区会立即还原成积木；');
    out.push('认不出的语法装进带中文标签的代码积木，代码不会丢。');
    out.push('「写回文件」把当前 Rust 源码写回选中的项目文件（只改浏览器里的副本）。');
    out.push('点「编译项目」把整个项目交给本机 rustc / cargo。');
    return out.join('\n');
  }
  function doCompileProject() {
    if (!projectFiles.length) {
      setStatus('项目里没有文件，先点「打开项目」或「浏览文件夹」', true);
      active = 'project'; render(); updateTabs();
      return;
    }
    var btn = $('btn-compile-project');
    var run = $('chk-run') ? $('chk-run').checked : true;
    btn.disabled = true;
    btn.textContent = '编译项目中…';
    active = 'output';
    compileLog = '编译项目中…（有 Cargo.toml 用 cargo build，否则 rustc 按入口编译）';
    setStatus('正在编译整个项目…', false);
    render(); updateTabs();
    fetch(COMPILE_BASE + '/api/compile-project', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        files: projectFiles.map(function (f) { return { path: f.path, content: f.content }; }),
        entry: projectEntry,
        run: run
      })
    })
      .then(function (r) { return r.json(); })
      .then(function (j) {
        compileLog = formatCompileLog(j, null);
        setStatus(j.ok ? '项目编译成功' + (j.run && j.run.ok ? '，程序已运行' : '') :
          '项目编译失败，请看「编译输出」', !j.ok);
      })
      .catch(function (e) {
        compileLog = offlineHelp(e);
        setStatus('编译服务未启动（双击 start.bat）', true);
      })
      .then(function () {
        btn.disabled = false;
        btn.textContent = '编译项目';
        render(); updateTabs();
      });
  }

  function needsArrange(state) {
    var tops = (state.blocks && state.blocks.blocks) || [];
    if (tops.length <= 1) return false;
    // 示例 / 旧工作区若所有顶层积木都没坐标，Blockly 会把它们全堆在 (0,0)
    if (tops.every(function (b) { return b.x === undefined || b.y === undefined; })) return true;
    // 或者全都挤在同一个点（旧版示例存进 localStorage 的样子）
    var x0 = tops[0].x || 0, y0 = tops[0].y || 0;
    return tops.every(function (b) {
      return Math.abs((b.x || 0) - x0) < 4 && Math.abs((b.y || 0) - y0) < 4;
    });
  }
  function arrange() {
    try { if (workspace && workspace.cleanUp) workspace.cleanUp(); }
    catch (e) { /* 整理失败不影响使用 */ }
  }

  /* ── 启动 / UI ──────────────────────────────────────────────── */
  function boot() {
    if (typeof Blockly === 'undefined') {
      return fatal('Blockly 没加载成功。请确认 vendor/ 下三个 js 都在，并直接用 index.html 打开。');
    }
    if (!Blockly.serialization || !Blockly.serialization.workspaces) {
      return fatal('Blockly 版本过旧：需要 >= 9 的 serialization API（vendor 内置 9.3.3）。');
    }
    try {
      FSBlocks.define();
      workspace = Blockly.inject('blocklyDiv', {
        toolbox: $('toolbox'),
        media: 'vendor/media/',
        grid: { spacing: 20, length: 2, colour: '#3a4552', snap: true },
        trashcan: true, scrollbars: true,
        zoom: {
          controls: true, wheel: true, startScale: 0.75,
          maxScale: 1.6, minScale: 0.3, scaleSpeed: 1.1
        }
      });

      var state = null;
      try {
        var raw = localStorage.getItem(STORE);
        if (raw) state = JSON.parse(raw);
      } catch (e) { /* 忽略损坏缓存 */ }
      if (!state || !state.blocks || !state.blocks.blocks || !state.blocks.blocks.length) {
        state = DEMO_STATE;
      } else {
        state = migrateState(state);
      }
      try {
        Blockly.serialization.workspaces.load(state, workspace);
        if (needsArrange(state)) arrange();
      } catch (e) {
        workspace.clear();
        Blockly.serialization.workspaces.load(DEMO_STATE, workspace);
        arrange();
        setStatus('旧工作区加载失败，已恢复示例：' + e.message, true);
      }
      workspace.addChangeListener(function () { schedule(); });

      bindUI();
      rustLoadSource();
      loadProjectStore();
      refresh();
      checkServer();
    } catch (e) {
      fatal(String((e && e.stack) || e));
    }
  }

  function fatal(msg) {
    var d = $('fatal');
    d.style.display = 'block';
    d.textContent = '编辑器启动失败\n\n' + msg;
    setStatus('启动失败', true);
  }

  function bindUI() {
    var bar = $('tabs');
    TABS.forEach(function (t) {
      var btn = document.createElement('button');
      btn.className = 'tab';
      btn.textContent = t.label;
      btn.setAttribute('data-tab', t.id);
      btn.onclick = function () { active = t.id; updateTabs(); render(); };
      bar.appendChild(btn);
    });

    $('btn-demo').onclick = function () { load(DEMO_STATE, true); };
    $('btn-clear').onclick = function () {
      if (confirm('清空工作区？可用「载入示例」恢复。')) {
        load({ blocks: { languageVersion: 0, blocks: [] }, variables: [] });
      }
    };
    $('btn-export').onclick = doExport;
    $('btn-import').onclick = function () { $('file-input').click(); };
    $('file-input').onchange = doImport;
    $('btn-compile').onclick = doCompile;

    /* Rust 源码 tab：随意手改 / 从零写 / 恢复积木生成 */
    $('rust-editor').oninput = function () {
      rustSetSource($('rust-editor').value);
      var mode = $('rust-mode');
      if (mode) {
        mode.textContent = '已手动修改 · 编译用你的代码';
        mode.className = 'rust-mode edited';
      }
      if ($('btn-rust-restore')) $('btn-rust-restore').hidden = false;
      setStatus('源码已手动修改；「编译」「复制」「下载 .rs」都用你改后的代码', false);
    };
    $('rust-editor').onkeydown = function (e) {
      if (e.key !== 'Tab' || e.ctrlKey || e.altKey || e.metaKey) return;
      e.preventDefault();
      var ed = $('rust-editor'), p = ed.selectionStart, q = ed.selectionEnd;
      ed.value = ed.value.slice(0, p) + '    ' + ed.value.slice(q);
      ed.selectionStart = ed.selectionEnd = p + 4;
      ed.dispatchEvent(new Event('input'));
    };
    $('btn-rust-blank').onclick = function () {
      if (rustIsEdited() && !confirm('当前手动修改的源码会被清空，确定从零写？')) return;
      rustSetSource('fn main() {\n    \n}\n');
      render();
      var ed = $('rust-editor');
      ed.focus(); ed.selectionStart = ed.selectionEnd = 'fn main() {\n    '.length;
      setStatus('已清空源码，直接写任意 Rust 即可；点「恢复生成」可回到积木结果', false);
    };
    $('btn-rust-restore').onclick = function () {
      if (rustIsEdited() && !confirm('放弃手动修改的源码，恢复为积木生成的代码？')) return;
      rustRestore(); render();
      setStatus('已恢复为积木生成的源码', false);
    };

    /* 打开项目 / 浏览文件夹 / 打开 .rs / 编译项目 */
    $('btn-open-rs').onclick = function () { $('file-rs').click(); };
    $('btn-open-project').onclick = function () { $('file-dir').click(); };
    $('file-rs').onchange = function (ev) { readProjectFiles(ev.target.files); ev.target.value = ''; };
    $('file-dir').onchange = function (ev) { readProjectFiles(ev.target.files); ev.target.value = ''; };
    $('btn-compile-project').onclick = doCompileProject;

    /* 「打开项目」对话框 */
    $('btn-open-disk-project').onclick = showOpenProjectDialog;
    $('dlg-ok').onclick = doOpenDiskProject;
    $('dlg-cancel').onclick = closeOpenProjectDialog;
    $('dlg-open').onclick = function (e) {
      if (e.target === $('dlg-open')) closeOpenProjectDialog();
    };
    $('dlg-path').onkeydown = function (e) {
      if (e.key === 'Enter') { e.preventDefault(); doOpenDiskProject(); }
      else if (e.key === 'Escape') closeOpenProjectDialog();
    };

    /* 「Git 推送」对话框 */
    $('btn-git-push').onclick = showGitDialog;
    $('git-ok').onclick = doGitPush;
    $('git-cancel').onclick = closeGitDialog;
    $('dlg-git').onclick = function (e) {
      if (e.target === $('dlg-git')) closeGitDialog();
    };
    $('git-msg').onkeydown = function (e) {
      if (e.key === 'Enter') { e.preventDefault(); doGitPush(); }
      else if (e.key === 'Escape') closeGitDialog();
    };

    /* 项目文件面板内操作 */
    $('btn-proj-new').onclick = function () {
      var name = prompt('新文件名（项目内相对路径，如 src/helper.rs）：', 'src/new.rs');
      if (!name) return;
      name = name.replace(/\\/g, '/').replace(/^\/+/, '');
      if (!/\.(rs|toml)$/i.test(name)) { setStatus('文件名要以 .rs 或 .toml 结尾', true); return; }
      addProjectFile(name, '// ' + name + '\n');
      renderProject(); render();
    };
    $('btn-proj-to-blocks').onclick = function () {
      if (projectCurrent < 0) { setStatus('先在左边文件列表点开一个 .rs 文件', true); return; }
      if (!isBlocksFile(projectFiles[projectCurrent])) {
        setStatus('当前文件不是 .rs 或工作区 .json', true); return;
      }
      loadBlocksFromProject(projectCurrent);
      renderProject();
    };
    $('btn-proj-from-blocks').onclick = function () {
      if (projectCurrent < 0) { setStatus('先在左边文件列表点开一个 .rs 文件', true); return; }
      var f = projectFiles[projectCurrent];
      if (!/\.rs$/i.test(f.path)) { setStatus('只有 .rs 文件能写回源码', true); return; }
      var src = rustSource();
      if (f.path !== 'generated.rs' &&
          !confirm('把当前 Rust 源码写回「' + f.path + '」？\n'
            + '只改浏览器里的项目副本，不动磁盘上的原文件。')) return;
      f.content = src;
      saveProjectStore(); renderProject();
      setStatus('已写回 ' + f.path + (rustIsEdited() ? '（含你的手动修改）' : '') +
        ' · 需要落盘可点「保存当前」', false);
    };
    $('btn-proj-add-generated').onclick = function () {
      if (!last) return;
      addProjectFile('generated.rs', rustSource());
      renderProject(); render();
      setStatus('已把当前源码加入项目（generated.rs）' +
        (rustIsEdited() ? '，含你的手动修改' : ''), false);
    };
    $('btn-proj-save').onclick = function () {
      if (projectCurrent < 0) return;
      download(projectFiles[projectCurrent].path.split('/').pop(),
        projectFiles[projectCurrent].content);
      setStatus('已保存当前文件（下载到浏览器默认目录）', false);
    };
    $('btn-proj-remove').onclick = function () {
      if (projectCurrent < 0) return;
      var p = projectFiles[projectCurrent].path;
      if (!confirm('从项目里移除 ' + p + '？（不会删除磁盘上的原文件）')) return;
      projectFiles.splice(projectCurrent, 1);
      projectCurrent = projectFiles.length
        ? Math.min(projectCurrent, projectFiles.length - 1) : -1;
      if (projectEntry === p) projectEntry = '';
      if (projectBound >= projectFiles.length) projectBound = -1;
      saveProjectStore(); renderProject(); render();
    };
    $('btn-proj-clear').onclick = function () {
      if (!confirm('清空项目文件列表？（不会删除磁盘文件）')) return;
      projectFiles = []; projectCurrent = -1; projectEntry = '';
      projectBound = -1; lastBindNote = '';
      saveProjectStore(); renderProject(); render();
    };
    $('btn-proj-export').onclick = function () {
      if (!projectFiles.length) { setStatus('项目为空', true); return; }
      download('farshore-project.json',
        JSON.stringify({ files: projectFiles, entry: projectEntry }, null, 2));
      setStatus('已导出项目 .json', false);
    };
    $('btn-proj-import').onclick = function () { $('file-project-json').click(); };
    $('file-project-json').onchange = function (ev) {
      var f = ev.target.files && ev.target.files[0];
      if (!f) return;
      var reader = new FileReader();
      reader.onload = function () {
        try {
          var o = JSON.parse(String(reader.result));
          if (!o || !Array.isArray(o.files)) throw new Error('不是合法的项目 JSON');
          projectFiles = o.files.filter(function (x) {
            return x && typeof x.path === 'string' && typeof x.content === 'string';
          });
          projectEntry = typeof o.entry === 'string' ? o.entry : '';
          projectCurrent = projectFiles.length ? 0 : -1;
          saveProjectStore(); renderProject(); render();
          syncBlocksFromProject(); renderProject();
          setStatus('已导入项目：' + f.name
            + (lastBindNote ? ' · 左侧积木 ← ' + lastBindNote : ''), false);
        } catch (e) { setStatus('导入项目失败：' + e.message, true); }
      };
      reader.readAsText(f, 'utf-8');
      ev.target.value = '';
    };
    $('proj-editor').oninput = function () {
      if (projectCurrent < 0) return;
      projectFiles[projectCurrent].content = $('proj-editor').value;
      saveProjectStore();
      // 只改列表里的字符数，不重建编辑器（会丢光标）
      var items = $('proj-list').querySelectorAll('.proj-item');
      if (items[projectCurrent]) {
        items[projectCurrent].textContent = projectFiles[projectCurrent].path +
          '  (' + projectFiles[projectCurrent].content.length + ')';
      }
    };
    $('proj-entry').onchange = function () {
      projectEntry = $('proj-entry').value;
      saveProjectStore();
    };

    document.addEventListener('keydown', function (e) {
      if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') { e.preventDefault(); doCompile(); }
    });
    $('btn-copy').onclick = function () {
      copyText(currentText());
      setStatus('已复制当前面板内容', false);
    };
    $('btn-download').onclick = doDownload;
    updateTabs();
  }

  function load(state, arrangeToo) {
    // 换了工作区，手改源码对应的就是另一套积木了，让用户自己决定保不保留
    if (rustIsEdited() && !confirm(
      '工作区已更换。放弃手动修改的 Rust 源码、改用新积木生成的代码？\n' +
      '（选「取消」则保留你手写的源码）')) {
      // 保留手改
    } else {
      rustRestore();
    }
    workspace.clear();
    Blockly.serialization.workspaces.load(state, workspace);
    if (arrangeToo || needsArrange(state)) arrange();
    refresh();
  }
  function schedule() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(refresh, 150);
  }
  function refresh() {
    var state;
    try {
      state = Blockly.serialization.workspaces.save(workspace);
    } catch (e) {
      setStatus('工作区序列化失败：' + e.message, true);
      return;
    }
    try { localStorage.setItem(STORE, JSON.stringify(state)); } catch (e) { /* 隐私模式 */ }
    last = FSGen.generate(state);
    updateNameList(collectNames(state));
    render();
    var r = last.report, c = r.counts;
    setStatus(
      'main ' + c.mains + ' · fn ' + c.fns + ' · struct ' + c.structs +
      ' · impl ' + c.impls + ' · 方法 ' + c.methods +
      '   |   语句 ' + c.statements + ' · 值 ' + c.values + ' · 辅助 ' + c.helpers +
      '   |   ' + (r.ok ? '校验通过，可点「编译」' : r.errors.length + ' 个错误') +
      ' · ' + r.warnings.length + ' 个提示' +
      (rustIsEdited() ? '   |   源码为手动修改版，点「恢复生成」可同步积木' : ''),
      !r.ok
    );
  }

  function currentText() {
    if (!last) return '';
    if (active === 'report') return reportText(last.report);
    if (active === 'help') return HELP;
    if (active === 'project') return projectSummary();
    if (active === 'output') return compileLog || '（还没编译。点右上角「编译」/「编译项目」，或按 Ctrl+Enter。）';
    return rustSource();
  }
  function render() {
    if (!last) return;
    var isProj = (active === 'project');
    var isRust = (active === 'rust');
    $('preview').hidden = isProj || isRust;
    var pane = $('project-pane');
    if (pane) pane.hidden = !isProj;
    var ed = $('rust-editor');
    if (ed) {
      ed.hidden = !isRust;
      // 只在内容确实不同时赋值，避免打断输入光标
      if (isRust && ed.value !== rustSource()) ed.value = rustSource();
    }
    // 源码 tab 专属的两个按钮与状态徽章
    var blank = $('btn-rust-blank'), restore = $('btn-rust-restore'), mode = $('rust-mode');
    if (blank) blank.hidden = !isRust;
    if (restore) restore.hidden = !(isRust && rustIsEdited());
    if (mode) {
      mode.hidden = !isRust;
      mode.textContent = rustIsEdited() ? '已手动修改 · 编译用你的代码' : '由积木生成';
      mode.className = 'rust-mode' + (rustIsEdited() ? ' edited' : '');
    }
    if (isProj) renderProject();
    if (!isRust) $('preview').textContent = currentText() || '（空）';
    var t = TABS.filter(function (x) { return x.id === active; })[0] || TABS[0];
    $('tab-label').textContent = t.label;
    $('tab-sub').textContent = t.sub;
    $('btn-download').disabled = !t.dl;
    updateTabs();
  }
  function updateTabs() {
    Array.prototype.forEach.call(document.querySelectorAll('.tab'), function (btn) {
      btn.className = 'tab' + (btn.getAttribute('data-tab') === active ? ' active' : '');
    });
  }
  function reportText(r) {
    var out = [];
    out.push(r.ok ? '[PASS] 校验通过 —— 生成的是普通 Rust，可点「编译」交给 rustc 验证' :
      '[FAIL] 校验未通过 —— 请先修下面的错误');
    out.push('顶层：main ' + r.counts.mains + ' · fn ' + r.counts.fns +
      ' · struct ' + r.counts.structs + ' · impl ' + r.counts.impls +
      ' · 方法 ' + r.counts.methods);
    out.push('积木：语句 ' + r.counts.statements + ' · 值 ' + r.counts.values +
      ' · 辅助子积木 ' + r.counts.helpers);
    out.push('');
    out.push('── 错误 (' + r.errors.length + ') ──');
    if (r.errors.length) r.errors.forEach(function (e) { out.push('  x ' + e); });
    else out.push('  （无）');
    out.push('');
    out.push('── 提示 (' + r.warnings.length + ') ──');
    if (r.warnings.length) r.warnings.forEach(function (e) { out.push('  ! ' + e); });
    else out.push('  （无）');
    return out.join('\n');
  }

  function doDownload() {
    var t = TABS.filter(function (x) { return x.id === active; })[0];
    if (!t || !t.dl) return;
    download(t.dl, currentText());
    setStatus('已下载 ' + t.dl, false);
  }
  function download(name, text) {
    var blob = new Blob([text], { type: 'text/plain;charset=utf-8' });
    var a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = name;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    setTimeout(function () { URL.revokeObjectURL(a.href); }, 1000);
  }
  function doExport() {
    try {
      var state = Blockly.serialization.workspaces.save(workspace);
      download('rust-blocks-workspace.json', JSON.stringify(state, null, 2));
      setStatus('已导出工作区 JSON（可提交到仓库，下次导入继续改）', false);
    } catch (e) {
      setStatus('导出失败：' + e.message, true);
    }
  }
  function doImport(ev) {
    var f = ev.target.files && ev.target.files[0];
    if (!f) return;
    var reader = new FileReader();
    reader.onload = function () {
      try {
        var state = JSON.parse(String(reader.result));
        if (!state.blocks || !state.blocks.blocks) throw new Error('不是合法的 Blockly 工作区 JSON');
        load(migrateState(state));
        setStatus('已导入工作区：' + f.name, false);
      } catch (e) {
        setStatus('导入失败：' + e.message, true);
      }
    };
    reader.readAsText(f, 'utf-8');
    ev.target.value = '';
  }
  function copyText(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).catch(function () { legacyCopy(text); });
    } else legacyCopy(text);
  }
  function legacyCopy(text) {
    var ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    try { document.execCommand('copy'); } catch (e) { /* file:// 下可能不可用 */ }
    document.body.removeChild(ta);
  }
  function setStatus(msg, bad) {
    var el = $('status');
    el.textContent = msg;
    el.className = 'status' + (bad ? ' bad' : '');
  }

  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', boot);
    } else boot();
  }

  // 供 Node 单测 / 浏览器控制台调试使用
  var API = {
    DEMO_STATE: DEMO_STATE, HELP: HELP, STORE: STORE, PROJECT_STORE: PROJECT_STORE,
    RUST_STORE: RUST_STORE,
    migrateState: migrateState, collectNames: collectNames,
    rustSource: rustSource, rustIsEdited: rustIsEdited,
    rustSetSource: rustSetSource, rustRestore: rustRestore
  };
  if (typeof window !== 'undefined') window.FSStudio = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})();
