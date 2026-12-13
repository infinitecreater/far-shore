'use strict';
/* tests/test_rust_source.js — 「Rust 源码可随意手改」状态机单测（纯 Node，不需要浏览器） */
const assert = require('assert');
const A = require('../app.js');

let pass = 0, fail = 0;
function t(name, fn) {
  try { fn(); pass++; console.log('  ok   ' + name); }
  catch (e) { fail++; console.log('  FAIL ' + name + ' -> ' + e.message); }
}

t('初始为「由积木生成」状态，无手改覆盖', function () {
  A.rustRestore();
  assert.strictEqual(A.rustIsEdited(), false);
});

t('Node 下未加载工作区时，源码为空串', function () {
  assert.strictEqual(A.rustSource(), '');
});

t('rustSetSource 进入手改状态并原样返回源码', function () {
  const src = 'fn main() {\n    println!("随便写");\n}\n';
  A.rustSetSource(src);
  assert.strictEqual(A.rustIsEdited(), true);
  assert.strictEqual(A.rustSource(), src);
});

t('手改源码不做任何美化 / 格式化 / 语法改写', function () {
  const src = 'fn main(){let mut x=1;   x+=2;println!("{}",x);}  // 中文注释 🦀\r\n';
  A.rustSetSource(src);
  assert.strictEqual(A.rustSource(), src);
});

t('空字符串是合法的手改内容（不是「未手改」）', function () {
  A.rustSetSource('');
  assert.strictEqual(A.rustIsEdited(), true);
  assert.strictEqual(A.rustSource(), '');
});

t('再次 rustSetSource 覆盖旧手改内容', function () {
  A.rustSetSource('fn a(){}');
  A.rustSetSource('fn b(){}');
  assert.strictEqual(A.rustSource(), 'fn b(){}');
});

t('rustSetSource(null) 与 rustRestore 都能退出手改模式', function () {
  A.rustSetSource('fn a(){}');
  A.rustSetSource(null);
  assert.strictEqual(A.rustIsEdited(), false);
  A.rustSetSource('fn b(){}');
  A.rustRestore();
  assert.strictEqual(A.rustIsEdited(), false);
  assert.strictEqual(A.rustSource(), '');
});

t('非字符串输入统一转成字符串，不抛异常', function () {
  A.rustSetSource(123);
  assert.strictEqual(A.rustSource(), '123');
  A.rustRestore();
});

t('手改源码存储 key 独立，不复用工作区 key', function () {
  assert.strictEqual(typeof A.RUST_STORE, 'string');
  assert.ok(A.RUST_STORE.length > 0);
  assert.notStrictEqual(A.RUST_STORE, A.STORE);
  assert.notStrictEqual(A.RUST_STORE, A.PROJECT_STORE);
});

t('HELP 里写清了自由改代码、从零写、恢复生成、项目文件还原积木', function () {
  ['自由改代码', '从零写', '恢复生成', '带中文标签的代码积木', '写回文件', '.blockly.json', 'Tab 键'].forEach(function (k) {
    assert.ok(A.HELP.includes(k), 'HELP 缺少 ' + k);
  });
});

t('API 暴露了完整的状态机方法', function () {
  ['rustSource', 'rustIsEdited', 'rustSetSource', 'rustRestore'].forEach(function (k) {
    assert.strictEqual(typeof A[k], 'function', '缺少 ' + k);
  });
});

console.log('  ----  ' + pass + '/' + (pass + fail) + ' 通过');
if (fail) process.exit(1);
