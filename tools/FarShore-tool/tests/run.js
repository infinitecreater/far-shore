/*!
 * Node 单测：node tests/run.js
 * 只测 generators.js（纯 JSON -> 普通 Rust），不需要浏览器，不需要 Blockly。
 * 另见 README：把生成结果直接 rustc --edition 2021 编译验证。
 */
'use strict';

const assert = require('assert');
const G = require('../generators.js');
const APP = require('../app.js');

let uid = 0;
function id() { return 't' + (++uid); }
function B(type, fields, inputs) {
  const o = { type: type, id: id() };
  if (fields) o.fields = fields;
  if (inputs) o.inputs = inputs;
  return o;
}
function V(n) { return { block: n }; }
function chain(ns) {
  for (let i = 0; i < ns.length - 1; i++) ns[i].next = { block: ns[i + 1] };
  return ns[0];
}
function st(tops) { return { blocks: { languageVersion: 0, blocks: tops }, variables: [] }; }
function nb(v) { return B('rs_number', { NUM: v }); }
function ni(v) { return B('rs_int', { NUM: v }); }
function vr(k) { return B('rs_var', { NAME: k }); }
function bo(v) { return B('rs_bool', { BOOL: v || 'TRUE' }); }
function txt(s) { return B('rs_text', { TEXT: s }); }
function cmp(op, a, b) { return B('rs_compare', { OP: op }, { A: V(a), B: V(b) }); }
function arith(op, a, b) { return B('rs_arith', { OP: op }, { A: V(a), B: V(b) }); }
function letv(name, expr, mut, type) {
  return B('rs_let', { MUT: mut === false ? 'FALSE' : 'TRUE', NAME: name, TYPE: type || 'auto' },
           { VALUE: V(expr) });
}
function main(doNode) { return B('rs_main', {}, { DO: V(doNode) }); }
function fn(name, params, ret, doNode) {
  return B('rs_fn', { NAME: name, PARAMS: params, RET: ret }, { DO: V(doNode) });
}

let pass = 0, fail = 0;
function t(name, fn) {
  try { fn(); pass++; console.log('  PASS  ' + name); }
  catch (e) { fail++; console.log('  FAIL  ' + name + ' -> ' + e.message); }
}

console.log('== FarShore-tool · 普通 Rust 生成器 ==');

/* ── 口径：普通 Rust，不带任何游戏框架痕迹 ───────────────────── */
const FRAMEWORK = ['crate::', 'World', 'Command::', 'DaySystem', 'hash64', 'id64',
                   'Suite', 'TODO(P2', 'f32::EPSILON', '1e-4', '__budget', '__ops'];

t('空工作区也生成可编译的最小 fn main()', function () {
  const g = G.generate(st([]));
  assert.ok(g.rust.includes('fn main() {}'));
  assert.strictEqual(g.report.ok, true);
  assert.ok(g.report.warnings.some(w => w.indexOf('fn main()') >= 0));
});

t('内置示例生成普通 Rust，完全没有游戏框架痕迹', function () {
  const g = G.generate(APP.DEMO_STATE);
  FRAMEWORK.forEach(function (bad) {
    assert.ok(!g.rust.includes(bad), '不应包含 ' + bad);
  });
  assert.strictEqual(g.report.ok, true, JSON.stringify(g.report.errors));
});

t('示例含 struct / impl / fn / main 四类顶层结构', function () {
  const g = G.generate(APP.DEMO_STATE);
  assert.ok(g.rust.includes('#[derive(Debug, Clone)]'));
  assert.ok(g.rust.includes('struct Robot {'));
  assert.ok(g.rust.includes('impl Robot {'));
  assert.ok(g.rust.includes('fn move_by(&mut self, dx: f64, dy: f64) {'));
  assert.ok(g.rust.includes('fn simulate(days: i32, start: f64) -> f64 {'));
  assert.ok(g.rust.includes('fn main() {'));
  assert.strictEqual(g.counts.mains, 1);
  assert.strictEqual(g.counts.fns, 1);
  assert.strictEqual(g.counts.structs, 1);
  assert.strictEqual(g.counts.impls, 1);
  assert.strictEqual(g.counts.methods, 1);
});

