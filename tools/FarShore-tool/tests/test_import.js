/*!
 * tests/test_import.js — Rust → 积木反向导入器测试
 *   node tests/test_import.js
 *
 * 纯 Node，不需要浏览器，也不需要起服务。
 * 覆盖：工作区 JSON 识别 / 生成器往返保真 / 原样 Rust 积木 /
 *       函数签名括号配对 / 真实 v5.7 demo 项目还原后 cargo build 通过。
 */
'use strict';

const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const cp = require('child_process');

const G = require('../generators.js');
const A = require('../app.js');
const BLOCKS = require('../blocks.js');
const I = require('../importer.js');

let pass = 0, fail = 0;
function t(name, fn) {
  try { fn(); pass++; console.log('  PASS  ' + name); }
  catch (e) { fail++; console.log('  FAIL  ' + name + ' -> ' + e.message); }
}
function norm(s) { return String(s || '').replace(/\s+/g, ''); }
function body(rust) {
  return rust.split('\n').filter(function (l) {
    const x = l.trim();
    return x && !/^\/\/ ={10,}|^\/\/ FarShore-tool|^\/\/ 仅用标准库|^\/\/ 编译：|^\/\/ 运行：|^#!\[allow\(/.test(x);
  }).join('\n');
}

console.log('== FarShore-tool · Rust → 积木反向导入 ==');

t('isWorkspaceJson 只认真正的 Blockly 工作区 JSON', function () {
  assert.strictEqual(I.isWorkspaceJson(JSON.stringify(A.DEMO_STATE)), true);
  assert.strictEqual(I.isWorkspaceJson('{"blocks":{"blocks":[]}}'), true);
  assert.strictEqual(I.isWorkspaceJson('{"hello":1}'), false);
  assert.strictEqual(I.isWorkspaceJson('fn main() {}'), false);
});

t('内置示例：生成器 → 导入器 → 生成器，源码逐字一致', function () {
  const a = G.generate(A.DEMO_STATE);
  const imp = I.rustToState(a.rust);
  const b = G.generate(imp.state);
  assert.strictEqual(a.rust, b.rust);
  assert.strictEqual(b.report.ok, true, JSON.stringify(b.report.errors));
  assert.ok(imp.stats.items >= 4, '顶层项太少：' + JSON.stringify(imp.stats));
  assert.ok(imp.stats.statements >= 16, '语句太少：' + JSON.stringify(imp.stats));
});

t('导入后的积木类型都是已注册的类型', function () {
  const known = {};
  BLOCKS.DEFS.forEach(function (d) { known[d.type] = 1; });
  const imp = I.rustToState(G.generate(A.DEMO_STATE).rust);
  function walk(n) {
    if (!n) return;
    assert.ok(known[n.type], '未注册的积木类型：' + n.type);
    Object.keys(n.inputs || {}).forEach(function (k) {
      const v = n.inputs[k]; walk(v.block || v.shadow);
    });
    walk(n.next && n.next.block);
  }
  imp.state.blocks.blocks.forEach(walk);
});

t('工具箱里是带中文标签的代码积木，不再有「原样 Rust」积木', function () {
  const types = BLOCKS.DEFS.map(function (d) { return d.type; });
  ['rs_code_value', 'rs_code_stmt', 'rs_code_item'].forEach(function (x) {
    assert.ok(types.includes(x), '缺少 ' + x);
  });
  const html = fs.readFileSync(path.resolve(__dirname, '..', 'index.html'), 'utf8');
  ['rs_code_value', 'rs_code_stmt', 'rs_code_item'].forEach(function (x) {
    assert.ok(html.indexOf('<block type="' + x + '">') >= 0, '工具箱没放 ' + x);
  });
  assert.ok(!/<block type="rs_item_raw">/.test(html), '工具箱还留着「原样顶层 Rust 代码」');
  assert.ok(!/<block type="rs_stmt_raw">/.test(html), '工具箱还留着「原样 Rust 语句」');
  assert.ok(html.indexOf('importer.js') >= 0, 'index.html 没加载 importer.js');
});

