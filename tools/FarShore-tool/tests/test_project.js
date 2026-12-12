/*!
 * tests/test_project.js — 项目编译服务端到端测试
 *   node tests/test_project.js
 *
 * 自己 spawn `python serve.py <port> --no-browser`，测完自己关掉，不留后台进程。
 * 覆盖：health 里的 cargo / rustc 多文件 / Cargo 项目 / 指定入口 / 自动挑入口 /
 *       编译错误 / 只编译不运行 / 路径穿越 / 绝对路径 / 数量与大小上限 / 空项目。
 */
'use strict';

const { spawn } = require('child_process');
const path = require('path');
const assert = require('assert');

const ROOT = path.resolve(__dirname, '..');
const PORT = 8801;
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

function project(files, entry, run) {
  return fetch(BASE + '/api/compile-project', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      files: files,
      entry: entry || '',
      run: run === undefined ? true : run
    })
  }).then(function (r) { return r.json(); });
}
function f(p, content) { return { path: p, content: content }; }

async function main() {
  console.log('== FarShore-tool · 项目编译端到端 ==');
  const child = spawn(PY, ['serve.py', String(PORT), '--no-browser'], {
    cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe']
  });
  let serverErr = '';
  child.stderr.on('data', function (d) { serverErr += d.toString(); });
  child.stdout.on('data', function () { /* 启动信息不需要 */ });

  try {
    await waitHealth();

    await t('GET /api/health 同时报告 rustc 与 cargo', async function () {
      const j = await (await fetch(BASE + '/api/health')).json();
      assert.strictEqual(j.ok, true);
      assert.strictEqual(j.rustcFound, true, '未找到 rustc：' + serverErr);
      assert.strictEqual(j.cargoFound, true, '未找到 cargo：' + serverErr);
      assert.ok(/rustc\s+\d/.test(j.rustc));
      assert.ok(/cargo\s+\d/.test(j.cargo));
    });

    await t('GET / 顶栏含「打开项目」「浏览文件夹」「打开 .rs」「编译项目」', async function () {
      const html = await (await fetch(BASE + '/')).text();
      assert.ok(html.includes('id="btn-open-rs"'));
      assert.ok(html.includes('id="btn-open-project"'));
      assert.ok(html.includes('id="btn-open-disk-project"'));
      assert.ok(html.includes('id="btn-compile-project"'));
      assert.ok(html.includes('id="project-pane"'));
      assert.ok(html.includes('id="dlg-open"'));
    });

    await t('rustc 多文件项目：mod 自动带上 helper.rs 并运行成功', async function () {
      const j = await project([
        f('main.rs', 'mod helper;\nfn main(){ println!("多文件={}", helper::twice(3)); }'),
        f('helper.rs', 'pub fn twice(x:i32)->i32 { x*2 }')
      ]);
      assert.strictEqual(j.ok, true, JSON.stringify(j));
      assert.strictEqual(j.mode, 'rustc');
      assert.strictEqual(j.entry, 'main.rs');
      assert.ok(j.command.includes('main.rs'));
      assert.strictEqual(j.compile.ok, true);
      assert.strictEqual(j.compile.stderr.trim(), '');
      assert.strictEqual(j.run.ok, true);
      assert.ok(j.run.stdout.includes('多文件=6'), '程序输出：' + j.run.stdout);
    });

    await t('Cargo 项目：cargo build + 运行成功', async function () {
      const j = await project([
        f('Cargo.toml', '[package]\nname="fs_probe"\nversion="0.1.0"\nedition="2021"\n'),
        f('src/main.rs', 'fn main(){ println!("cargo-ok"); }')
      ]);
      assert.strictEqual(j.ok, true, JSON.stringify(j));
      assert.strictEqual(j.mode, 'cargo');
      assert.ok(j.command.startsWith('cargo build'));
      assert.ok(j.cargo && /cargo\s+\d/.test(j.cargo));
      assert.strictEqual(j.compile.ok, true);
      assert.strictEqual(j.run.ok, true);
      assert.ok(j.run.stdout.includes('cargo-ok'), '程序输出：' + j.run.stdout);
    });

    await t('带目录前缀的 Cargo 项目（打开文件夹场景）也能编译', async function () {
      const j = await project([
        f('mygame/Cargo.toml', '[package]\nname="fs_probe2"\nversion="0.1.0"\nedition="2021"\n'),
        f('mygame/src/main.rs', 'fn main(){ println!("prefix-ok"); }')
      ], '', false);
      assert.strictEqual(j.ok, true, JSON.stringify(j));
      assert.strictEqual(j.mode, 'cargo');
      assert.strictEqual(j.run, null);
    });

    await t('指定 entry 生效：多个 .rs 时按指定入口编译', async function () {
      const j = await project([
        f('a.rs', 'fn main(){ println!("wrong"); }'),
        f('b.rs', 'mod util;\nfn main(){ println!("right={}", util::v()); }'),
        f('util.rs', 'pub fn v()->i32 { 7 }')
      ], 'b.rs');
      assert.strictEqual(j.ok, true, JSON.stringify(j));
      assert.strictEqual(j.entry, 'b.rs');
      assert.ok(j.run.stdout.includes('right=7'), '程序输出：' + j.run.stdout);
    });

    await t('未指定 entry 时自动挑最浅的 main.rs', async function () {
      const j = await project([
        f('src/extra.rs', 'pub fn unused() {}'),
        f('src/main.rs', 'fn main(){ println!("auto-pick"); }')
      ], '', false);
      assert.strictEqual(j.ok, true, JSON.stringify(j));
      assert.strictEqual(j.entry, 'src/main.rs');
    });

    await t('编译错误时返回 rustc stderr 且不运行', async function () {
      const j = await project([
        f('main.rs', 'fn main(){ let x: i32 = "oops"; }')
      ]);
      assert.strictEqual(j.ok, false);
      assert.strictEqual(j.compile.ok, false);
      assert.ok(/error/i.test(j.compile.stderr));
      assert.strictEqual(j.run, null);
    });

    await t('run:false 时项目只编译不运行', async function () {
      const j = await project([
        f('main.rs', 'fn main(){ println!("hi"); }')
      ], '', false);
      assert.strictEqual(j.ok, true);
      assert.strictEqual(j.compile.ok, true);
      assert.strictEqual(j.run, null);
    });

    await t('路径穿越 ../evil.rs 被拒绝', async function () {
      const j = await project([f('../evil.rs', 'fn main(){}')]);
      assert.strictEqual(j.ok, false);
      assert.ok(/非法文件路径/.test(j.error || ''), JSON.stringify(j));
    });

    await t('绝对路径与盘符路径被拒绝', async function () {
      const a = await project([f('/etc/passwd.rs', 'fn main(){}')]);
      assert.strictEqual(a.ok, false);
      const b = await project([f('C:/Windows/evil.rs', 'fn main(){}')]);
      assert.strictEqual(b.ok, false);
    });

    await t('文件数超过上限被拒绝', async function () {
      const files = [];
      for (let i = 0; i < 65; i++) files.push(f('f' + i + '.rs', '// x\n'));
      const j = await project(files, '', false);
      assert.strictEqual(j.ok, false);
      assert.ok(/超过/.test(j.error || ''), JSON.stringify(j));
    });

    await t('单文件过大被拒绝', async function () {
      const j = await project([f('main.rs', '// ' + 'x'.repeat(210000))], '', false);
      assert.strictEqual(j.ok, false);
      assert.ok(/超过/.test(j.error || ''), JSON.stringify(j));
    });

    await t('files 为空 / 不是数组时给出明确提示', async function () {
      const a = await project([], '', false);
      assert.strictEqual(a.ok, false);
      assert.ok(/没有文件/.test(a.error || ''), JSON.stringify(a));
      const b = await fetch(BASE + '/api/compile-project', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ files: 'oops' })
      }).then(function (r) { return r.json(); });
      assert.strictEqual(b.ok, false);
    });

    await t('项目里只有 Cargo.toml 没有 .rs 时明确报错', async function () {
      const j = await project([
        f('Cargo.toml', '[package]\nname="nomain"\nversion="0.1.0"\nedition="2021"\n')
      ], '', false);
      assert.strictEqual(j.ok, false, JSON.stringify(j));
    });

    await t('未知 POST 接口仍返回 404', async function () {
      const r = await fetch(BASE + '/api/nope', { method: 'POST', body: '{}' });
      assert.strictEqual(r.status, 404);
    });
  } finally {
    child.kill();
  }

  console.log('  ----  ' + pass + '/' + (pass + fail) + ' 通过');
  process.exit(fail ? 1 : 0);
}

main().catch(function (e) {
  console.error('  FATAL  ' + (e && e.stack || e));
  process.exit(1);
});