t('生成的是标准 == / !=，没有 1e-4 容差与 .abs()', function () {
  const g = G.generate(st([main(letv('k', cmp('EQ', nb(1), nb(2))))]));
  assert.ok(g.rust.includes('=='));
  assert.ok(!g.rust.includes('.abs()'));
  assert.ok(!g.rust.includes('1e-4'));
});

t('生成的是普通除法，没有 f32::EPSILON 保护', function () {
  const g = G.generate(st([main(letv('k', arith('DIV', nb(1), nb(0))))]));
  assert.ok(g.rust.includes(') / ('));
  assert.ok(!g.rust.includes('EPSILON'));
});

t('i32 与 f64 混算自动 as f64', function () {
  const g = G.generate(st([main(chain([
    letv('i', ni(3), false),
    letv('x', arith('MUL', nb(0.5), vr('i')))
  ]))]));
  assert.ok(g.rust.includes('((i) as f64)'), g.rust);
});

t('字符串是 String::from，打印值用 {:?}', function () {
  const g = G.generate(st([main(chain([
    letv('s', txt('hello'), false),
    B('rs_print', { LABEL: '结果' }, { VALUE: V(vr('s')) })
  ]))]));
  assert.ok(g.rust.includes('String::from("hello")'));
  assert.ok(g.rust.includes('println!("{} {:?}", "结果", s);'));
});

t('vec! / .len() / for ... in / format! / as 都是普通 Rust', function () {
  const g = G.generate(st([main(chain([
    letv('xs', B('rs_vec', { ITEMS: '1.0, 2.0, 3.0', TYPE: 'f64' }), false, 'Vec<f64>'),
    letv('n', B('rs_len', {}, { VALUE: V(vr('xs')) })),
    B('rs_for_each', { VAR: 'x' }, {
      ITER: V(vr('xs')),
      DO: V(B('rs_print', { LABEL: 'x' }, { VALUE: V(vr('x')) }))
    }),
    letv('m', B('rs_format', { FMT: 'day={} n={}', ARGS: '1i32, n' })),
    letv('c', B('rs_cast', { TO: 'i32' }, { VALUE: V(vr('n')) })),
    B('rs_print', { LABEL: '' }, { VALUE: V(vr('m')) })
  ]))]));
  assert.ok(g.rust.includes('vec![1.0, 2.0, 3.0]'));
  assert.ok(g.rust.includes('((xs).len() as f64)'));
  assert.ok(g.rust.includes('for x in xs {'));
  assert.ok(g.rust.includes('format!("day={} n={}", 1i32, n)'));
  assert.ok(g.rust.includes('((n) as i32)'));
});

t('控制流：if/else、for step、while、break、continue、return、注释、调用', function () {
  const body = chain([
    letv('total', nb(0), true),
    B('rs_for', { VAR: 'i', START: 0, END: 10, STEP: 2 }, {
      DO: V(B('rs_if', {}, {
        COND: V(cmp('EQ', vr('i'), ni(4))),
        DO: V(B('rs_continue')),
        ELSE: V(B('rs_assign', { NAME: 'total', OP: 'add' }, { VALUE: V(vr('i')) }))
      }))
    }),
    B('rs_while', {}, {
      COND: V(cmp('LT', vr('total'), nb(100))),
      DO: V(chain([
        B('rs_assign', { NAME: 'total', OP: 'add' }, { VALUE: V(nb(10)) }),
        B('rs_if', {}, { COND: V(cmp('GT', vr('total'), nb(50))), DO: V(B('rs_break')) })
      ]))
    }),
    B('rs_comment', { TEXT: '收尾' }),
    B('rs_call', { NAME: 'helper', ARGS: '' }),
    B('rs_return')
  ]);
  const g = G.generate(st([fn('helper', '', 'none', B('rs_comment', { TEXT: 'helper' })), main(body)]));
  assert.ok(g.rust.includes('(0..10).step_by(2)'));
  assert.ok(g.rust.includes('continue;'));
  assert.ok(g.rust.includes('break;'));
  assert.ok(g.rust.includes('} else {'));
  assert.ok(g.rust.includes('while '));
  assert.ok(g.rust.includes('// 收尾'));
  assert.ok(g.rust.includes('helper();'));
  assert.ok(g.rust.includes('return;'));
});

