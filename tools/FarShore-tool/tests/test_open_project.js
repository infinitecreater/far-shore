/*!
 * tests/test_open_project.js — 「打开项目」接口端到端测试
 *   node tests/test_open_project.js
 *
 * 自己 spawn `python serve.py <port> --no-browser`，在系统临时目录里构造真实
 * Rust 项目（不碰用户文件），测完自己关服务、删临时目录，不留后台进程。
 *
 * 覆盖：Cargo 项目读取 / 忽略 target 与 .git / 入口推荐 / 打开→编译闭环 /
 *       rustc 多文件项目 / 路径不存在 / 路径是文件 / 空路径 / 非 Rust 目录 /
 *       文件数上限 / 超大源码跳过 / 只读不改磁盘 / 跨站调用被拒绝。
 */
'use strict';

const { spawn } = require('child_process');
const path = require('path');
const fs = require('fs');
const os = require('os');
const assert = require('assert');

const ROOT = path.resolve(__dirname, '..');
const PORT = 8802;
const BASE = 'http://127.0.0.1:' + PORT;
const PY = process.platform === 'win32' ? 'python' : 'python3';

let pass = 0, fail = 0;
function t(name, fn) {
  return Promise.resolve().then(fn).then(function () {
    pass++; console.log('  PASS  ' + name);
  }, function (e) {
    fail++; console.log('  FAIL  ' + name + ' -> ' + e.message);
  });
}
function wait(ms) { return new Promise(function (r) { setTimeout(r, ms); }); }

async function waitHealth() {
  for (let i = 0; i < 60; i++) {
    try {
      const r = await fetch(BASE + '/api/health');
      if (r.ok) return await r.json();
    } catch (e) { /* 还没起来 */ }
    await wait(200);
  }
  throw new Error('编译服务 12 秒内没启动');
}

function mkfile(p, content) {
  fs.mkdirSync(path.dirname(p), { recursive: true });
  fs.writeFileSync(p, content, 'utf8');
}
function openProject(p, origin) {
  const headers = { 'Content-Type': 'application/json' };
  if (origin) headers['Origin'] = origin;
  return fetch(BASE + '/api/open-project', {
    method: 'POST', headers: headers,
    body: JSON.stringify({ path: p })
  }).then(function (r) { return r.json(); });
}
function compile(files, entry, run) {
  return fetch(BASE + '/api/compile-project', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ files: files, entry: entry || '', run: run !== false })
  }).then(function (r) { return r.json(); });
}

