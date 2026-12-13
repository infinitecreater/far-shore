/*!
 * importer.js — 【普通 Rust】源码 -> Blockly 工作区 JSON
 *
 * 用途：在「项目文件」里点开一个 .rs 时，左侧工作区直接显示对应的中文积木。
 *
 * 设计口径：
 *   · 这是 generators.js 的逆向尽力解析，覆盖生成器能产出的普通 Rust 子集，
 *     也顺手认最常见的手写 Rust（use / mod / const / match / 宏等认不出的不猜）。
 *   · 认不出的顶层项 / 语句装进带中文语义标签的代码积木（rs_code_item / rs_code_stmt），
 *     生成器会把它们原封不动写回去 —— 不静默丢代码，编译结果不变。
 *   · 纯 JS，不碰 Blockly 对象，可在 Node 里单测：node tests/test_import.js
 *
 * 对外：FSImport.rustToState(code) -> { state, stats, warnings }
 *       FSImport.isWorkspaceJson(text) -> true/false（项目里的 .blockly.json）
 */
(function (global) {
  'use strict';

  var uid = 0;
  function nid() { return 'imp_' + (++uid); }
  function nb(type, fields, inputs) {
    var o = { type: type, id: nid() };
    if (fields) o.fields = fields;
    if (inputs) o.inputs = inputs;
    return o;
  }
  function V(n) { return n ? { block: n } : null; }
  function chain(ns) {
    var a = ns.filter(Boolean);
    for (var i = 0; i < a.length - 1; i++) a[i].next = { block: a[i + 1] };
    return a[0] || null;
  }
  function ident(s) { return /^[A-Za-z_][A-Za-z0-9_]*$/.test(String(s || '')); }
  function isPath(s) { return /^[A-Za-z_][A-Za-z0-9_!]*(?:\.[A-Za-z_][A-Za-z0-9_!]*)*$/.test(String(s || '')); }

  /* ── 掩码：把字符串 / 注释内容换成空格，保留括号、操作符、换行 ──
     有了它，括号配对、顶层切分、操作符查找都不会被 "文本里的 { } ;" 骗到。 */
  function mask(s) {
    var out = s.split(''), i = 0, n = s.length;
    while (i < n) {
      var c = s[i], d = s[i + 1];
      if (c === '/' && d === '/') {
        while (i < n && s[i] !== '\n') { out[i] = ' '; i++; }
        continue;
      }
      if (c === '/' && d === '*') {
        var lv = 1; out[i] = ' '; out[i + 1] = ' '; i += 2;
        while (i < n && lv) {
          if (s[i] === '/' && s[i + 1] === '*') { lv++; out[i] = ' '; out[i + 1] = ' '; i += 2; continue; }
          if (s[i] === '*' && s[i + 1] === '/') { lv--; out[i] = ' '; out[i + 1] = ' '; i += 2; continue; }
          if (s[i] !== '\n') out[i] = ' ';
          i++;
        }
        continue;
      }
      // 字符字面量 'x' / '\n' / '"' 必须先于双引号字符串处理，
      // 否则 '"' 里的那个双引号会被当成字符串开头，把后面的括号掩码全打乱。
      // 别把生命周期 'a 当字符串：只有在 2~3 个字符内闭合的才是字符字面量。
      if (c === "'" && (s[i + 2] === "'" || (s[i + 1] === '\\' && s[i + 3] === "'"))) {
        out[i] = ' '; i++;
        while (i < n) {
          if (s[i] === '\\') { out[i] = ' '; i++; if (i < n) { out[i] = ' '; i++; } continue; }
          if (s[i] === "'") { out[i] = ' '; i++; break; }
          if (s[i] !== '\n') out[i] = ' ';
          i++;
        }
        continue;
      }
      if (c === '"') {
        out[i] = ' '; i++;
        while (i < n) {
          if (s[i] === '\\') { out[i] = ' '; i++; if (i < n) { out[i] = ' '; i++; } continue; }
          if (s[i] === '"') { out[i] = ' '; i++; break; }
          if (s[i] !== '\n') out[i] = ' ';
          i++;
        }
        continue;
      }
      i++;
    }
    return out.join('');
  }

  /** 从 s[i] 的括号出发，返回配对括号的下标（找不到返回 -1）。 */
  function matching(s, i, m) {
    m = m || mask(s);
    var pairs = { '(': ')', '[': ']', '{': '}' }, open = m[i], close = pairs[open];
    if (!close) return -1;
    var depth = 0;
    for (var k = i; k < s.length; k++) {
      var c = m[k];
      if (c === open) depth++;
      else if (c === close) { depth--; if (!depth) return k; }
    }
    return -1;
  }

  /** 脱掉表达式最外层的完整括号；(a+b) -> a+b */
  function stripParens(s) {
    s = String(s || '').trim();
    var guard = 0;
    while (s.charAt(0) === '(' && guard++ < 40) {
      var m = mask(s), k = matching(s, 0, m);
      if (k !== s.length - 1) break;
      s = s.slice(1, -1).trim();
    }
    return s;
  }

  /** 按顶层逗号切分（忽略括号 / 字符串里的逗号）。 */
  function splitComma(s) {
    var m = mask(s), out = [], depth = 0, start = 0;
    for (var i = 0; i < s.length; i++) {
      var c = m[i];
      if ('([{'.indexOf(c) >= 0) depth++;
      else if (')]}'.indexOf(c) >= 0) depth--;
      else if (c === ',' && depth === 0) { out.push(s.slice(start, i).trim()); start = i + 1; }
    }
    var tail = s.slice(start).trim();
    if (tail) out.push(tail);
    return out.filter(Boolean);
  }

  /** 结构体字段切分：泛型里的逗号（BTreeMap<String, f64>）不能当字段分隔。 */
  function splitFields(s) {
    var m = mask(s), out = [], depth = 0, start = 0;
    for (var i = 0; i < s.length; i++) {
      var c = m[i];
      if ('<([{'.indexOf(c) >= 0) depth++;
      else if ('>)]}'.indexOf(c) >= 0) depth--;
      else if (c === ',' && depth === 0) { out.push(s.slice(start, i).trim()); start = i + 1; }
    }
    var tail = s.slice(start).trim();
    if (tail) out.push(tail);
    return out.filter(Boolean);
  }

  var BLOCK_HEAD = /^(if|for|while|loop|match|unsafe|else|impl|fn|struct|enum|mod|trait|pub|async|extern)\b/;

  /** 块头文本里未闭合的 ( [ 数量：>0 说明 { 在表达式内部（结构体字面量），不是控制块。 */
  function parenDepth(s) {
    var m = mask(s), d = 0;
    for (var i = 0; i < m.length; i++) {
      if (m[i] === '(' || m[i] === '[') d++;
      else if (m[i] === ')' || m[i] === ']') d--;
    }
    return d;
  }

  /** 顶层 / 函数体切块：以 ; 或「控制流块的 }」为界，属性与注释并入下一块。
      结构体字面量 Command::X { ... } 里的 } 不是语句块，不能在这里切开。 */
  function splitTop(text) {
    var m = mask(text), n = text.length, depth = 0, start = 0, segs = [], heads = [], pd = 0;
    for (var i = 0; i < n; i++) {
      var c = m[i], before = depth, head = null;
      if (c === '(' || c === '[') pd++;
      else if (c === ')' || c === ']') pd--;
      if ('([{'.indexOf(c) >= 0) {
        // { 出现在还没闭合的 ( 里面，一定是结构体字面量而非控制块
        heads.push({ ch: c, head: c === '{' ? text.slice(start, i).trim() : '', parenAtOpen: pd });
        depth++;
      } else if (')]}'.indexOf(c) >= 0) {
        depth--;
        var popped = heads.pop();
        if (c === '}' && popped && popped.ch === '{' && popped.parenAtOpen === 0) {
          head = popped.head.split('\n').pop().trim();
        }
      }
      var semiAhead = false, k = i + 1;
      if (c === '}') {
        while (k < n && /\s/.test(text[k])) k++;
        semiAhead = (m[k] === ';');
      }
      var isBlockEnd = (c === '}' && before === 1 && (semiAhead || BLOCK_HEAD.test(head || '')));
      if (depth === 0 && (c === ';' || isBlockEnd)) {
        var end = i + 1;
        // 结构体字面量语句：let r = Robot { ... };  —— 闭合 } 后的 ; 属于同一句
        if (c === '}' && semiAhead) { end = k + 1; i = k; }
        var seg = text.slice(start, end).trim();
        if (seg) segs.push(seg);
        start = end;
      }
    }
    var tail = text.slice(start).trim();
    if (tail) segs.push(tail);

    // 单行的 #[derive(...)] / 注释行归属紧随其后的声明（含块的段不是属性行）
    var merged = [], buf = '';
    segs.forEach(function (seg) {
      if (/^(#\[|#!\[|\/\/|\/\*)/.test(seg) && seg.indexOf('\n') < 0 && !/;\s*$/.test(seg)) {
        buf += (buf ? '\n' : '') + seg;
        return;
      }
      merged.push((buf ? buf + '\n' : '') + seg);
      buf = '';
    });
    if (buf) merged.push(buf);
    return merged;
  }

  /** 找第一个「不在圆括号里」的顶层 { ... }，返回 { head, body, tail }。
      圆括号里的 { 是结构体字面量（Command::X { ... }），不是语句块。 */
  function headBody(seg) {
    var m = mask(seg), depth = 0, pd = 0;
    for (var i = 0; i < seg.length; i++) {
      var c = m[i];
      if (c === '(' || c === '[') { pd++; continue; }
      if (c === ')' || c === ']') { pd--; continue; }
      if (c === '{') {
        if (depth === 0 && pd === 0) {
          var k = matching(seg, i, m);
          if (k < 0) return null;
          return { head: seg.slice(0, i).trim(), body: seg.slice(i + 1, k), tail: seg.slice(k + 1).trim() };
        }
        depth++;
      } else if (c === '}' ) depth--;
    }
    return null;
  }

  /* ── 往返保真闸门 ─────────────────────────────────────────────
     导入真实项目时，任何「积木 → Rust」不能逐字还原的地方，一律退化成
     带中文标签的代码积木。保真优先：宁可积木少一点，也不把用户代码改坏。   */
  /** 下拉字段只接受固定选项；Blockly 载入状态时会把选项外的值悄悄改成默认值。
     导入真实项目时遇到这类值必须走原样积木，否则类型会被改坏。 */
  function blocksAPI() {
    var b = global.FSBlocks;
    if (!b && typeof module !== 'undefined' && module.exports) {
      try { b = require('./blocks.js'); } catch (e) { /* 独立使用时用兜底表 */ }
    }
    return b || null;
  }
  function optionValues(key, fallback) {
    var b = blocksAPI();
    if (!b || !Array.isArray(b[key])) return fallback;
    return b[key].map(function (o) { return o[1]; });
  }
  function RETS() {
    return optionValues('RET_OPTIONS',
      ['none', 'f64', 'i32', 'bool', 'String', 'Vec<f64>', 'Vec<i32>', 'Vec<String>']);
  }
  function LET_TYPES() {
    return optionValues('TYPE_OPTIONS',
      ['auto', 'f64', 'i32', 'bool', 'String', 'Vec<f64>', 'Vec<i32>', 'Vec<String>']);
  }
  function DECL_TYPES() {
    return optionValues('DECL_TYPE_OPTIONS',
      ['f64', 'i32', 'bool', 'String', 'Vec<f64>', 'Vec<i32>', 'Vec<String>']);
  }

  /** 打开真实项目前，先把源码里出现、但下拉没预置的类型 / 派生属性
      动态补进 blocks.js 的选项数组。这样函数能拆成中文积木，而不是整块文本框。 */
  function collectExtras(src) {
    var types = [], derives = [], addT = function (t) {
      t = String(t == null ? '' : t).trim().replace(/\s+/g, ' ');
      if (!t || types.indexOf(t) >= 0) return;
      if (!/^[A-Za-z_&(]/.test(t)) return;               // 类型只能以字母 / & / 元组 ( 开头
      if (!/^[A-Za-z0-9_:<>, &\[\]()']+$/.test(t)) return;
      if (/^\(/.test(t) && !/^\([^()]*\)$/.test(t)) return; // 元组必须是整体；泛型里的 () 允许
      types.push(t);
    };
    var re, m;
    // 返回类型 -> T
    re = /->\s*([^\{\n;]+)/g;
    while ((m = re.exec(src))) addT(m[1]);
    // 参数 / 字段：name: T
    re = /([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([^,)\n=;{]+)/g;
    while ((m = re.exec(src))) addT(m[2]);
    // let name: T =
    re = /\blet\s+(?:mut\s+)?[A-Za-z_][A-Za-z0-9_]*\s*:\s*([^=;\n]+)/g;
    while ((m = re.exec(src))) addT(m[1]);
    // 结构体字段（泛型逗号由 splitFields 处理）
    re = /\bstruct\s+[A-Za-z_][A-Za-z0-9_]*\s*\{([\s\S]*?)\}/g;
    while ((m = re.exec(src))) {
      splitFields(m[1]).forEach(function (p) {
        var d = /^(pub\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([\s\S]+)$/.exec(p.trim());
        if (d) addT(d[3].trim());
      });
    }
    re = /#\[derive\(([^)]*)\)\]/g;
    while ((m = re.exec(src))) {
      var d = m[1].trim();
      if (d && derives.indexOf(d) < 0) derives.push(d);
    }
    var b = blocksAPI();
    if (b && b.ensureExtras) b.ensureExtras(types, derives);
    return { types: types, derives: derives };
  }

  /** 顶层项前面的文档注释 /// 与属性 #[...] 单独拆出来，
      变成小块的带中文标签的代码积木，函数本体则拆成真正的中文积木。 */
  function splitHeader(seg) {
    var lines = String(seg || '').split('\n'), head = [], i = 0;
    while (i < lines.length && /^\s*(#\[[^\]]*\]|\/\/|\/\*)/.test(lines[i])) {
      head.push(lines[i].trim()); i++;
    }
    // 多行块注释没闭合就别硬拆
    if (head.some(function (l) { return /^\/\*/.test(l) && !/\*\/\s*$/.test(l); })) {
      return { header: [], body: String(seg || '').trim(), unsafe: true };
    }
    return { header: head, body: lines.slice(i).join('\n').trim(), unsafe: false };
  }

  function genAPI() {
    var g = global.FSGen;
    if (!g && typeof module !== 'undefined' && module.exports) {
      try { g = require('./generators.js'); } catch (e) { /* 独立使用时无生成器 */ }
    }
    return g || null;
  }
  /** 给「代码积木」起一个中文语义标签，用户一眼能看出里面是什么语法。 */
  function labelOf(code, kind) {
    var s = String(code || '').trim();
    var dflt = kind === 'stmt' ? '语句' : (kind === 'item' ? '顶层代码' : '表达式');
    if (/^match\b/.test(s)) return '分支匹配';
    if (/^for\s*\(/.test(s)) return '循环·解构';
    if (/^[A-Za-z_][A-Za-z0-9_:]*!\(/.test(s)) return '宏调用';
    if (/\^|<<|>>/.test(s)) return '位运算';
    if (/^\|/.test(s)) return '闭包';
    if (/^[A-Za-z_][A-Za-z0-9_]*\s*\{/.test(s)) return '结构体字面量';
    if (/\?\s*;?$/.test(s)) return '错误传播';
    if (/^[A-Za-z_][A-Za-z0-9_:]*::/.test(s)) return '路径调用';
    if (/^&/.test(s)) return '引用';
    if (/^\d/.test(s)) return '数值';
    if (/^\([\s\S]*\)$/.test(s) && s.indexOf(',') >= 0) return '元组';
    return dflt;
  }
  function norm(s) { return String(s || '').replace(/\s+/g, ''); }
  function renderLines(x) {
    return Array.isArray(x) ? x.map(function (l) {
      return typeof l === 'string' ? l : (l && l.text) || '';
    }).join('\n') : String(x == null ? '' : x);
  }
  function valueGuard(node, original, ctx) {
    var g = genAPI();
    if (g) {
      try {
        if (norm(g.valueOf(node)) === norm(original)) return node;
      } catch (e) { /* 生成器报错也退回 */ }
    }
    ctx.raws++;
    return nb('rs_code_value', { CODE: original, LABEL: labelOf(original, 'expr') });
  }
  /** 顶层项闸门：一组积木生成回去若和原文不一致，整块退回原样，绝不改坏源码。 */
  function itemGuard(nodes, original, ctx) {
    var g = genAPI();
    if (!g || !g.itemOf) return nodes;
    try {
      var lines = [];
      nodes.forEach(function (n) {
        var it = g.itemOf(n);
        if (it && it.lines) lines.push(renderLines(it.lines));
      });
      // 尾表达式 → return 是有意的等价改写（生成器会补默认返回值），逐字比较时忽略
      var canon = function (s) {
        // 尾表达式可以是多行、含花括号，所以用非贪婪 + 右花括号前瞻定位最后的 ;
        return norm(String(s)
          .replace(/\breturn\s+([\s\S]*?);(?=\s*\})/g, '$1')
          .replace(/\breturn\s+/g, '')
          .replace(/;(?=\s*\})/g, '')
          .replace(/,(?=\s*\})/g, ''));   // 尾随逗号可写可不写，不影响语义
      };
      if (canon(lines.join('\n')) === canon(original)) return nodes;
      if (ctx && ctx.debug) ctx.lastMiss = lines.join('\n');
    } catch (e) {
      if (ctx && ctx.debug) ctx.lastMiss = 'EXCEPTION ' + e.message;
    }
    return [rawItem(ctx, original)];
  }

  function stmtGuard(node, original, ctx) {
    // 尾表达式 → return 是有意的等价改写（避免生成器再补默认值），不参与逐字比较
    if (node.type === 'rs_return' && !/;\s*$/.test(String(original || ''))) return node;
    var g = genAPI();
    if (g) {
      try {
        if (norm(renderLines(g.stmtOf(node))) === norm(original)) return node;
      } catch (e) { /* 生成器报错也退回 */ }
    }
    return rawStmt(ctx, original);
  }

  /* ── 表达式 ─────────────────────────────────────────────────── */

  var PRIOS = [
    { ops: ['||'], kind: 'logic' },
    { ops: ['&&'], kind: 'logic' },
    { ops: ['==', '!=', '<=', '>=', '<', '>'], kind: 'compare' },
    { ops: ['+', '-'], kind: 'arith' },
    { ops: ['*', '/', '%'], kind: 'arith' }
  ];
  var CMP = { '<': 'LT', '<=': 'LE', '>': 'GT', '>=': 'GE', '==': 'EQ', '!=': 'NEQ' };
  var ARI = { '+': 'ADD', '-': 'SUB', '*': 'MUL', '/': 'DIV', '%': 'REM' };

  /** 在当前层找一个优先级组里的操作符，返回 { i, op }（取最右，保证左结合）。 */
  function findOp(s, ops, m) {
    var depth = 0, hit = null;
    for (var i = 0; i < s.length; i++) {
      var c = m[i];
      if ('([{'.indexOf(c) >= 0) { depth++; continue; }
      if (')]}'.indexOf(c) >= 0) { depth--; continue; }
      if (depth !== 0) continue;
      for (var j = 0; j < ops.length; j++) {
        var op = ops[j];
        if (s.slice(i, i + op.length) !== op) continue;
        // -> / => / :: / .. 之类不是运算符
        if (op === '-' && s[i + 1] === '>') continue;
        if (op === '=' && (s[i + 1] === '>' || s[i - 1] === '=')) continue;
        if ((op === '<' || op === '>') && (s[i + 1] === op || /[A-Za-z_:<>]/.test(s[i + 1] || '') && /[A-Za-z_0-9]/.test(s[i - 1] || ''))) continue;
        if ((op === '=' || op === '!' || op === '<' || op === '>') && '=!<>'.indexOf(s[i + 1]) >= 0 && op.length === 1) continue;
        if (i === 0 || /[+\-*/%&|<>=!]$/.test(s.slice(0, i).trim())) continue;  // 一元符号不当二元
        hit = { i: i, op: op };
      }
    }
    return hit;
  }

  function decodeStr(s) {
    s = String(s || '').trim();
    if (!/^"/.test(s)) return null;
    try {
      // Rust 字符串转义与 JSON 基本同构（\" \\ \n \r \t），直接用 JSON.parse
      return JSON.parse(s.slice(0, (s.lastIndexOf('"') + 1) || s.length));
    } catch (e) {
      return s.replace(/^"|"$/g, '').replace(/\\n/g, '\n').replace(/\\"/g, '"');
    }
  }

  function expr(s, ctx) {
    var node = expr0(s, ctx);
    return valueGuard(node, s, ctx);
  }
  function expr0(s, ctx) {
    s = stripParens(s);
    if (!s) return nb('rs_code_value', { CODE: '0.0f64', LABEL: '数值' });
    var m = mask(s);

    // 二元运算：从最低优先级往下找
    for (var p = 0; p < PRIOS.length; p++) {
      var grp = PRIOS[p];
      // 泛型 / turbofish 里的 < > 不是比较符：整块交给「代码表达式」兜底
      if (grp.kind === 'compare' && /::<\s*[A-Za-z_]|\b(?:Vec|Option|Result|BTreeMap|BTreeSet|HashMap|Box)<[A-Za-z_]/.test(s)) continue;
      var hit = findOp(s, grp.ops, m);
      if (!hit) continue;
      var a = s.slice(0, hit.i), b = s.slice(hit.i + hit.op.length);
      if (!a.trim() || !b.trim()) continue;
      var A = expr(a, ctx), B = expr(b, ctx);
      if (grp.kind === 'arith') return nb('rs_arith', { OP: ARI[hit.op] || 'ADD' }, { A: V(A), B: V(B) });
      if (grp.kind === 'compare') return nb('rs_compare', { OP: CMP[hit.op] || 'LT' }, { A: V(A), B: V(B) });
      return nb('rs_logic', { OP: hit.op === '||' ? 'OR' : 'AND' }, { A: V(A), B: V(B) });
    }

    // 类型转换 as
    var asHit = findAs(s, m);
    if (asHit) {
      var left = s.slice(0, asHit.i).trim(), to = s.slice(asHit.i + 2).trim();
      if (/^(f64|i32|u32|usize)$/.test(to)) {
        // .len() as f64 是「取长度」积木
        var lm = /^([\s\S]*)\.len\(\)$/.exec(stripParens(left));
        if (lm && to === 'f64') return nb('rs_len', {}, { VALUE: V(expr(lm[1], ctx)) });
        return nb('rs_cast', { TO: to }, { VALUE: V(expr(left, ctx)) });
      }
    }

    // 一元非
    if (s.charAt(0) === '!') return nb('rs_not', {}, { A: V(expr(s.slice(1), ctx)) });

    // 字面量
    if (/^[+-]?\d+(\.\d+)?f64$/.test(s)) return nb('rs_number', { NUM: parseFloat(s) });
    if (/^[+-]?\d+(i32|u32|usize)$/.test(s)) return nb('rs_int', { NUM: parseInt(s, 10) });
    if (s === 'true' || s === 'false') return nb('rs_bool', { BOOL: s === 'true' ? 'TRUE' : 'FALSE' });
    var sm = /^String::from\(([\s\S]*)\)$/.exec(s);
    if (sm) { var t = decodeStr(sm[1]); if (t !== null) return nb('rs_text', { TEXT: t }); }

    // .len() 单独出现
    var lenm = /^([\s\S]*)\.len\(\)$/.exec(s);
    if (lenm) return nb('rs_len', {}, { VALUE: V(expr(lenm[1], ctx)) });

    // (对象).字段
    var fm = /^([\s\S]*)\.([A-Za-z_][A-Za-z0-9_]*)$/.exec(s);
    if (fm && !/^[\d.]/.test(fm[1].trim()) && !/\bf64\b|\bi32\b/.test(fm[2])) {
      return nb('rs_field_get', { NAME: fm[2] }, { VALUE: V(expr(fm[1], ctx)) });
    }

    // 列表 vec![...] / Vec::<T>::new()
    var vm = /^vec!\[([\s\S]*)\]$/.exec(s);
    if (vm) {
      var items = splitComma(vm[1]).map(function (x) {
        return nb('rs_item', {}, { VALUE: V(expr(x, ctx)) });
      });
      var typ = 'f64';
      if (items.length) {
        var f0 = stripParens(vm[1].split(',')[0] || '');
        if (/i32$|u32$|usize$/.test(f0)) typ = 'i32';
      }
      var o = nb('rs_vec', { TYPE: typ });
      if (items.length) o.inputs = { ITEMS: V(chain(items)) };
      return o;
    }
    var vnm = /^Vec::<([A-Za-z0-9_]+)>::new\(\)$/.exec(s);
    if (vnm) return nb('rs_vec', { TYPE: vnm[1] });

    // 结构体字面量 Name { k: v, ... }
    var hb = headBody(s);
    if (hb && /^[A-Za-z_][A-Za-z0-9_]*$/.test(hb.head) && !hb.tail) {
      var sets = splitComma(hb.body.replace(/\n/g, ' ')).map(function (p) {
        var kv = /^([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([\s\S]+)$/.exec(p.trim());
        return kv ? nb('rs_field_set', { NAME: kv[1] }, { VALUE: V(expr(kv[2], ctx)) }) : null;
      });
      if (sets.length && sets.every(Boolean)) {
        return nb('rs_struct_lit', { NAME: hb.head }, { FIELDS: V(chain(sets)) });
      }
    }

    // format!(...) -> 尽量还原成「拼接文本」
    var fmtm = /^format!\(([\s\S]*)\)$/.exec(s);
    if (fmtm) {
      var parts = splitComma(fmtm[1]), tmpl = decodeStr(parts[0] || '');
      if (tmpl !== null) {
        var joined = parseJoin(tmpl, parts.slice(1), ctx);
        if (joined) return joined;
        return nb('rs_format', { FMT: tmpl, ARGS: parts.slice(1).join(', ') });
      }
    }

    // 调用并取结果
    var cm = /^([A-Za-z_][A-Za-z0-9_!:.]*)\s*\(([\s\S]*)\)$/.exec(s);
    if (cm && isPath(cm[1])) return nb('rs_call_expr', { NAME: cm[1], ARGS: cm[2].trim() });

    // 变量名
    if (ident(s)) return nb('rs_var', { NAME: s });

    // 兜底：代码表达式积木，生成器会原封写回
    ctx.raws++;
    return nb('rs_code_value', { CODE: s, LABEL: labelOf(s, 'expr') });
  }

  function findAs(s, m) {
    var depth = 0;
    for (var i = 0; i < s.length; i++) {
      var c = m[i];
      if ('([{'.indexOf(c) >= 0) depth++;
      else if (')]}'.indexOf(c) >= 0) depth--;
      if (depth === 0 && /^as\b/.test(s.slice(i)) && /\s$/.test(s.slice(0, i))) return { i: i };
    }
    return null;
  }

  /** format! 模板 -> 「拼接文本」积木（片段对得上参数才还原，否则留 rs_format）。 */
  function parseJoin(tmpl, args, ctx) {
    var segs = [], buf = '', i = 0;
    while (i < tmpl.length) {
      if (tmpl.slice(i, i + 2) === '{{') { buf += '{'; i += 2; continue; }
      if (tmpl.slice(i, i + 2) === '}}') { buf += '}'; i += 2; continue; }
      if (tmpl.slice(i, i + 2) === '{}' || tmpl.slice(i, i + 4) === '{:?}') {
        var dbg = tmpl.slice(i, i + 4) === '{:?}';
        if (buf) { segs.push({ t: 'text', v: buf }); buf = ''; }
        segs.push({ t: 'value', dbg: dbg });
        i += dbg ? 4 : 2;
        continue;
      }
      buf += tmpl[i]; i++;
    }
    if (buf) segs.push({ t: 'text', v: buf });
    var values = segs.filter(function (x) { return x.t === 'value'; });
    if (!values.length || values.length !== args.length) return null;
    var k = 0, nodes = segs.map(function (sg) {
      if (sg.t === 'text') return nb('rs_join_text', { TEXT: sg.v });
      return nb('rs_join_value', {}, { VALUE: V(expr(args[k++], ctx)) });
    });
    return nb('rs_join', {}, { PARTS: V(chain(nodes)) });
  }

  /* ── 语句 ───────────────────────────────────────────────────── */

  function leadingComments(seg) {
    var lines = seg.split('\n'), pre = [];
    while (lines.length && /^\s*\/\//.test(lines[0])) {
      pre.push(lines.shift().replace(/^\s*\/\/\s?/, '').replace(/\s+$/, ''));
    }
    return { lines: pre, rest: lines.join('\n').trim() };
  }
  function commentNode(text) { return nb('rs_comment', { TEXT: text }); }

  function statements(body, ctx, ret) {
    var segs = splitTop(body), nodes = [];
    segs.forEach(function (seg, idx) {
      var lc = leadingComments(seg);
      lc.lines.forEach(function (c) { nodes.push(commentNode(c)); });
      var s = lc.rest;
      if (!s) return;
      // if ... { } else { ... }：else 归到上一个 if
      var em = /^else\s+([\s\S]+)$/.exec(s);
      if (em && nodes.length && nodes[nodes.length - 1].type === 'rs_if' && !/^if\b/.test(em[1])) {
        var last = nodes[nodes.length - 1];
        var els = chain(statements((headBody(em[1]) || { body: '' }).body, ctx, ''));
        if (els) { last.inputs = last.inputs || {}; last.inputs.ELSE = V(els); }
        return;
      }
      var n = statement(s, ctx, ret, idx === segs.length - 1 && !/;\s*$/.test(s));
      if (n) nodes.push(n);
    });
    return nodes;
  }

  function statement(seg, ctx, ret, isTail) {
    var node = statement0(seg, ctx, ret, isTail);
    return node ? stmtGuard(node, seg, ctx) : null;
  }
  function statement0(seg, ctx, ret, isTail) {
    ctx.statements++;
    var s = String(seg || '').trim(), semi = /;\s*$/.test(s);
    var bare = s.replace(/;\s*$/, '').trim();

    /* Rust 的「尾表达式」（无分号）就是函数返回值。统一包成 return 积木：
       既保住原样代码，又不会让生成器在后面再补一个默认返回值把类型弄坏。 */
    if (isTail && ret && ret !== 'none') {
      ctx.raws++;
      return nb('rs_return', { MODE: 'val' }, { VALUE: V(nb('rs_code_value', { CODE: bare, LABEL: labelOf(bare, 'expr') })) });
    }

    /* 再认「普通语句」，最后认块语句。
       顺序很重要：let r = Robot { ... }; 里也有花括号，不能先被当成块语句。 */

    if (/^break$/.test(bare)) return nb('rs_break');
    if (/^continue$/.test(bare)) return nb('rs_continue');
    if (/^return\b/.test(bare)) {
      var rv = bare.replace(/^return\s*/, '').trim();
      if (!rv) return nb('rs_return', { MODE: 'void' });
      return nb('rs_return', { MODE: 'val' }, { VALUE: V(expr(rv, ctx)) });
    }

    // let [mut] name [: type] = expr;
    var lm = /^let\s+(mut\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*(?::\s*([^=]+?))?\s*=\s*([\s\S]+)$/.exec(bare);
    if (lm) {
      var lt = (lm[3] || 'auto').trim();
      if (LET_TYPES().indexOf(lt) < 0) return rawStmt(ctx, s);  // 下拉不认的类型，原样保留
      return nb('rs_let', { MUT: lm[1] ? 'TRUE' : 'FALSE', NAME: lm[2],
                            TYPE: lt }, { VALUE: V(expr(lm[4], ctx)) });
    }

    // name [op]= expr;
    var am = /^([A-Za-z_][A-Za-z0-9_.]*)\s*(\+=|-=|\*=|\/=|=)\s*([\s\S]+)$/.exec(bare);
    if (am) {
      var opmap = { '=': 'set', '+=': 'add', '-=': 'sub', '*=': 'mul', '/=': 'div' };
      return nb('rs_assign', { NAME: am[1], OP: opmap[am[2]] }, { VALUE: V(expr(am[3], ctx)) });
    }

    // println!(...)
    var pm = /^println!\s*\(([\s\S]*)\)$/.exec(bare);
    if (pm) {
      var pa = splitComma(pm[1]), spec = decodeStr(pa[0] || '');
      // 只还原生成器自己的三种格式；其它花式 println! 整句原样保留，语义一字不改
      var stdSpec = spec !== null &&
        (/^\{\}$/.test(spec) || /^\{:\?\}$/.test(spec) || /^\{\} \{:\?\}$/.test(spec) || !/[{}]/.test(spec));
      if (stdSpec) {
        if (/{/.test(spec) && pa.length >= 2) {
          var withLabel = /\{\} \{:\?\}/.test(spec);
          var label = withLabel ? (decodeStr(pa[1]) || '') : '';
          var v = pa[withLabel ? 2 : 1] !== undefined ? expr(pa[withLabel ? 2 : 1], ctx) : null;
          var po = nb('rs_print', { LABEL: label });
          if (v) po.inputs = { VALUE: V(v) };
          return po;
        }
        return nb('rs_print', { LABEL: spec });
      }
    }

    var ass = /^assert!\s*\(([\s\S]*)\)$/.exec(bare);
    if (ass) return nb('rs_assert', {}, { COND: V(expr(ass[1], ctx)) });

    // 调用语句
    var cm = /^([A-Za-z_][A-Za-z0-9_!:.]*)\s*\(([\s\S]*)\)$/.exec(bare);
    if (cm && isPath(cm[1]) && semi) return nb('rs_call', { NAME: cm[1], ARGS: cm[2].trim() });

    // 注释
    if (/^\/\//.test(bare)) return commentNode(bare.replace(/^\/\/\s?/, ''));

    // 块语句：if / for / while
    var hb = headBody(s);
    if (hb) {
      if (/^if\b/.test(hb.head)) {
        var cond = hb.head.replace(/^if\s+/, '').trim();
        var o = nb('rs_if', {}, { COND: V(expr(cond, ctx)) });
        var body = chain(statements(hb.body, ctx, ''));
        if (body) { o.inputs = o.inputs || {}; o.inputs.DO = V(body); }
        // 同一段里带 else（splitTop 有时会把 } 和 else 切开，也可能合在一起）
        if (/^else\b/.test(hb.tail)) {
          var eh = headBody(hb.tail);
          if (eh) {
            var eb = chain(statements(eh.body, ctx, ''));
            if (eb) { o.inputs = o.inputs || {}; o.inputs.ELSE = V(eb); }
          }
        }
        return o;
      }
      var fm = /^for\s+([A-Za-z_][A-Za-z0-9_]*)\s+in\s+([\s\S]+)$/.exec(hb.head);
      if (fm) {
        var range = stripParens(fm[2]);
        var rm = /^\(?(-?\d+)\.\.(-?\d+)\)?(?:\.step_by\((\d+)\))?$/.exec(range.replace(/\s/g, ''));
        var fo;
        if (rm) {
          fo = nb('rs_for', { VAR: fm[1], START: Number(rm[1]), END: Number(rm[2]),
                              STEP: Number(rm[3] || 1) });
        } else {
          fo = nb('rs_for_each', { VAR: fm[1] }, { ITER: V(expr(range, ctx)) });
        }
        var fb = chain(statements(hb.body, ctx, ''));
        if (fb) { fo.inputs = fo.inputs || {}; fo.inputs.DO = V(fb); }
        return fo;
      }
      var wm = /^while\s+([\s\S]+)$/.exec(hb.head);
      if (wm) {
        var wo = nb('rs_while', {}, { COND: V(expr(wm[1], ctx)) });
        var wb = chain(statements(hb.body, ctx, ''));
        if (wb) { wo.inputs = wo.inputs || {}; wo.inputs.DO = V(wb); }
        return wo;
      }
      return rawStmt(ctx, s);
    }

    return rawStmt(ctx, s);
  }
  function rawStmt(ctx, s) {
    ctx.raws++;
    return nb('rs_code_stmt', { CODE: s, LABEL: labelOf(s, 'stmt') });
  }

  /* ── 顶层项 ─────────────────────────────────────────────────── */

  /** 解析 fn 头部：用括号配对找参数结束位置，剩下的 -> 才是返回类型。
     不能用贪婪正则，否则 `fn f(a: T) -> (A, B, C)` 的返回类型会被吞进参数里。 */
  function parseFnHead(head) {
    var m = /^(pub\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(/.exec(head);
    if (!m) return null;
    var open = head.indexOf('(', m.index);
    var k = matching(head, open, mask(head));
    if (k < 0) return null;
    var tail = head.slice(k + 1).trim();
    var rm = /^->\s*([\s\S]+?)\s*$/.exec(tail);
    if (tail && !rm) return null;
    return { name: m[2], params: head.slice(open + 1, k),
             ret: rm ? rm[1] : 'none', pub: !!m[1] };
  }

  /** 返回参数积木数组；遇到下拉不支持的类型返回 null（调用方应整块原样保留）。 */
  function paramNodes(text) {
    var ok = DECL_TYPES(), out = [];
    var parts = splitComma(text);
    for (var i = 0; i < parts.length; i++) {
      if (!parts[i]) continue;
      var m = /^([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([\s\S]+)$/.exec(parts[i].trim());
      if (!m || ok.indexOf(m[2].trim()) < 0) return null;
      out.push(nb('rs_param', { NAME: m[1], TYPE: m[2].trim() }));
    }
    return out;
  }

  function method(seg, ctx) {
    var hd = splitHeader(seg);
    if (hd.unsafe) return null;
    var hb = headBody(hd.body);
    if (!hb) return null;
    var fh = parseFnHead(hb.head);
    if (!fh || RETS().indexOf(fh.ret) < 0) return null;
    var ps = splitComma(fh.params);
    var recv = 'none', rest = ps;
    // 只有第一个参数确实是 self 形式时才当「自身」，否则是关联函数（如 new(seed: u64)），
    // 绝不能凭空加 &self、更不能把真参数丢掉。
    if (ps.length && /^&mut\s+self$/.test(ps[0].trim())) { recv = 'mutref'; rest = ps.slice(1); }
    else if (ps.length && /^&self$/.test(ps[0].trim())) { recv = 'ref'; rest = ps.slice(1); }
    else if (ps.length && /^self$/.test(ps[0].trim())) { recv = 'ref'; rest = ps.slice(1); }
    var extra = paramNodes(rest.join(','));
    if (!extra) return null;
    var ret = fh.ret;
    var o = nb('rs_method', { NAME: fh.name, RECEIVER: recv, RET: ret,
                              PUB: fh.pub ? 'TRUE' : 'FALSE' });
    var body = chain(statements(hb.body, ctx, ret));
    if (body) o.inputs = { DO: V(body) };
    if (extra.length) { o.inputs = o.inputs || {}; o.inputs.EXTRA = V(chain(extra)); }
    if (hd.header.length) o.fields.NOTE = hd.header.join('\n');
    return o;
  }

  /** 一个顶层段 → 一组顶层积木（头部注释单独成小块，本体尽量拆成中文积木）。 */
  function items(seg, ctx) {
    ctx.items++;
    var hd = splitHeader(seg);
    if (hd.unsafe) return [rawItem(ctx, seg)];
    var notes = [], derives = [], docs = [];
    hd.header.forEach(function (l) {
      if (/^\/\/!/.test(l)) { docs.push(l); return; }
      var dm = /^#\[derive\(([\s\S]*)\)\]$/.exec(l);
      if (dm) derives.push(dm[1].trim());
      else notes.push(l);
    });
    var s = hd.body, hb = headBody(s), out = null;

    // 文件头声明：//! 说明 / use / mod / const 都有专门积木，不再退化成原样块。
    // use 路径里的 { } 会被 headBody 误当成代码块，所以必须在 hb 判断之前认。
    var um = /^use\s+([\s\S]+?)\s*;\s*$/.exec(s);
    if (um) out = [nb('rs_use', { PATH: um[1].trim() })];
    if (!hb && !out) {
      var mm = /^mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;\s*$/.exec(s);
      if (mm) out = [nb('rs_mod', { NAME: mm[1] })];
      var cm = /^const\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([^=]+?)\s*=\s*([\s\S]+?)\s*;\s*$/.exec(s);
      if (cm && DECL_TYPES().indexOf(cm[2].trim()) >= 0) {
        out = [nb('rs_const', { NAME: cm[1], TYPE: cm[2].trim(), VALUE: cm[3].trim() })];
      }
      var us = !out && /^(pub\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)\s*;\s*$/.exec(s);
      if (us) out = [nb('rs_struct', { NAME: us[2],
                                       PUB: us[1] ? 'TRUE' : 'FALSE', DERIVE: '' })];
      var ta = !out && /^(pub\s+)?type\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*([\s\S]+?)\s*;\s*$/.exec(s);
      if (ta) out = [nb('rs_type_alias', { NAME: ta[2], TARGET: ta[3].trim(),
                                           PUB: ta[1] ? 'TRUE' : 'FALSE' })];
    }

    if (hb) {
      if (/^fn\s+main\s*\(/.test(hb.head)) {
        var mo = nb('rs_main');
        var mb = chain(statements(hb.body, ctx, 'none'));
        if (mb) mo.inputs = { DO: V(mb) };
        out = [mo];
      }
      var fh = out ? null : parseFnHead(hb.head);
      if (fh && RETS().indexOf(fh.ret) >= 0 && paramNodes(fh.params)) {
        var ret = fh.ret, ps = paramNodes(fh.params);
        var fo = nb('rs_fn', { NAME: fh.name, RET: ret,
                               PUB: fh.pub ? 'TRUE' : 'FALSE' });
        var fb = chain(statements(hb.body, ctx, ret));
        if (fb) fo.inputs = { DO: V(fb) };
        if (ps.length) { fo.inputs = fo.inputs || {}; fo.inputs.PARAMS = V(chain(ps)); }
        out = [fo];
      }
      var stm = out ? null : /^(pub\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)$/.exec(hb.head);
      if (stm) {
        var okType = DECL_TYPES(), badField = false;
        // 字段之间的 /// 注释不能粘进字段定义（先整行剥掉；若原文有注释，
        // 顶层闸门会因无法逐字还原而自动退回原样块，保真优先）
        var cleanBody = hb.body.split('\n').filter(function (l) {
          return !/^\s*\/\//.test(l);
        }).join(' ');
        var fds = splitFields(cleanBody).map(function (p) {
          if (!p) return null;
          var d = /^(pub\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([\s\S]+)$/.exec(p.trim());
          if (!d || okType.indexOf(d[3].trim()) < 0) { badField = true; return null; }
          return nb('rs_field_def', { NAME: d[2], TYPE: d[3].trim(),
                                      PUB: d[1] ? 'TRUE' : 'FALSE' });
        }).filter(Boolean);
        if (!badField) {
          var so = nb('rs_struct', { NAME: stm[2],
                                     PUB: stm[1] ? 'TRUE' : 'FALSE',
                                     DERIVE: derives.length ? derives[0] : '' });
          if (fds.length) so.inputs = { FIELDS: V(chain(fds)) };
          out = [so];
        }
      }
      var en = out ? null : /^(pub\s+)?enum\s+([A-Za-z_][A-Za-z0-9_]*)$/.exec(hb.head);
      if (en) {
        out = [nb('rs_enum', { NAME: en[2], PUB: en[1] ? 'TRUE' : 'FALSE',
                               DERIVE: derives.length ? derives[0] : '',
                               BODY: hb.body.trim() })];
      }
      var tr = out ? null : /^(pub\s+)?trait\s+([A-Za-z_][A-Za-z0-9_]*)$/.exec(hb.head);
      if (tr) {
        var tb = hb.body.split('\n').map(function (l) { return l.trim(); })
          .filter(Boolean).join('\n');
        out = [nb('rs_trait', { NAME: tr[2], PUB: tr[1] ? 'TRUE' : 'FALSE', BODY: tb })];
      }
      var im = out ? null : /^impl\s+(?:([A-Za-z_][A-Za-z0-9_]*)\s+for\s+)?([A-Za-z_][A-Za-z0-9_]*)$/.exec(hb.head);
      if (im) {
        var ms = splitTop(hb.body).map(function (x) { return method(x, ctx); });
        // 只要有一个方法认不出（泛型 / 带注释等），整块 impl 原样保留
        if (ms.length && !ms.some(function (x) { return !x; })) {
          var io = nb('rs_impl', { NAME: im[2], TRAIT: im[1] || '' });
          io.inputs = { DO: V(chain(ms)) };
          out = [io];
        }
      }
    }
    if (!out) return [rawItem(ctx, seg)];
    if (notes.length) out[0].fields.NOTE = notes.join('\n');
    var all = docs.map(function (l) { return nb('rs_doc', { TEXT: l }); }).concat(out);
    return itemGuard(all, seg, ctx);
  }
  function rawItem(ctx, s) {
    ctx.raws++;
    var t = s.trim();
    return nb('rs_code_item', { CODE: t, LABEL: labelOf(t, 'item') });
  }

  /* ── 入口 ───────────────────────────────────────────────────── */

  function stripGeneratedHeader(code) {
    return String(code || '').split('\n').filter(function (line) {
      var t = line.trim();
      if (/^\/\/ ={10,}/.test(t)) return false;
      if (/^\/\/ FarShore-tool/.test(t)) return false;
      if (/^\/\/ 仅用标准库/.test(t)) return false;
      if (/^\/\/ 编译：/.test(t) || /^\/\/ 运行：/.test(t)) return false;
      if (/^#!\[allow\(/.test(t)) return false;  // 生成器自带，避免重复 crate 属性
      return true;
    }).join('\n');
  }

  function isWorkspaceJson(text) {
    try {
      var o = JSON.parse(String(text));
      return !!(o && o.blocks && Array.isArray(o.blocks.blocks));
    } catch (e) { return false; }
  }

  function rustToState(code) {
    uid = 0;
    var ctx = { items: 0, statements: 0, raws: 0, warnings: [] };
    var src = stripGeneratedHeader(code);
    collectExtras(src);
    var segs = splitTop(src), tops = [];
    segs.forEach(function (s) { tops = tops.concat(items(s, ctx)); });
    tops = tops.filter(Boolean);
    tops.forEach(function (b, i) { b.x = 30; b.y = 30 + i * 220; });
    var state = { blocks: { languageVersion: 0, blocks: tops }, variables: [] };
    if (ctx.raws) {
      ctx.warnings.push('有 ' + ctx.raws + ' 处 Rust 语法没认出，已用带中文标签的代码积木保留，代码不会丢。');
    }
    if (!tops.length) ctx.warnings.push('文件里没有可识别的 Rust 内容。');
    return { state: state, stats: { items: ctx.items, statements: ctx.statements, raws: ctx.raws },
             warnings: ctx.warnings };
  }

  var API = {
    rustToState: rustToState, isWorkspaceJson: isWorkspaceJson,
    // 供单测 / 扩展使用
    splitTop: splitTop, splitComma: splitComma, expr: expr,
    mask: mask, headBody: headBody, items: items, collectExtras: collectExtras,
    splitHeader: splitHeader, parseFnHead: parseFnHead
  };
  global.FSImport = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