t('函数末尾已有 return 时不再补冗余的默认尾表达式', function () {
  const g = G.generate(st([
    fn('calc', 'a: f64', 'f64', B('rs_return', {}, { VALUE: V(vr('a')) })),
    main(B('rs_print', { LABEL: '' }, { VALUE: V(B('rs_call_expr', { NAME: 'calc', ARGS: '1.0' })) }))
  ]));
  assert.ok(g.rust.includes('fn calc(a: f64) -> f64 {'));
  assert.ok(g.rust.includes('return a;'));
  assert.ok(!g.rust.includes('0.0f64'), '末尾已有 return，不应再补默认尾表达式');
});

t('函数末尾没有 return 时仍补默认尾表达式，保证可编译', function () {
  const g = G.generate(st([
    fn('calc2', '', 'f64', B('rs_comment', { TEXT: 'todo' })),
    main(B('rs_comment', { TEXT: 'ok' }))
  ]));
  assert.ok(g.rust.includes('0.0f64'));
  assert.strictEqual(g.report.ok, true);
});

t('顶层 / 方法积木误放进函数体会报错', function () {
  const r = G.validate(st([
    main(chain([
      B('rs_comment', { TEXT: 'x' }),
      B('rs_method', { NAME: 'bad', RECEIVER: 'ref', EXTRA: '', RET: 'none' })
    ]))
  ]));
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('不能放进函数体') >= 0));
});

t('两个 fn main() 会报错', function () {
  const r = G.validate(st([main(B('rs_comment', { TEXT: 'a' })), main(B('rs_comment', { TEXT: 'b' }))]));
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('只能有一个') >= 0));
});

t('顶层游离语句会报错', function () {
  const r = G.validate(st([B('rs_comment', { TEXT: 'loose' })]));
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('最外层') >= 0));
});

t('非法 Rust 标识符会被拦（validate 单独调用也生效）', function () {
  const r = G.validate(st([main(letv('Bad Key', nb(1)))]));
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('变量名非法') >= 0));
  const r2 = G.validate(st([fn('1bad', '', 'none', B('rs_comment', { TEXT: 'x' }))]));
  assert.strictEqual(r2.ok, false);
  assert.ok(r2.errors.some(e => e.indexOf('函数名非法') >= 0));
});

t('break 在循环外会报错（不再是提示）', function () {
  const r = G.generate(st([main(B('rs_break'))])).report;
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('break') >= 0));
});

t('有返回值的函数里 return 不带值会报错', function () {
  const r = G.generate(st([fn('f', '', 'f64', B('rs_return'))])).report;
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('必须带一个值') >= 0));
});

t('给未勾 mut 的变量赋值会报错', function () {
  const r = G.generate(st([main(chain([
    letv('x', nb(1), false),
    B('rs_assign', { NAME: 'x', OP: 'set' }, { VALUE: V(nb(2)) })
  ]))])).report;
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('mut') >= 0));
});

t('rand() 只是提示，不再当成框架禁令拦截', function () {
  const r = G.validate(st([main(B('rs_comment', { TEXT: 'rand(3)' }))]));
  assert.strictEqual(r.ok, true);
  assert.ok(r.warnings.some(w => w.indexOf('rand()') >= 0));
});

t('重复定义同名函数会报错', function () {
  const r = G.validate(st([
    fn('f', '', 'none', B('rs_comment', { TEXT: 'a' })),
    fn('f', '', 'none', B('rs_comment', { TEXT: 'b' })),
    main(B('rs_comment', { TEXT: 'm' }))
  ]));
  assert.strictEqual(r.ok, false);
  assert.ok(r.errors.some(e => e.indexOf('重复') >= 0));
});

t('同一份工作区永远生成同一份源码', function () {
  const a = G.generate(APP.DEMO_STATE).rust;
  const b = G.generate(APP.DEMO_STATE).rust;
  assert.strictEqual(a, b);
});

t('生成的源码不含游戏框架关键字', function () {
  const g = G.generate(APP.DEMO_STATE);
  FRAMEWORK.forEach(function (bad) {
    assert.ok(!g.rust.includes(bad), '不应包含 ' + bad);
  });
});

console.log('  ----  ' + pass + '/' + (pass + fail) + ' 通过');
process.exit(fail ? 1 : 0);
