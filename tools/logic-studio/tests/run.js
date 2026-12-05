/*!
 * Node 单测：node tests/run.js
 * 只测 generators.js（纯 JSON → Rust），不需要浏览器，不需要 Blockly。
 * 另见 tools/verify-rust 流程：把生成结果塞进真实 crate 用 rustc 编译。
 */
'use strict';

const assert = require('assert');
const G = require('../generators.js');

let uid = 0;
function id() { return 't' + (++uid); }
function nb(v) { return { type: 'gl_number', id: id(), fields: { NUM: v } }; }
function st(tops) { return { blocks: { languageVersion: 0, blocks: tops }, variables: [] }; }
function sys(doNode, name, pr) {
  const b = { type: 'gl_system', id: id(), fields: { NAME: name || 'irrigation', PRIORITY: pr === undefined ? 40 : pr } };
  if (doNode) b.inputs = { DO: { block: doNode } };
  return b;
}
function prog(doNode, name, budget) {
  const b = { type: 'gl_program', id: id(), fields: { NAME: name || 'greenhouse_round', BUDGET: budget || 64 } };
  if (doNode) b.inputs = { DO: { block: doNode } };
  return b;
}
function chk(doNode, name) {
  const b = { type: 'gl_check', id: id(), fields: { NAME: name || '自检项' } };
  if (doNode) b.inputs = { DO: { block: doNode } };
  return b;
}
function setVar(key, val, mode) {
  return { type: 'gl_set_var', id: id(), fields: { KEY: key, MODE: mode || 'set' },
           inputs: { VALUE: { block: val } } };
}
function cmp(op, a, b) {
  return { type: 'gl_compare', id: id(), fields: { OP: op },
           inputs: { A: { block: a }, B: { block: b } } };
}
function arith(op, a, b) {
  return { type: 'gl_arith', id: id(), fields: { OP: op },
           inputs: { A: { block: a }, B: { block: b } } };
}
function robot() {
  return { type: 'gl_robot', id: id(), fields: { OP: 'move_to', TARGET: 'greenhouse', ARG: '' } };
}
function log(msg) { return { type: 'gl_log', id: id(), fields: { MSG: msg || 'ok' } }; }

let pass = 0, fail = 0;
function t(name, fn) {
  try { fn(); pass++; console.log('  PASS  ' + name); }
  catch (e) { fail++; console.log('  FAIL  ' + name + ' -> ' + e.message); }
}

console.log('== FAR SHORE Logic Studio · generators ==');

t('三种入口都生成，且使用 framework demo 真实 API', function () {
  const g = G.generate(st([
    sys(setVar('my_key', nb(1))),
    prog(robot()),
    chk(setVar('probe', nb(1)), '灌溉变量存在')
  ]));
  assert.ok(g.rust.includes('impl DaySystem for IrrigationSystem'));
  assert.ok(g.rust.includes('fn priority(&self) -> u32 { 40 }'));
  assert.ok(g.rust.includes('pub fn greenhouse_round(w: &mut World) -> Vec<String>'));
  assert.ok(g.rust.includes('suite.add("灌溉变量存在", |w| {'));
  assert.ok(g.rust.includes('w.set_var("my_key", 1f32);'));
  assert.ok(g.rust.includes('use crate::systems::DaySystem;'));
  assert.strictEqual(g.counts.systems, 1);
  assert.strictEqual(g.counts.programs, 1);
  assert.strictEqual(g.counts.checks, 1);
});

t('正常程序校验通过', function () {
  const r = G.validate(st([
    sys(setVar('k', nb(1))), prog(robot()), chk(setVar('p', nb(1)))
  ]));
  assert.strictEqual(r.ok, true, JSON.stringify(r.errors));
});

t('浮点 = 自动改为 1e-4 容差比较', function () {
  const g = G.generate(st([sys(setVar('k', cmp('EQ', nb(1), nb(2))))]));
  assert.ok(g.rust.includes('1e-4f32'));
  assert.ok(g.rust.includes('.abs()'));
});

t('除法自动加 f32::EPSILON 除零保护', function () {
  const g = G.generate(st([sys(setVar('k', arith('DIV', nb(1), nb(0))))]));
  assert.ok(g.rust.includes('f32::EPSILON'));
});

t('随机走 hash64(seed,day,id64,seq)，源码里没有 rand()', function () {
  const g = G.generate(st([sys(setVar('roll', {
    type: 'gl_hash', id: id(), fields: { TAG: 'weather', N: 100 }
  }))]));
  assert.ok(g.rust.includes('hash64(w.seed, w.day, id64("weather"), 0) % 100u64'));
  assert.ok(g.rust.includes('hash64, id64'));
  assert.ok(!g.rust.includes('rand('));
});

t('文本字段里出现 rand() 会被拦截（§22.2）', function () {
  const r = G.validate(st([sys(log('rand(3)'))]));
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('rand()') >= 0));
});

t('while 循环自动插入 10000 次预算上限', function () {
  const g = G.generate(st([sys({
    type: 'gl_while', id: id(),
    inputs: {
      COND: { block: cmp('LT', nb(0), nb(3)) },
      DO: { block: log('tick') }
    }
  })]));
  assert.ok(g.rust.includes('gl_budget_1'));
  assert.ok(g.rust.includes('10000'));
  assert.ok(g.rust.includes('gl_budget_1 -= 1;'));
});

t('机器人程序生成带 TODO(P2) 的可编译占位', function () {
  const g = G.generate(st([prog(robot())]));
  assert.ok(g.rust.includes('TODO(P2 §16)'));
  assert.ok(g.rust.includes('robot move_to -> greenhouse'));
  assert.ok(g.rust.includes('__ops +='));
});

t('空的表达式输入会警告并按 0.0 处理', function () {
  const s = st([sys({ type: 'gl_set_var', id: id(),
    fields: { KEY: 'k', MODE: 'set' }, inputs: { VALUE: {} } })]);
  const g = G.generate(s);
  assert.ok(g.rust.includes('0f32'));
  assert.ok(g.report.warnings.some(w => w.indexOf('VALUE') >= 0));
});

t('非法变量 key 会被拦截', function () {
  const r = G.validate(st([sys(setVar('Bad Key', nb(1)))]));
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('变量 key') >= 0));
});

t('没有入口积木 / 游离语句会被提示', function () {
  const r = G.validate(st([log('loose')]));
  assert.ok(r.errors.some(e => e.indexOf('入口') >= 0));
  assert.ok(r.warnings.some(w => w.indexOf('游离') >= 0));
});

t('循环外的 break 会被提示', function () {
  const r = G.generate(st([sys({ type: 'gl_break', id: id() })])).report;
  assert.ok(r.warnings.some(w => w.indexOf('跳出循环') >= 0));
});

t('生成的源码不含系统时间 / IO / println', function () {
  const g = G.generate(st([
    sys(setVar('k', nb(1))), prog(robot()), chk(setVar('p', nb(1)))
  ]));
  ['SystemTime', 'Instant::', 'std::fs', 'println!', 'rand('].forEach(function (bad) {
    assert.ok(!g.rust.includes(bad), '不应包含 ' + bad);
  });
});

t('按实际引用生成 use 行，不产生未使用 import', function () {
  const g = G.generate(st([chk(log('x'), '只写日志')]));
  assert.ok(g.rust.includes('use crate::engine::{World};'));
  assert.ok(!g.rust.includes('use crate::engine::{hash64'));
  assert.ok(!g.rust.includes('use crate::systems::DaySystem;'));
});

console.log('  ----  ' + pass + '/' + (pass + fail) + ' 通过');
process.exit(fail ? 1 : 0);