t('导入真实项目后不产出任何「原样 Rust」积木，只有带中文标签的代码积木', function () {
  const dir = path.resolve(__dirname, '..', '..', 'far-shore-v57-demo', 'src');
  if (!fs.existsSync(dir)) return;
  const found = {};
  fs.readdirSync(dir).filter(function (f) { return f.endsWith('.rs'); }).forEach(function (f) {
    const tops = I.rustToState(fs.readFileSync(path.join(dir, f), 'utf8')).state.blocks.blocks;
    function walk(n) {
      if (!n) return;
      found[n.type] = (found[n.type] || 0) + 1;
      Object.keys(n.inputs || {}).forEach(function (k) {
        walk(n.inputs[k].block || n.inputs[k].shadow);
      });
      walk(n.next && n.next.block);
    }
    tops.forEach(walk);
  });
  ['rs_raw', 'rs_stmt_raw', 'rs_item_raw'].forEach(function (bad) {
    assert.ok(!found[bad], '还有 ' + bad + '：' + found[bad]);
  });
  assert.ok(found.rs_code_value > 0 && found.rs_code_stmt > 0 && found.rs_code_item > 0,
    '代码积木没生成：' + JSON.stringify(found));
  const imp = I.rustToState(fs.readFileSync(path.join(dir, 'main.rs'), 'utf8'));
  const labels = [];
  imp.state.blocks.blocks.forEach(function (b) {
    (function w(n) {
      if (!n) return;
      if (/^rs_code_/.test(n.type)) labels.push((n.fields || {}).LABEL);
      Object.keys(n.inputs || {}).forEach(function (k) { w(n.inputs[k].block || n.inputs[k].shadow); });
      w(n.next && n.next.block);
    })(b);
  });
  assert.ok(labels.every(function (l) { return !!l && !/原样/.test(l); }),
    '代码积木缺少中文标签：' + JSON.stringify(labels.slice(0, 8)));
});

const HARD = [
  'use std::collections::{BTreeMap, BTreeSet};',
  'const SEED: u64 = 20261206;',
  'pub fn pick(w: &World, key: &str, choices: &[&\'static str]) -> &\'static str {',
  '    let i = (hash64(w.seed, w.day, id64(key), 0) as usize) % choices.len();',
  '    choices[i]',
  '}',
  'fn run_demo(dir: &Path) -> (World, usize, usize) {',
  '    let w = build_world(SEED, dir);',
  '    (w, 1, 2)',
  '}',
  '#[derive(Clone, Debug)]',
  'pub struct Robot { pub x: f64, pub y: f64 }',
  'impl Robot {',
  '    pub fn reset(&mut self) { self.x = 0.0; }',
  '}',
  'fn main() {',
  '    println!("{}", "打开项目不丢代码");',
  '}'
].join('\n');

t('复杂真实 Rust 的每一个顶层片段都原样保住', function () {
  const imp = I.rustToState(HARD);
  const g = G.generate(imp.state);
  assert.strictEqual(g.report.ok, true, JSON.stringify(g.report.errors));
  // 尾表达式 (w, 1, 2) 会被等价改写成 return (w, 1, 2);，比较时忽略这个改写
  const canon = function (s) {
    return norm(String(s)
      .replace(/\breturn\s+([\s\S]*?);(?=\s*\})/g, '$1')
      .replace(/\breturn\s+/g, '')
      .replace(/;(?=\s*\})/g, ''));
  };
  const flat = canon(body(g.rust));
  I.splitTop(HARD).forEach(function (seg) {
    assert.ok(flat.includes(canon(seg)), '丢掉了：' + seg.slice(0, 90));
  });
});

t('往返保真闸门不会给 usize / 索引 / 元组返回类型乱加 as f64', function () {
  const imp = I.rustToState(HARD);
  const g = G.generate(imp.state);
  assert.ok(g.rust.includes('fn run_demo(dir: &Path) -> (World, usize, usize)'));
  assert.ok(!g.rust.includes('as f64) % choices'), '别把 usize 取模改成 f64');
  assert.ok(g.rust.includes('pub fn reset(&mut self)'), 'pub fn 不能退化成 fn');
  assert.ok(g.rust.includes('#[derive(Clone, Debug)]'), '属性不能丢');
});

t('复杂返回类型拆成 rs_fn 并动态扩展下拉，括号配对不会吞参数', function () {
  const src = 'fn f() -> (World, usize, usize) { (World::new(), 1, 2) }\nfn main() {}';
  const imp = I.rustToState(src);
  const fn = imp.state.blocks.blocks.find(function (b) { return b.type === 'rs_fn'; });
  assert.ok(fn, '复杂返回类型应拆成 rs_fn，而不是整段文本框');
  assert.strictEqual(fn.fields.RET, '(World, usize, usize)');
  assert.ok(BLOCKS.RET_OPTIONS.some(function (o) { return o[1] === '(World, usize, usize)'; }),
    '下拉选项没有动态补上该返回类型');
  const g = G.generate(imp.state);
  assert.ok(g.rust.includes('fn f() -> (World, usize, usize) {'));
  assert.strictEqual(g.report.ok, true, JSON.stringify(g.report.errors));
});

