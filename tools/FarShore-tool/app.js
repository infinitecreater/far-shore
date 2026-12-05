/*!
 * app.js — 装配层：积木 -> 普通 Rust 源码预览 -> 复制 / 下载 / 工作区存取。
 * 纯静态，双击 index.html 即可用；不连任何服务，不读写游戏 data/ 目录。
 *
 * 生成的是【普通 Rust】：只用标准库，可直接 rustc 编译，不依赖游戏引擎。
 */
(function () {
  'use strict';

  /* ── 内置示例：一个能跑的小游戏逻辑片段 ─────────────────────────
     struct Robot + impl(move_by) + fn simulate(..) -> f64 + fn main()
     覆盖：结构体 / 方法 / 函数 / for / if / return / 断言 / 打印 / 调用
  */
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

  var DEMO_STATE = {
    blocks: {
      languageVersion: 0,
      blocks: [
        b('rs_struct', { NAME: 'Robot', FIELDS: 'x: f64, y: f64, battery: f64' }),

        b('rs_impl', { NAME: 'Robot' }, {
          DO: V(b('rs_method',
            { NAME: 'move_by', RECEIVER: 'mutref', EXTRA: 'dx: f64, dy: f64', RET: 'none' },
            { DO: V(chain([
              b('rs_assign', { NAME: 'self.x', OP: 'add' }, { VALUE: V(b('rs_var', { NAME: 'dx' })) }),
              b('rs_assign', { NAME: 'self.y', OP: 'add' }, { VALUE: V(b('rs_var', { NAME: 'dy' })) }),
              b('rs_print', { LABEL: 'Robot moved' })
            ])) }))
        }),

        b('rs_fn', { NAME: 'simulate', PARAMS: 'days: i32, start: f64', RET: 'f64' }, {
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
            b('rs_return', {}, { VALUE: V(b('rs_var', { NAME: 'total' })) })
          ]))
        }),

        b('rs_main', {}, {
          DO: V(chain([
            b('rs_let', { MUT: 'TRUE', NAME: 'r', TYPE: 'auto' }, {
              VALUE: V(b('rs_struct_lit',
                { NAME: 'Robot', FIELDS: 'x: 0.0, y: 0.0, battery: 1.0' }))
            }),
            b('rs_call', { NAME: 'r.move_by', ARGS: '1.5, 2.5' }),
            b('rs_let', { MUT: 'FALSE', NAME: 'result', TYPE: 'auto' }, {
              VALUE: V(b('rs_call_expr', { NAME: 'simulate', ARGS: '5, 1.0' }))
            }),
            b('rs_print', { LABEL: '模拟结果' }, { VALUE: V(b('rs_var', { NAME: 'result' })) }),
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
    'FarShore-tool — 普通 Rust 可视化编程器',
    '',
    '用途：拖积木写【普通 Rust 源码】。生成的文件只用标准库，',
    '不依赖 far-shore 引擎 / World / Command / hash64 / 任何外部 crate，',
    '可以直接 rustc --edition 2021 generated.rs -o generated 编译运行。',
    '',
    '── 顶层积木（Rust item）──',
    '  fn main()       程序入口，全文件有且只有一个（没有会自动补一个空的）',
    '  fn name(..)     普通函数，参数写 name: type，返回值可下拉选',
    '  struct Name     结构体定义，字段写 name: type, ...',
    '  impl Name       impl 块，里面只能放「方法」积木（&self / &mut self）',
    '',
    '── 语句积木 ──',
    '  let [mut] x = expr;    /  x = expr;  x += expr;',
    '  if / else、for i in a..b、for x in vec、while、break、continue、return',
    '  println!、assert!、fn(args);、// 注释',
    '',
    '── 值积木 ──',
    '  数字 f64 / 整数 i32 / bool / 字符串 String / 变量',
    '  vec!、结构体字面量、format!、.len()、函数调用表达式',
    '  四则 + - * / %、比较 == != < <= > >=、&& || !、as 转换',
    '',
    '── 生成器帮你做的事 ──',
    '  · i32 与 f64 混算自动 as f64，避免类型不匹配',
    '  · 显式类型标注会校验值类型；未勾 mut 就赋值会报错',
    '  · break/continue 不在循环里、return 与返回类型不符会报错',
    '  · 非法 Rust 标识符、重复定义、游离的顶层积木会报错',
    '  · 按实际生成 fn main() / struct / impl / fn，顺序无关也照排',
    '',
    '注意：这是「普通 Rust」模式 —— 没有 f32::EPSILON 除零保护、',
    '没有 1e-4 容差比较、没有 tick 预算、没有 TODO(P2) 占位。',
    '要接回游戏：把生成的代码放进模块，在 DaySystem::tick 里调用即可。',
    '',
    '── 保存工作 ──',
    '  工作区自动存浏览器 localStorage；「导出工作区」存成 .json 可版本化，',
    '  「导入工作区」接着改。Rust 源码可复制或下载 generated.rs。',
    '',
    '扩展：blocks.js 加积木定义 + index.html 加 toolbox 项 + generators.js 加生成分支。',
    '单测：node tests/run.js（纯 Node，不需要浏览器）。'
  ].join('\n');

  var TABS = [
    { id: 'rust', label: 'Rust 源码', dl: 'generated.rs' },
    { id: 'report', label: '校验报告', dl: null },
    { id: 'help', label: '使用说明', dl: null }
  ];

  // 换过积木体系，缓存 key 必须变，否则旧的 gl_* 工作区会让 Blockly 加载失败
  var STORE = 'far-shore-rust-blocks-v2';
  var workspace = null, active = 'rust', last = null, timer = null;
  var $ = function (id) { return document.getElementById(id); };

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
      }
      Blockly.serialization.workspaces.load(state, workspace);
      workspace.addChangeListener(function () { schedule(); });

      bindUI();
      refresh();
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

    $('btn-demo').onclick = function () { load(DEMO_STATE); };
    $('btn-clear').onclick = function () {
      if (confirm('清空工作区？可用「载入示例」恢复。')) {
        load({ blocks: { languageVersion: 0, blocks: [] }, variables: [] });
      }
    };
    $('btn-export').onclick = doExport;
    $('btn-import').onclick = function () { $('file-input').click(); };
    $('file-input').onchange = doImport;
    $('btn-copy').onclick = function () {
      copyText(currentText());
      setStatus('已复制当前面板内容', false);
    };
    $('btn-download').onclick = doDownload;
    updateTabs();
  }

  function load(state) {
    workspace.clear();
    Blockly.serialization.workspaces.load(state, workspace);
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
    render();
    var r = last.report, c = r.counts;
    setStatus(
      'main ' + c.mains + ' · fn ' + c.fns + ' · struct ' + c.structs +
      ' · impl ' + c.impls + ' · 方法 ' + c.methods +
      '   |   语句 ' + c.statements + ' · 值 ' + c.values +
      '   |   ' + (r.ok ? '校验通过，可用 rustc 编译' : r.errors.length + ' 个错误') +
      ' · ' + r.warnings.length + ' 个提示',
      !r.ok
    );
  }

  function currentText() {
    if (!last) return '';
    if (active === 'report') return reportText(last.report);
    if (active === 'help') return HELP;
    return last.rust;
  }
  function render() {
    if (!last) return;
    $('preview').textContent = currentText() || '（空）';
    var t = TABS.filter(function (x) { return x.id === active; })[0] || TABS[0];
    $('tab-label').textContent = t.label;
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
    out.push(r.ok ? '[PASS] 校验通过 —— 生成的是普通 Rust，可直接 rustc 编译' :
      '[FAIL] 校验未通过 —— 请先修下面的错误');
    out.push('顶层：main ' + r.counts.mains + ' · fn ' + r.counts.fns +
      ' · struct ' + r.counts.structs + ' · impl ' + r.counts.impls +
      ' · 方法 ' + r.counts.methods);
    out.push('积木：语句 ' + r.counts.statements + ' · 值 ' + r.counts.values);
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
        load(state);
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
  var API = { DEMO_STATE: DEMO_STATE, HELP: HELP, STORE: STORE };
  if (typeof window !== 'undefined') window.FSStudio = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})();