async function main() {
  console.log('== FarShore-tool · 打开项目端到端 ==');
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'fs-open-e2e-'));

  const cargoProj = path.join(tmp, 'cargo-demo');
  mkfile(path.join(cargoProj, 'Cargo.toml'),
    '[package]\nname="cargo_demo"\nversion="0.1.0"\nedition="2021"\n');
  mkfile(path.join(cargoProj, 'Cargo.lock'), '# lock\n');
  mkfile(path.join(cargoProj, 'src/main.rs'),
    'mod world;\nfn main(){ println!("cargo-open={}", world::v()); }');
  mkfile(path.join(cargoProj, 'src/world.rs'), 'pub fn v()->i32 { 7 }');
  mkfile(path.join(cargoProj, 'target/debug/junk.rs'), 'fn main(){}');
  mkfile(path.join(cargoProj, '.git/evil.rs'), 'fn main(){}');
  mkfile(path.join(cargoProj, 'notes.md'), 'design doc');

  const rustcProj = path.join(tmp, 'rustc-demo');
  mkfile(path.join(rustcProj, 'main.rs'),
    'mod helper;\nfn main(){ println!("rustc-open={}", helper::v()); }');
  mkfile(path.join(rustcProj, 'helper.rs'), 'pub fn v()->i32 { 9 }');

  // 带 .blockly.json 工作区文件的项目（打开项目时用它还原左侧积木）
  const wsProj = path.join(tmp, 'ws-demo');
  mkfile(path.join(wsProj, 'main.rs'), 'fn main(){ println!("ws=1"); }');
  mkfile(path.join(wsProj, 'logic.blockly.json'),
    JSON.stringify({ blocks: { languageVersion: 0, blocks: [{ type: 'rs_main' }] }, variables: [] }));
  mkfile(path.join(wsProj, 'ordinary.json'), '{"hello":1}');

  const emptyDir = path.join(tmp, 'empty');
  fs.mkdirSync(emptyDir, { recursive: true });

  const manyDir = path.join(tmp, 'many');
  for (let i = 0; i < 61; i++) {
    mkfile(path.join(manyDir, 'f' + String(i).padStart(3, '0') + '.rs'), 'fn f(){}\n');
  }

  const bigDir = path.join(tmp, 'big');
  mkfile(path.join(bigDir, 'Cargo.toml'),
    '[package]\nname="big"\nversion="0.1.0"\nedition="2021"\n');
  mkfile(path.join(bigDir, 'huge.rs'), '// ' + 'x'.repeat(210000));

  const child = spawn(PY, ['serve.py', String(PORT), '--no-browser'], {
    cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe']
  });
  let serverErr = '';
  child.stderr.on('data', function (d) { serverErr += d.toString(); });
  child.stdout.on('data', function () { /* 启动信息不需要 */ });

  let opened = null;
  try {
    await waitHealth();

    await t('GET /api/health 正常，rustc 与 cargo 都可用', async function () {
      const j = await (await fetch(BASE + '/api/health')).json();
      assert.strictEqual(j.ok, true);
      assert.strictEqual(j.rustcFound, true, '未找到 rustc：' + serverErr);
      assert.strictEqual(j.cargoFound, true, '未找到 cargo：' + serverErr);
    });

    await t('打开 Cargo 项目：ok / 名称 / 入口 / 文件清单', async function () {
      opened = await openProject(cargoProj);
      assert.strictEqual(opened.ok, true, JSON.stringify(opened));
      assert.strictEqual(opened.name, 'cargo-demo');
      assert.strictEqual(opened.hasCargo, true);
      assert.strictEqual(opened.entry, 'src/main.rs');
      assert.strictEqual(opened.root.replace(/\\/g, '/').toLowerCase(),
        cargoProj.replace(/\\/g, '/').toLowerCase());
      assert.ok(Array.isArray(opened.files) && opened.files.length === 4,
        '应读到 4 个源码文件，实际 ' + JSON.stringify(opened.files.map(function (f) { return f.path; })));
      const paths = opened.files.map(function (f) { return f.path; }).sort();
      assert.deepStrictEqual(paths, ['Cargo.lock', 'Cargo.toml', 'src/main.rs', 'src/world.rs']);
    });

    await t('读到的是真实源码内容', async function () {
      const main = opened.files.filter(function (f) { return f.path === 'src/main.rs'; })[0];
      assert.ok(main && main.content.includes('cargo-open='), 'main.rs 内容不对');
      const world = opened.files.filter(function (f) { return f.path === 'src/world.rs'; })[0];
      assert.ok(world && world.content.includes('pub fn v'), 'world.rs 内容不对');
    });

    await t('自动跳过 target/、.git/ 与非源码文件', async function () {
      const paths = opened.files.map(function (f) { return f.path; });
      assert.ok(!paths.some(function (p) { return p.indexOf('target/') === 0; }));
      assert.ok(!paths.some(function (p) { return p.indexOf('.git/') === 0; }));
      assert.ok(!paths.some(function (p) { return p.endsWith('.md'); }));
      assert.strictEqual(opened.skipped, 0);
    });

    await t('工作区 .blockly.json 会被读入，普通 .json 被跳过', async function () {
      const j = await openProject(wsProj);
      assert.strictEqual(j.ok, true, JSON.stringify(j));
      const paths = j.files.map(function (f) { return f.path; });
      assert.ok(paths.includes('logic.blockly.json'), '没读到工作区文件：' + paths.join(','));
      assert.ok(!paths.includes('ordinary.json'), '普通 .json 不该混进项目');
      const ws = j.files.filter(function (f) { return f.path === 'logic.blockly.json'; })[0];
      assert.ok(JSON.parse(ws.content).blocks.blocks.length === 1, '工作区内容不对');
      assert.strictEqual(j.entry, 'main.rs');
    });

    await t('工作区 JSON 随项目一起提交编译时不会干扰 rustc', async function () {
      const j = await openProject(wsProj);
      const c = await compile(j.files, j.entry, true);
      assert.strictEqual(c.ok, true, JSON.stringify(c));
      assert.strictEqual(c.mode, 'rustc');
      assert.ok((c.run && c.run.stdout || '').includes('ws=1'));
    });

    await t('打开 → 编译闭环：Cargo 项目编译并运行出结果', async function () {
      const c = await compile(opened.files, opened.entry, true);
      assert.strictEqual(c.ok, true, JSON.stringify(c));
      assert.strictEqual(c.mode, 'cargo');
      assert.strictEqual(c.compile.ok, true);
      assert.ok(c.run && c.run.stdout.includes('cargo-open=7'),
        '程序输出不对：' + JSON.stringify(c.run));
    });

    await t('打开 rustc 多文件项目：无 Cargo.toml，入口自动挑 main.rs', async function () {
      const r = await openProject(rustcProj);
      assert.strictEqual(r.ok, true, JSON.stringify(r));
      assert.strictEqual(r.hasCargo, false);
      assert.strictEqual(r.entry, 'main.rs');
      assert.deepStrictEqual(r.files.map(function (f) { return f.path; }).sort(),
        ['helper.rs', 'main.rs']);
      const c = await compile(r.files, r.entry, true);
      assert.strictEqual(c.ok, true, JSON.stringify(c));
      assert.strictEqual(c.mode, 'rustc');
      assert.ok(c.run && c.run.stdout.includes('rustc-open=9'),
        '程序输出不对：' + JSON.stringify(c.run));
    });

    await t('路径不存在时给中文提示', async function () {
      const r = await openProject(path.join(tmp, 'does-not-exist'));
      assert.strictEqual(r.ok, false);
      assert.ok(/路径不存在/.test(r.error), r.error);
    });

    await t('路径指向文件时给中文提示', async function () {
      const r = await openProject(path.join(cargoProj, 'Cargo.toml'));
      assert.strictEqual(r.ok, false);
      assert.ok(/不是文件夹/.test(r.error), r.error);
    });

    await t('空路径与非字符串路径被拒绝', async function () {
      const a = await openProject('');
      assert.strictEqual(a.ok, false);
      assert.ok(/绝对路径/.test(a.error), a.error);
      const b = await fetch(BASE + '/api/open-project', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ path: 123 })
      }).then(function (r) { return r.json(); });
      assert.strictEqual(b.ok, false);
    });

    await t('不是 Rust 项目的空目录被拒绝', async function () {
      const r = await openProject(emptyDir);
      assert.strictEqual(r.ok, false);
      assert.ok(/没有 \.rs/.test(r.error), r.error);
    });

    await t('源码文件数超过 60 个上限被拒绝', async function () {
      const r = await openProject(manyDir);
      assert.strictEqual(r.ok, false);
      assert.ok(/超过 60 个上限/.test(r.error), r.error);
    });

    await t('超大源码文件被跳过且不影响其它文件', async function () {
      const r = await openProject(bigDir);
      assert.strictEqual(r.ok, true, JSON.stringify(r));
      assert.ok(r.skipped >= 1, '应记录跳过数');
      assert.deepStrictEqual(r.files.map(function (f) { return f.path; }), ['Cargo.toml']);
    });

    await t('只读：打开项目不会改动磁盘上的原文件', async function () {
      const p = path.join(cargoProj, 'src/main.rs');
      const before = fs.readFileSync(p, 'utf8');
      const countBefore = fs.readdirSync(path.join(cargoProj, 'src')).length;
      await openProject(cargoProj);
      assert.strictEqual(fs.readFileSync(p, 'utf8'), before);
      assert.strictEqual(fs.readdirSync(path.join(cargoProj, 'src')).length, countBefore);
    });

    await t('跨站来源调用「打开项目」被直接拒绝', async function () {
      const r = await openProject(cargoProj, 'https://evil.example.com');
      assert.strictEqual(r.ok, false);
      assert.ok(/拒绝跨站/.test(r.error), r.error);
      const local = await openProject(cargoProj, 'http://127.0.0.1:' + PORT);
      assert.strictEqual(local.ok, true, JSON.stringify(local));
      const file = await openProject(cargoProj, 'null');
      assert.strictEqual(file.ok, true, JSON.stringify(file));
    });

  } finally {
    child.kill();
    try { fs.rmSync(tmp, { recursive: true, force: true }); } catch (e) { /* 忽略 */ }
  }

  console.log('  ----  ' + pass + '/' + (pass + fail) + ' 通过');
  if (fail) process.exitCode = 1;
}

main().catch(function (e) {
  console.error('测试异常：', e);
  process.exitCode = 1;
});