t('下拉没预置的参数类型拆成 rs_param，不会被改成 f64', function () {
  const src = 'fn f(dir: &Path, n: usize) -> usize { n }\nfn main() {}';
  const imp = I.rustToState(src);
  const fn = imp.state.blocks.blocks.find(function (b) { return b.type === 'rs_fn'; });
  assert.ok(fn, '应拆成 rs_fn');
  const types = [];
  let p = fn.inputs && fn.inputs.PARAMS && fn.inputs.PARAMS.block;
  while (p) {
    if (p.type === 'rs_param') types.push(p.fields.TYPE);
    p = p.next && p.next.block;
  }
  assert.deepStrictEqual(types, ['&Path', 'usize'], '参数类型没有原样保留');
  const g = G.generate(imp.state);
  assert.ok(g.rust.includes('fn f(dir: &Path, n: usize) -> usize {'));
  assert.strictEqual(g.report.ok, true, JSON.stringify(g.report.errors));
});

t('pub / 文档注释 / 关联函数 self 不丢参数', function () {
  const src = [
    '/// 建一个新世界',
    'pub fn new_world(seed: u64) -> World {',
    '    World { seed }',
    '}',
    'impl World {',
    '    /// 关联函数没有 self',
    '    pub fn blank() -> Self { World::new(0) }',
    '    pub fn tick(&mut self) { self.day += 1; }',
    '}',
    'fn main() {}'
  ].join('\n');
  const imp = I.rustToState(src);
  const g = G.generate(imp.state);
  assert.strictEqual(g.report.ok, true, JSON.stringify(g.report.errors));
  assert.ok(g.rust.includes('/// 建一个新世界'), '文档注释丢了');
  assert.ok(g.rust.includes('pub fn new_world(seed: u64) -> World'), 'pub / 参数丢了');
  assert.ok(g.rust.includes('/// 关联函数没有 self'), 'impl 里方法注释丢了');
  assert.ok(g.rust.includes('pub fn blank() -> Self'), '关联函数被误加 &self');
  assert.ok(!g.rust.includes('fn blank(&self)'), '关联函数不该有自身参数');
  assert.ok(g.rust.includes('pub fn tick(&mut self)'), '可变自身丢了');
});

t('文件头 //! / use / mod / const 都有专门积木，不再是原样大块', function () {
  const src = [
    '//! 第一行说明',
    '//!',
    '//! 第二行说明',
    'mod engine;',
    'use std::path::{Path, PathBuf};',
    'const SEED: u64 = 20261206;',
    'fn main() { println!("{}", "ok"); }'
  ].join('\n');
  const imp = I.rustToState(src);
  const types = imp.state.blocks.blocks.map(function (b) { return b.type; });
  assert.deepStrictEqual(types.slice(0, 7),
    ['rs_doc', 'rs_doc', 'rs_doc', 'rs_mod', 'rs_use', 'rs_const', 'rs_main'],
    '文件头积木顺序不对：' + JSON.stringify(types));
  assert.ok(!types.includes('rs_item_raw'), '不该出现原样顶层代码块');
  const g = G.generate(imp.state);
  assert.strictEqual(g.report.ok, true, JSON.stringify(g.report.errors));
  assert.strictEqual(norm(body(g.rust)), norm(src), '文件头没有逐字保真');
});

