/*!
 * tests/test_compile.js — 编译服务端到端测试
 *   node tests/test_compile.js
 *
 * 自己 spawn `python serve.py <port> --no-browser`，测完自己关掉，不留后台进程。
 * 覆盖：健康检查 / 静态页面 / 正常编译并运行 / 故意写错的编译失败 / CORS 预检。
 */
'use strict';

const { spawn } = require('child_process');
const path = require('path');
const assert = require('assert');
const G = require('../generators.js');
const A = require('../app.js');

const ROOT = path.resolve(__dirname, '..');
const PORT = 8799;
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

async function main() {
  console.log('== FarShore-tool · 编译服务端到端 ==');
  const child = spawn(PY, ['serve.py', String(PORT), '--no-browser'], {
    cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe']
  });
  let serverErr = '';
  child.stderr.on('data', function (d) { serverErr += d.toString(); });
  child.stdout.on('data', function () { /* 启动信息不需要 */ });

  try {
    await waitHealth();

    await t('GET /api/health 报告 rustc 版本', async function () {
      const j = await (await fetch(BASE + '/api/health')).json();
      assert.strictEqual(j.ok, true);
      assert.strictEqual(j.rustcFound, true, '未找到 rustc：' + serverErr);
      assert.ok(/rustc\s+\d/.test(j.rustc), 'rustc 版本为空：' + JSON.stringify(j));
      assert.strictEqual(j.port, PORT);
    });

    await t('GET / 返回页面，且含「编译」按钮', async function () {
      const r = await fetch(BASE + '/');
      assert.strictEqual(r.status, 200);
      const html = await r.text();
      assert.ok(html.includes('id="btn-compile"'));
      assert.ok(html.includes('FarShore-tool'));
    });

    await t('GET /blocks.js 能拿到中文积木定义', async function () {
      const r = await fetch(BASE + '/blocks.js');
      assert.strictEqual(r.status, 200);
      const js = await r.text();
      assert.ok(js.includes('定义函数'));
      assert.ok(js.includes('主程序'));
    });

    await t('POST /api/compile 编译示例并运行成功', async function () {
      const code = G.generate(A.DEMO_STATE).rust;
      const j = await (await fetch(BASE + '/api/compile', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code: code, run: true })
      })).json();
      assert.strictEqual(j.ok, true, JSON.stringify(j));
      assert.strictEqual(j.compile.ok, true);
      assert.strictEqual(j.compile.stderr.trim(), '', '不应有 rustc 警告');
      assert.strictEqual(j.run.ok, true);
      assert.ok(j.run.stdout.includes('模拟结果=4.5'), '程序输出：' + j.run.stdout);
      assert.ok(j.run.stdout.includes('列表长度=3'));
    });

    await t('POST /api/compile 编译错误时返回 rustc 报错，且不运行', async function () {
      const j = await (await fetch(BASE + '/api/compile', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code: 'fn main() { let x: i32 = "oops"; }', run: true })
      })).json();
      assert.strictEqual(j.ok, false);
      assert.strictEqual(j.compile.ok, false);
      assert.ok(j.compile.stderr.length > 0, '应带回 rustc 的 stderr');
      assert.ok(/error/i.test(j.compile.stderr));
      assert.strictEqual(j.run, null);
    });

    await t('run:false 时只编译不运行', async function () {
      const j = await (await fetch(BASE + '/api/compile', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code: 'fn main() { println!("hi"); }', run: false })
      })).json();
      assert.strictEqual(j.ok, true);
      assert.strictEqual(j.compile.ok, true);
      assert.strictEqual(j.run, null);
    });

    await t('OPTIONS 预检：file:// 放行、外站来源被拒绝', async function () {
      const pre = function (origin) {
        return fetch(BASE + '/api/compile', {
          method: 'OPTIONS', headers: {
            'Origin': origin,
            'Access-Control-Request-Method': 'POST',
            'Access-Control-Request-Headers': 'content-type'
          }
        });
      };
      const r = await pre('null');
      assert.strictEqual(r.status, 204);
      // 新增了读本机磁盘项目的接口，CORS 已从 * 收紧为仅本机来源 + file://
      assert.strictEqual(r.headers.get('access-control-allow-origin'), 'null');
      const local = await pre('http://127.0.0.1:' + PORT);
      assert.strictEqual(local.headers.get('access-control-allow-origin'),
        'http://127.0.0.1:' + PORT);
      const evil = await pre('https://evil.example.com');
      assert.strictEqual(evil.headers.get('access-control-allow-origin'), null,
        '外站来源不应拿到 Allow-Origin');
    });

    await t('目录穿越被拒绝', async function () {
      const r = await fetch(BASE + '/../../Windows/win.ini');
      assert.ok(r.status === 403 || r.status === 404, 'status=' + r.status);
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
