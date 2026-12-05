/*!
 * app.js — 装配层：积木 → Rust 源码预览 → 复制 / 下载 / 存工作区。
 * 纯静态，双击 index.html 即可用；不连任何服务，不读写游戏 data/ 目录。
 */
(function () {
  'use strict';

  /* 内置示例：打开就能看到一份「灌溉系统 + 机器人巡检 + 自检项」的 Rust 输出。 */
  var DEMO_STATE = {
    blocks: {
      languageVersion: 0,
      blocks: [
        {
          type: 'gl_system', id: 'demo_1', x: 24, y: 24,
          fields: { NAME: 'irrigation', PRIORITY: 40 },
          inputs: {
            DO: {
              block: {
                type: 'gl_if', id: 'demo_2',
                inputs: {
                  COND: {
                    block: {
                      type: 'gl_compare', id: 'demo_3', fields: { OP: 'LT' },
                      inputs: {
                        A: { block: { type: 'gl_var', id: 'demo_4', fields: { KEY: 'weather_coeff' } } },
                        B: { block: { type: 'gl_number', id: 'demo_5', fields: { NUM: 0.5 } } }
                      }
                    }
                  },
                  DO: {
                    block: {
                      type: 'gl_set_var', id: 'demo_6', fields: { KEY: 'irrigation_on', MODE: 'set' },
                      inputs: { VALUE: { block: { type: 'gl_number', id: 'demo_7', fields: { NUM: 1 } } } },
                      next: {
                        block: {
                          type: 'gl_produce', id: 'demo_8', fields: { RECIPE: 'auto_charcoal', TIMES: 1 },
                          next: {
                            block: { type: 'gl_log', id: 'demo_9', fields: { MSG: '阴雨，启动灌溉与补料' } }
                          }
                        }
                      }
                    }
                  },
                  ELSE: {
                    block: {
                      type: 'gl_set_var', id: 'demo_10', fields: { KEY: 'roll', MODE: 'set' },
                      inputs: {
                        VALUE: {
                          block: { type: 'gl_hash', id: 'demo_11', fields: { TAG: 'weather', N: 100 } }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        },
        {
          type: 'gl_program', id: 'demo_12', x: 24, y: 420,
          fields: { NAME: 'greenhouse_round', BUDGET: 64 },
          inputs: {
            DO: {
              block: {
                type: 'gl_repeat', id: 'demo_13', fields: { N: 3 },
                inputs: {
                  DO: {
                    block: {
                      type: 'gl_robot', id: 'demo_14',
                      fields: { OP: 'move_to', TARGET: 'greenhouse', ARG: '' }
                    }
                  }
                },
                next: { block: { type: 'gl_log', id: 'demo_15', fields: { MSG: '巡检完成' } } }
              }
            }
          }
        },
        {
          type: 'gl_check', id: 'demo_16', x: 24, y: 700,
          fields: { NAME: '灌溉变量存在' },
          inputs: {
            DO: {
              block: {
                type: 'gl_set_var', id: 'demo_17', fields: { KEY: 'probe', MODE: 'set' },
                inputs: { VALUE: { block: { type: 'gl_number', id: 'demo_18', fields: { NUM: 1 } } } }
              }
            }
          }
        }
      ]
    },
    variables: []
  };

  var HELP = [
    'FAR SHORE Logic Studio — 开发期可视化 Rust 编程器',
    '',
    '用途：把游戏逻辑（每日系统 / 机器人程序 / 自检项）用积木搭出来，',
    '生成可直接贴进 far-shore 或 framework demo 的 Rust 源码。',
    '它不是游戏内容编辑器（不编辑物品 / 配方 / 建筑），也不嵌入游戏运行时。',
    '',
    '── 三个入口积木 ──',
    '  每日系统   -> pub struct XxxSystem + impl DaySystem -> src/systems.rs',
    '  机器人程序 -> pub fn xxx(w: &mut World) -> Vec<String>  （§16 脚本骨架）',
    '  自检项     -> suite.add(name, |w| {...})            -> main.rs::run_selftest()',
    '',
    '── 生成的 Rust 对齐的真实 API ──',
    '  w.get(item) / w.var(key) / w.set_var(key, v)',
    '  w.execute(Command::Set { item, kg })',
    '  w.execute(Command::Produce { recipe, times })',
    '  hash64(w.seed, w.day, id64(tag), seq)   ← 禁 rand()',
    '  DaySystem::{id, priority, tick}',
    '',
    '── 自动护栏 ──',
    '  · 浮点 = / ≠ 自动改 1e-4 容差比较',
    '  · 除法自动加 .max(f32::EPSILON) 除零保护',
    '  · 循环自动插入 __budget 上限（10000，§16 沙箱）',
    '  · 机器人程序按 BUDGET 提前返回，休眠 tick 不会失控',
    '  · 机器人动作生成带 TODO(P2) 的可编译占位（§16 尚未实现）',
    '',
    '── 保存工作 ──',
    '  工作区自动存浏览器 localStorage；点「导出工作区」存成 .json 可版本化，',
    '  下次「导入工作区」接着改。Rust 源码可复制或直接下载 generated.rs。',
    '',
    '扩展：blocks.js 加积木定义 + index.html 加 toolbox 项 + generators.js 加生成分支。',
    '单测：node tests/run.js（纯 Node，不需要浏览器）。'
  ].join('\n');

  var TABS = [
    { id: 'rust', label: 'Rust 源码', dl: 'generated.rs' },
    { id: 'report', label: '校验报告', dl: null },
    { id: 'help', label: '使用说明', dl: null }
  ];

  var STORE = 'far-shore-logic-studio-v1';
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
        grid: { spacing: 20, length: 2, colour: '#2a313a', snap: true },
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
      var b = document.createElement('button');
      b.className = 'tab';
      b.textContent = t.label;
      b.setAttribute('data-tab', t.id);
      b.onclick = function () { active = t.id; updateTabs(); render(); };
      bar.appendChild(b);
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
    var c = last.counts, r = last.report;
    setStatus(
      '系统 ' + c.systems + ' · 程序 ' + c.programs + ' · 自检 ' + c.checks +
      ' · 语句 ' + r.counts.statements + ' · 值 ' + r.counts.values +
      '   |   ' + (r.ok ? '校验通过，可编译' : r.errors.length + ' 个错误') +
      ' · ' + r.warnings.length + ' 个提示' +
      '   |   估算操作量 ' + r.budgetUsed + '/10000',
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
    Array.prototype.forEach.call(document.querySelectorAll('.tab'), function (b) {
      b.className = 'tab' + (b.getAttribute('data-tab') === active ? ' active' : '');
    });
  }

  function reportText(r) {
    var out = [];
    out.push(r.ok ? '[PASS] 校验通过 —— 生成的代码使用真实 API，可粘进 Rust 项目' :
      '[FAIL] 校验未通过 —— 请先修下面的错误');
    out.push('入口：系统 ' + r.counts.systems + ' · 程序 ' + r.counts.programs +
      ' · 自检 ' + r.counts.checks);
    out.push('积木：语句 ' + r.counts.statements + ' · 值 ' + r.counts.values +
      ' · 估算操作量 ' + r.budgetUsed + '/10000');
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
      download('logic-studio-workspace.json', JSON.stringify(state, null, 2));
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

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else boot();

  // 供 Node / 浏览器控制台调试
  window.FSStudio = { DEMO_STATE: DEMO_STATE, HELP: HELP };
})();