/* ── 真实 v5.7 demo 项目：还原成积木后再生成，cargo build 必须通过 ── */
const DEMO = path.resolve(__dirname, '..', '..', 'far-shore-v57-demo');
if (fs.existsSync(path.join(DEMO, 'src')) && fs.existsSync(path.join(DEMO, 'Cargo.toml'))) {
  t('v5.7 demo 的 main.rs 全文件积木化：零个原样顶层代码块', function () {
    const src = fs.readFileSync(path.join(DEMO, 'src', 'main.rs'), 'utf8');
    const imp = I.rustToState(src);
    const tops = imp.state.blocks.blocks;
    const count = function (type) {
      return tops.filter(function (b) { return b.type === type; }).length;
    };
    assert.ok(count('rs_fn') >= 6, '函数积木太少：' + JSON.stringify(imp.stats));
    assert.strictEqual(count('rs_doc'), 8, '//! 说明没拆成注释积木');
    assert.strictEqual(count('rs_mod'), 5, 'mod 声明没拆成模块积木');
    assert.strictEqual(count('rs_use'), 2, 'use 声明没拆成引入积木');
    assert.strictEqual(count('rs_const'), 2, 'const 声明没拆成常量积木');
    assert.strictEqual(count('rs_item_raw'), 0,
      '还有原样顶层代码块：' + tops.filter(function (b) { return b.type === 'rs_item_raw'; })
        .map(function (b) { return (b.fields.CODE || '').slice(0, 80); }).join(' | '));
    const g = G.generate(imp.state);
    assert.strictEqual(g.report.ok, true, JSON.stringify(g.report.errors));
    assert.ok(g.rust.indexOf('mod engine;') >= 0, 'mod 生成丢了');
    assert.ok(g.rust.indexOf('use engine::{Command, World};') >= 0, 'use 生成丢了');
    assert.ok(g.rust.indexOf('const SEED: u64 = 20261206;') >= 0, 'const 生成丢了');
    assert.ok(g.rust.indexOf('//! FAR SHORE v5.7') >= 0, '//! 说明生成丢了');
  });

  t('v5.7 demo 的 systems.rs：trait / impl Trait for X / 单元结构体都拆开', function () {
    const src = fs.readFileSync(path.join(DEMO, 'src', 'systems.rs'), 'utf8');
    const imp = I.rustToState(src);
    const tops = imp.state.blocks.blocks;
    const count = function (type) {
      return tops.filter(function (b) { return b.type === type; }).length;
    };
    assert.strictEqual(count('rs_item_raw'), 0,
      '还有原样顶层块：' + tops.filter(function (b) { return b.type === 'rs_item_raw'; })
        .map(function (b) { return (b.fields.CODE || '').slice(0, 60); }).join(' | '));
    assert.strictEqual(count('rs_trait'), 1, 'trait 没拆开');
    assert.strictEqual(count('rs_impl'), 7, 'impl Trait for X 没拆成方法积木');
    assert.strictEqual(count('rs_struct'), 7, '单元结构体没拆开');
    const impl = tops.find(function (b) { return b.type === 'rs_impl'; });
    assert.strictEqual(impl.fields.TRAIT, 'DaySystem', 'impl 的特征名没留住');
    assert.ok(G.generate(imp.state).rust.indexOf('impl DaySystem for ExplorationSystem {') >= 0,
      'impl Trait for X 生成丢了');
  });

  t('打开项目时不再自动优先旧工作区 JSON，而是重新解析 .rs', function () {
    const app = fs.readFileSync(path.resolve(__dirname, '..', 'app.js'), 'utf8');
    const m = /function pickBlocksIndex\([\s\S]*?\n  \}/.exec(app);
    assert.ok(m, '找不到 pickBlocksIndex');
    const fn = m[0];
    const firstRs = fn.indexOf('\\.rs');
    const firstJson = fn.indexOf('isWorkspaceJson');
    assert.ok(firstRs >= 0 && firstRs < firstJson,
      'pickBlocksIndex 还是先读工作区 JSON，旧工作区会盖掉新导入结果');
  });

  t('v5.7 demo 的每个 .rs 都能还原且生成器无错误', function () {
    const dir = path.join(DEMO, 'src');
    const names = fs.readdirSync(dir).filter(function (f) { return f.endsWith('.rs'); });
    assert.ok(names.length >= 5, '项目文件太少');
    names.forEach(function (f) {
      const src = fs.readFileSync(path.join(dir, f), 'utf8');
      const imp = I.rustToState(src);
      const g = G.generate(imp.state);
      assert.strictEqual(g.report.ok, true, f + '：' + JSON.stringify(g.report.errors));
      assert.ok(imp.stats.items > 0, f + '：没解析出顶层项');
    });
  });

  t('v5.7 demo 全项目：Rust → 积木 → Rust 后 cargo build 仍通过', function () {
    const out = fs.mkdtempSync(path.join(os.tmpdir(), 'farshore-import-'));
    try {
      fs.mkdirSync(path.join(out, 'src'));
      const dir = path.join(DEMO, 'src');
      fs.readdirSync(dir).filter(function (f) { return f.endsWith('.rs'); }).forEach(function (f) {
        const src = fs.readFileSync(path.join(dir, f), 'utf8');
        const rust = G.generate(I.rustToState(src).state).rust;
        fs.writeFileSync(path.join(out, 'src', f), rust);
      });
      fs.copyFileSync(path.join(DEMO, 'Cargo.toml'), path.join(out, 'Cargo.toml'));
      const r = cp.spawnSync('cargo',
        ['build', '--quiet', '--manifest-path', path.join(out, 'Cargo.toml')],
        { encoding: 'utf8', cwd: out,
          env: Object.assign({}, process.env, { CARGO_MANIFEST_DIR: out }) });
      assert.strictEqual(r.status, 0,
        '还原后编译失败：' + ((r.stderr || '') + (r.stdout || '')).split('\n')
          .filter(function (l) { return /^error/.test(l); }).slice(0, 5).join(' | '));
    } finally {
      fs.rmSync(out, { recursive: true, force: true });
    }
  });
} else {
  console.log('  SKIP  v5.7 demo 项目不在同级目录，跳过真实项目编译');
}

console.log('  ----  ' + pass + '/' + (pass + fail) + ' 通过');
process.exit(fail ? 1 : 0);
