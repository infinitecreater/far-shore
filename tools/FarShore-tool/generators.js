/*!
 * generators.js — 积木 JSON -> 【普通 Rust】源码 + 校验
 *
 * 目标：产出独立、可编译、只用标准库的 Rust 文件。
 *   · 不引用 crate:: / World / Command / DaySystem / hash64 / Suite / 任何外部 crate
 *   · 不加游戏框架的护栏（没有 f32::EPSILON、没有 1e-4 容差、没有 tick 预算、没有 TODO(P2)）
 *   · 就是普通 Rust：fn / struct / impl / let / if / for / while / println! / vec! / format!
 *
 * 只读 Blockly.serialization.workspaces.save() 的纯 JSON，不碰 Blockly 对象，
 * 因此可在 Node 里单测：node tests/run.js
 *
 * 同时兼容两代积木：
 *   · 新版：参数 / 字段 / 列表项 / 文本片段都是子积木（用户不用写 Rust 语法）
 *   · 旧版：PARAMS / EXTRA / FIELDS / ITEMS 是文本框（旧工作区、旧测试仍可生成）
 *
 * 扩展点 2：加一种积木 = val() 或 stmt() 加一个 case + validate() 加检查。
 */
(function (global) {
  'use strict';

  var VALUE_RE = /^rs_(number|int|bool|text|var|arith|compare|logic|not|call_expr|vec|cast|format|len|struct_lit|raw|field_get|join)$/;
  var ITEM_RE  = /^rs_(main|fn|struct|impl|item_raw|code_item|mod|use|doc|const|trait|type_alias|enum)$/;
  var HELPER_RE = /^rs_(param|field_def|field_set|item|join_text|join_value)$/;
  var NUMERIC  = { f64: 1, i32: 1, u32: 1, usize: 1 };

  /* ── 小工具 ─────────────────────────────────────────────────── */

  function sv(f, k, d) {
    var v = f[k];
    return (v === undefined || v === null) ? d : String(v).trim();
  }
  function raw(f, k, d) {
    var v = f[k];
    return (v === undefined || v === null) ? d : String(v);
  }
  function rs(s) {
    return '"' + String(s == null ? '' : s)
      .replace(/\\/g, '\\\\').replace(/"/g, '\\"')
      .replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t') + '"';
  }
  function num(x) {
    var v = Number(x);
    if (!isFinite(v)) return '0.0f64';
    var s = String(parseFloat(v.toFixed(6)));
    if (!/[.eE]/.test(s)) s += '.0';
    return s + 'f64';
  }
  function intOf(x, d) {
    var v = Math.round(Number(x));
    return isFinite(v) ? v : d;
  }
  function isIdent(s) { return /^[A-Za-z_][A-Za-z0-9_]*$/.test(s); }
  function isPath(s)  { return /^[A-Za-z_][A-Za-z0-9_!]*(?:\.[A-Za-z_][A-Za-z0-9_!]*)*$/.test(s); }
  function truthy(v)  { return v === true || String(v).toUpperCase() === 'TRUE'; }
  function uniq(a)    { return a.filter(function (e, i, arr) { return arr.indexOf(e) === i; }); }
  function splitFields(s) {
    return String(s || '').split(/[,\n]/).map(function (x) { return x.trim().replace(/,$/, '').trim(); })
      .filter(Boolean);
  }

  function topBlocks(state) {
    var out = [];
    var list = (state && state.blocks && state.blocks.blocks) || [];
    for (var i = 0; i < list.length; i++) {
      var cur = list[i], seen = new Set();
      while (cur && !seen.has(cur)) {
        seen.add(cur); out.push(cur);
        cur = cur.next && cur.next.block;
      }
    }
    return out;
  }
  function chainNodes(node) {
    var out = [], seen = new Set();
    while (node && !seen.has(node)) {
      seen.add(node); out.push(node);
      node = node.next && node.next.block;
    }
    return out;
  }
  function allBlocks(state) {
    var out = [], seen = new Set();
    function walk(n) {
      if (!n || typeof n !== 'object' || seen.has(n)) return;
      seen.add(n); out.push(n);
      if (n.inputs) Object.keys(n.inputs).forEach(function (k) {
        var v = n.inputs[k]; walk(v && (v.block || v.shadow));
      });
      walk(n.next && n.next.block);
    }
    ((state && state.blocks && state.blocks.blocks) || []).forEach(walk);
    return out;
  }
  function inp(node, name) {
    var i = node && node.inputs && node.inputs[name];
    return i ? (i.block || i.shadow) : null;
  }
  function L(ind, s) { return ind + s; }

  function newCtx() {
    return {
      errors: [], warnings: [], hints: {},
      vars: {}, currentRet: 'none', inLoop: false, implName: '',
      structs: {}, seenNames: {}, mains: 0,
      counts: { mains: 0, fns: 0, structs: 0, impls: 0, methods: 0 }
    };
  }

  /* ── 新版子积木 -> Rust 语法片段 ─────────────────────────────── */

  /** 「参数」子积木链 -> "a: f64, b: i32" */
  function paramText(node, slot, ctx) {
    var nodes = chainNodes(inp(node, slot)), out = [];
    nodes.forEach(function (p) {
      if (p.type !== 'rs_param') {
        ctx.errors.push('「参数」槽里只能放「参数」积木，发现 ' + p.type);
        return;
      }
      var f = p.fields || {}, n = sv(f, 'NAME', ''), t = sv(f, 'TYPE', 'f64');
      if (!isIdent(n)) ctx.errors.push('参数名非法：' + rs(n));
      out.push(n + ': ' + t);
    });
    return out.join(', ');
  }
  /** 「字段」子积木链 -> ["x: f64", ...] */
  function fieldDefs(node, ctx) {
    var nodes = chainNodes(inp(node, 'FIELDS')), out = [];
    nodes.forEach(function (p) {
      if (p.type !== 'rs_field_def') {
        ctx.errors.push('「字段」槽里只能放「字段」积木，发现 ' + p.type);
        return;
      }
      var f = p.fields || {}, n = sv(f, 'NAME', ''), t = sv(f, 'TYPE', 'f64');
      if (!isIdent(n)) ctx.errors.push('字段名非法：' + rs(n));
      out.push((truthy(f.PUB) ? 'pub ' : '') + n + ': ' + t);
    });
    return out;
  }
  /** 旧版文本框兜底：让旧工作区 / 旧测试不用迁移也能生成 */
  function withLegacyParams(node, ctx, slot, legacyField) {
    var txt = paramText(node, slot, ctx);
    if (!txt && (node.fields || {})[legacyField] !== undefined) {
      txt = raw(node.fields, legacyField, '').trim();
    }
    return txt;
  }

  /* ── 类型辅助：只做「保证能编译」的最小检查 ─────────────────── */

  function asType(v, target, ctx, label) {
    if (target === 'auto' || target === '?' || v.t === '?') return v.s;
    if (v.t === target) return v.s;
    if (target === 'f64' && NUMERIC[v.t]) return '((' + v.s + ') as f64)';
    if (target === 'i32' && NUMERIC[v.t]) return '((' + v.s + ') as i32)';
    if (target === 'String' && v.t === 'String') return v.s;
    ctx.errors.push(label + '：需要 ' + target + '，实际 ' + (v.t === '?' ? '未知' : v.t));
    return v.s;
  }
  function numericPair(a, b, ctx, label) {
    [a, b].forEach(function (v) {
      if (!NUMERIC[v.t] && v.t !== '?') {
        ctx.errors.push(label + ' 的操作数不是数字（' + v.t + '）');
      }
    });
    var as = a.s, bs = b.s, ta = a.t, tb = b.t;
    if (NUMERIC[ta] && NUMERIC[tb] && (ta === 'f64') !== (tb === 'f64')) {
      if (ta !== 'f64') { as = '((' + as + ') as f64)'; ta = 'f64'; }
      else { bs = '((' + bs + ') as f64)'; tb = 'f64'; }
    }
    var t = (ta === 'f64' || tb === 'f64') ? 'f64'
      : (NUMERIC[ta] && NUMERIC[tb] ? ta : '?');
    return { a: as, b: bs, t: t };
  }
  function boolish(v, ctx, label) {
    if (v.t !== 'bool' && v.t !== '?') {
      ctx.errors.push(label + ' 需要 bool，实际 ' + v.t);
    }
    return v.s;
  }

  /* ── 表达式 ─────────────────────────────────────────────────── */

  function val(node, ctx) {
    if (!node) {
      ctx.warnings.push('有空的表达式输入，已按 0.0f64 处理');
      return { s: '0.0f64', t: 'f64' };
    }
    var f = node.fields || {};
    switch (node.type) {
      case 'rs_number': return { s: num(f.NUM), t: 'f64' };
      case 'rs_int':    return { s: intOf(f.NUM, 0) + 'i32', t: 'i32' };
      case 'rs_bool':   return { s: sv(f, 'BOOL', 'TRUE') === 'FALSE' ? 'false' : 'true', t: 'bool' };
      case 'rs_text':   return { s: 'String::from(' + rs(raw(f, 'TEXT', '')) + ')', t: 'String' };

      case 'rs_code_value':
      case 'rs_raw': {
        var code = raw(f, 'CODE', '').trim();
        if (!code) {
          ctx.warnings.push('「代码表达式」为空，已按 0.0f64 处理');
          return { s: '0.0f64', t: 'f64' };
        }
        return { s: code, t: '?' };
      }

      case 'rs_var': {
        var k = sv(f, 'NAME', '');
        if (!isIdent(k)) ctx.errors.push('变量名非法：' + rs(k));
        var d = ctx.vars[k];
        if (!d) {
          ctx.warnings.push('变量 ' + k + ' 可能未声明，生成的代码需自行确认');
          return { s: k, t: '?' };
        }
        return { s: k, t: d.t || '?' };
      }

      case 'rs_field_get': {
        var gv = val(inp(node, 'VALUE'), ctx);
        var gname = sv(f, 'NAME', '');
        if (!isIdent(gname)) ctx.errors.push('字段名非法：' + rs(gname));
        return { s: '(' + gv.s + ').' + gname, t: '?' };
      }

      case 'rs_arith': {
        var a = val(inp(node, 'A'), ctx), b = val(inp(node, 'B'), ctx);
        var p = numericPair(a, b, ctx, '四则运算');
        var ops = { ADD: '+', SUB: '-', MUL: '*', DIV: '/', REM: '%' };
        var op = sv(f, 'OP', 'ADD');
        return { s: '((' + p.a + ') ' + (ops[op] || '+') + ' (' + p.b + '))', t: p.t };
      }

      case 'rs_compare': {
        var ca = val(inp(node, 'A'), ctx), cb = val(inp(node, 'B'), ctx);
        var cop = sv(f, 'OP', 'LT');
        var eq = (cop === 'EQ' || cop === 'NEQ');
        if (eq) {
          if (ca.t !== '?' && cb.t !== '?' && ca.t !== cb.t && !(NUMERIC[ca.t] && NUMERIC[cb.t])) {
            ctx.errors.push('相等比较两侧类型不同：' + ca.t + ' vs ' + cb.t);
          }
          if (NUMERIC[ca.t] && NUMERIC[cb.t] && ca.t !== cb.t) {
            if (ca.t !== 'f64') { ca.s = '((' + ca.s + ') as f64)'; ca.t = 'f64'; }
            else { cb.s = '((' + cb.s + ') as f64)'; cb.t = 'f64'; }
          }
        } else {
          [ca, cb].forEach(function (v) {
            if (!NUMERIC[v.t] && v.t !== '?') ctx.errors.push('大小比较的操作数不是数字（' + v.t + '）');
          });
          if (NUMERIC[ca.t] && NUMERIC[cb.t] && ca.t !== cb.t) {
            if (ca.t !== 'f64') { ca.s = '((' + ca.s + ') as f64)'; ca.t = 'f64'; }
            else { cb.s = '((' + cb.s + ') as f64)'; cb.t = 'f64'; }
          }
        }
        var cops = { LT: '<', LE: '<=', GT: '>', GE: '>=', EQ: '==', NEQ: '!=' };
        return { s: '((' + ca.s + ') ' + (cops[cop] || '<') + ' (' + cb.s + '))', t: 'bool' };
      }

      case 'rs_logic': {
        var la = val(inp(node, 'A'), ctx), lb = val(inp(node, 'B'), ctx);
        var ls = boolish(la, ctx, '逻辑运算左侧'), lsb = boolish(lb, ctx, '逻辑运算右侧');
        return { s: '((' + ls + ') ' + (sv(f, 'OP', 'AND') === 'OR' ? '||' : '&&') + ' (' + lsb + '))', t: 'bool' };
      }
      case 'rs_not':
        return { s: '(!(' + boolish(val(inp(node, 'A'), ctx), ctx, '逻辑非') + '))', t: 'bool' };

      case 'rs_cast': {
        var cv = val(inp(node, 'VALUE'), ctx);
        var to = sv(f, 'TO', 'f64');
        if (cv.t === 'String' || cv.t === 'bool' || /^Vec/.test(cv.t)) {
          ctx.errors.push('不能把 ' + cv.t + ' 用 as 转成 ' + to);
        }
        return { s: '((' + cv.s + ') as ' + to + ')', t: to };
      }

      case 'rs_call_expr': {
        var cn = sv(f, 'NAME', '');
        if (!isPath(cn)) ctx.errors.push('调用名非法：' + rs(cn));
        return { s: cn + '(' + raw(f, 'ARGS', '').trim() + ')', t: '?' };
      }

      case 'rs_vec': {
        var vt = sv(f, 'TYPE', 'f64');
        var itemNodes = chainNodes(inp(node, 'ITEMS'));
        var elems = itemNodes.map(function (it) {
          if (it.type !== 'rs_item') {
            ctx.errors.push('「列表」里只能放「一项」积木，发现 ' + it.type);
            return '0.0f64';
          }
          return asType(val(inp(it, 'VALUE'), ctx), vt, ctx, '列表元素');
        });
        // 旧版：ITEMS 是文本框
        if (!elems.length && f.ITEMS !== undefined) {
          var legacyItems = raw(f, 'ITEMS', '').trim();
          if (legacyItems) return { s: 'vec![' + legacyItems + ']', t: 'Vec<' + vt + '>' };
        }
        if (!elems.length) return { s: 'Vec::<' + vt + '>::new()', t: 'Vec<' + vt + '>' };
        return { s: 'vec![' + elems.join(', ') + ']', t: 'Vec<' + vt + '>' };
      }

      case 'rs_struct_lit': {
        var sn = sv(f, 'NAME', '');
        if (!isIdent(sn)) ctx.errors.push('结构体名非法：' + rs(sn));
        if (!ctx.structs[sn]) ctx.warnings.push('结构体 ' + sn + ' 未在本工作区定义，编译前请确认');
        var setNodes = chainNodes(inp(node, 'FIELDS'));
        var parts = setNodes.map(function (s) {
          if (s.type !== 'rs_field_set') {
            ctx.errors.push('「字段值」槽里只能放「字段 = 值」积木，发现 ' + s.type);
            return '';
          }
          var sf = s.fields || {}, fn = sv(sf, 'NAME', '');
          if (!isIdent(fn)) ctx.errors.push('字段名非法：' + rs(fn));
          return fn + ': ' + val(inp(s, 'VALUE'), ctx).s;
        }).filter(Boolean);
        // 旧版：FIELDS 是文本框
        if (!parts.length && f.FIELDS !== undefined) {
          parts = splitFields(raw(f, 'FIELDS', ''));
        }
        return { s: sn + ' { ' + parts.join(', ') + ' }', t: sn };
      }

      case 'rs_join': {
        var partNodes = chainNodes(inp(node, 'PARTS'));
        var fmt = '', args = [];
        partNodes.forEach(function (p) {
          if (p.type === 'rs_join_text') {
            fmt += raw(p.fields || {}, 'TEXT', '').replace(/\{/g, '{{').replace(/\}/g, '}}');
          } else if (p.type === 'rs_join_value') {
            var pv = val(inp(p, 'VALUE'), ctx);
            // 数字 / 文本 / 真假用 {} 原样显示；其余（列表等）用 {:?} 调试显示
            var spec = (pv.t === 'String' || pv.t === 'bool' || NUMERIC[pv.t]) ? '{}' : '{:?}';
            fmt += spec;
            args.push(pv.s);
          } else {
            ctx.warnings.push('「拼接文本」里发现未知片段 ' + p.type + '，已跳过');
          }
        });
        return { s: 'format!(' + rs(fmt) + (args.length ? ', ' + args.join(', ') : '') + ')', t: 'String' };
      }

      case 'rs_format': {
        var fmt2 = raw(f, 'FMT', ''), args2 = raw(f, 'ARGS', '').trim();
        if (/\{/.test(fmt2) && !args2) {
          ctx.warnings.push('格式化文本模板里有 {} 但参数为空，生成的代码可能编译失败');
        }
        return { s: 'format!(' + rs(fmt2) + (args2 ? ', ' + args2 : '') + ')', t: 'String' };
      }

      case 'rs_len': {
        var lv = val(inp(node, 'VALUE'), ctx);
        if (lv.t !== '?' && lv.t !== 'String' && !/^Vec/.test(lv.t) && NUMERIC[lv.t]) {
          // 数字上取长度才会编译失败；数组切片 / &[T] 之类的 .len() 是合法 Rust，
          // 「打开项目」反向导入时经常遇到，别误报成错误。
          ctx.errors.push('.len() 的操作数应是 Vec / String，实际 ' + lv.t);
        }
        return { s: '((' + lv.s + ').len() as f64)', t: 'f64' };
      }

      default:
        ctx.warnings.push('未知的值积木 ' + node.type + '，已按 0.0f64 处理');
        return { s: '0.0f64', t: 'f64' };
    }
  }

  /* ── 语句 ───────────────────────────────────────────────────── */

  function stmtChain(node, ctx, ind) {
    var lines = [];
    chainNodes(node).forEach(function (n) { lines = lines.concat(stmt(n, ctx, ind)); });
    return lines;
  }

  function stmt(node, ctx, ind) {
    var f = node.fields || {};
    switch (node.type) {
      case 'rs_if': {
        var cond = boolish(val(inp(node, 'COND'), ctx), ctx, 'if 条件');
        var out = [L(ind, 'if ' + cond + ' {')];
        out = out.concat(stmtChain(inp(node, 'DO'), ctx, ind + '    '));
        var els = inp(node, 'ELSE');
        if (els) {
          out.push(L(ind, '} else {'));
          out = out.concat(stmtChain(els, ctx, ind + '    '));
        }
        out.push(L(ind, '}'));
        return out;
      }

      case 'rs_for': {
        var v = sv(f, 'VAR', 'i');
        if (!isIdent(v)) ctx.errors.push('循环变量非法：' + rs(v));
        var s = intOf(f.START, 0), e = intOf(f.END, 10), step = Math.max(1, intOf(f.STEP, 1));
        if (s >= e) ctx.warnings.push('循环区间 ' + s + '..' + e + ' 为空，循环体不会执行');
        var range = step > 1 ? '(' + s + '..' + e + ').step_by(' + step + ')' : s + '..' + e;
        ctx.vars[v] = { t: 'i32', mut: false };
        var prev = ctx.inLoop; ctx.inLoop = true;
        var out = [L(ind, 'for ' + v + ' in ' + range + ' {')]
          .concat(stmtChain(inp(node, 'DO'), ctx, ind + '    '), [L(ind, '}')]);
        ctx.inLoop = prev;
        return out;
      }

      case 'rs_for_each': {
        var fv = sv(f, 'VAR', 'x');
        if (!isIdent(fv)) ctx.errors.push('循环变量非法：' + rs(fv));
        var it = val(inp(node, 'ITER'), ctx);
        if (it.t !== '?' && !/^Vec/.test(it.t)) {
          ctx.errors.push('「遍历」需要可迭代值（列表），实际 ' + it.t);
        }
        ctx.vars[fv] = { t: '?', mut: false };
        var prev2 = ctx.inLoop; ctx.inLoop = true;
        var out2 = [L(ind, 'for ' + fv + ' in ' + it.s + ' {')]
          .concat(stmtChain(inp(node, 'DO'), ctx, ind + '    '), [L(ind, '}')]);
        ctx.inLoop = prev2;
        return out2;
      }

      case 'rs_while': {
        var wc = boolish(val(inp(node, 'COND'), ctx), ctx, 'while 条件');
        var prev3 = ctx.inLoop; ctx.inLoop = true;
        var out3 = [L(ind, 'while ' + wc + ' {')]
          .concat(stmtChain(inp(node, 'DO'), ctx, ind + '    '), [L(ind, '}')]);
        ctx.inLoop = prev3;
        return out3;
      }

      case 'rs_break':
        if (!ctx.inLoop) ctx.errors.push('「跳出循环」放在了循环外，Rust 会编译失败');
        return [L(ind, 'break;')];
      case 'rs_continue':
        if (!ctx.inLoop) ctx.errors.push('「进入下一轮」放在了循环外，Rust 会编译失败');
        return [L(ind, 'continue;')];

      case 'rs_return': {
        // MODE 缺省 = 自动（兼容旧积木）：有值输入就返回值，没有就 return;
        var mode = f.MODE === undefined ? 'auto' : sv(f, 'MODE', 'val');
        var rv = mode === 'void' ? null : inp(node, 'VALUE');
        if (ctx.currentRet !== 'none' && !rv) {
          ctx.errors.push('函数声明了返回值 ' + ctx.currentRet + '，返回必须带一个值');
        }
        if (rv) {
          var v = val(rv, ctx);
          if (ctx.currentRet === 'none') {
            ctx.errors.push('无返回值的函数里返回不能带值');
            return [L(ind, 'return ' + v.s + ';')];
          }
          return [L(ind, 'return ' + asType(v, ctx.currentRet, ctx, 'return') + ';')];
        }
        return [L(ind, 'return;')];
      }

      case 'rs_let': {
        var ln = sv(f, 'NAME', '');
        if (!isIdent(ln)) ctx.errors.push('变量名非法：' + rs(ln));
        var isMut = truthy(f.MUT);
        var target = sv(f, 'TYPE', 'auto');
        var lv = val(inp(node, 'VALUE'), ctx);
        var code = asType(lv, target, ctx, 'let ' + ln);
        ctx.vars[ln] = { t: target === 'auto' ? lv.t : target, mut: isMut };
        return [L(ind, 'let ' + (isMut ? 'mut ' : '') + ln +
          (target === 'auto' ? '' : ': ' + target) + ' = ' + code + ';')];
      }

      case 'rs_assign': {
        var an = sv(f, 'NAME', '');
        if (!isPath(an)) ctx.errors.push('赋值目标非法：' + rs(an));
        var decl = an.indexOf('.') >= 0 ? null : ctx.vars[an];
        if (an.indexOf('.') < 0 && !decl) ctx.errors.push('变量 ' + an + ' 未声明');
        if (decl && !decl.mut) ctx.errors.push('变量 ' + an + ' 建的时候没勾「可修改」，不能重新赋值');
        var av = val(inp(node, 'VALUE'), ctx);
        var acode = decl ? asType(av, decl.t, ctx, '赋值 ' + an) : av.s;
        var aop = { set: '=', add: '+=', sub: '-=', mul: '*=', div: '/=' }[sv(f, 'OP', 'set')] || '=';
        return [L(ind, an + ' ' + aop + ' ' + acode + ';')];
      }

      case 'rs_print': {
        var label = raw(f, 'LABEL', '');
        var pv = inp(node, 'VALUE');
        if (!pv) return [L(ind, 'println!(' + rs(label) + ');')];
        var v = val(pv, ctx);
        // 文本用 {} 原样显示；其它类型用 {:?}（Debug 能覆盖数字 / 列表 / 结构体）
        var spec = v.t === 'String' ? '{}' : '{:?}';
        return [L(ind, label
          ? 'println!("{} ' + spec + '", ' + rs(label) + ', ' + v.s + ');'
          : 'println!("' + spec + '", ' + v.s + ');')];
      }

      case 'rs_assert':
        return [L(ind, 'assert!(' + boolish(val(inp(node, 'COND'), ctx), ctx, 'assert!') + ');')];

      case 'rs_call': {
        var cn2 = sv(f, 'NAME', '');
        if (!isPath(cn2)) ctx.errors.push('调用名非法：' + rs(cn2));
        return [L(ind, cn2 + '(' + raw(f, 'ARGS', '').trim() + ');')];
      }

      case 'rs_comment':
        return [L(ind, '// ' + raw(f, 'TEXT', '').replace(/\r?\n/g, ' '))];

      case 'rs_code_stmt':
      case 'rs_stmt_raw': {
        // 复杂语句：代码可直接编辑，生成时原样写回
        var sr = raw(f, 'CODE', '').replace(/\s+$/, '');
        return sr ? sr.split('\n').map(function (line) { return ind + line; }) : [];
      }

      default:
        if (ITEM_RE.test(node.type) || node.type === 'rs_method') {
          ctx.errors.push(node.type + ' 是顶层/方法积木，不能放进函数体：请放到最外层，或放进「为 X 添加方法」里');
        } else if (HELPER_RE.test(node.type)) {
          ctx.errors.push(node.type + ' 是参数/字段/列表项/片段积木，只能放进对应的槽里，不能当语句用');
        } else {
          ctx.warnings.push('未知的语句积木 ' + node.type + '，已跳过');
        }
        return [];
    }
  }

  /* ── 顶层 item ──────────────────────────────────────────────── */

  function parseParams(text, ctx) {
    String(text || '').split(',').forEach(function (part) {
      var p = part.trim();
      if (!p) return;
      var m = p.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.+)$/);
      if (!m) { ctx.errors.push('参数格式应为 name: type —— ' + rs(p)); return; }
      ctx.vars[m[1]] = { t: m[2].trim(), mut: false };
    });
  }
  function withScope(ctx, ret, implName, paramsText, fn) {
    var saved = { vars: ctx.vars, ret: ctx.currentRet, loop: ctx.inLoop, impl: ctx.implName };
    ctx.vars = Object.create(null);
    ctx.currentRet = ret;
    ctx.inLoop = false;
    ctx.implName = implName || '';
    if (implName) ctx.vars.self = { t: implName, mut: true };
    parseParams(paramsText, ctx);
    var out = fn();
    ctx.vars = saved.vars; ctx.currentRet = saved.ret;
    ctx.inLoop = saved.loop; ctx.implName = saved.impl;
    return out;
  }
  function defaultVal(ret) {
    if (/^Vec</.test(ret)) return 'Vec::new()';
    return { f64: '0.0f64', i32: '0i32', u32: '0u32', usize: '0usize',
             bool: 'false', String: 'String::new()' }[ret] || '()';
  }
  function fnBody(node, ctx, ind, ret, implName, paramsText) {
    return withScope(ctx, ret, implName, paramsText, function () {
      var lines = stmtChain(inp(node, 'DO'), ctx, ind + '    ');
      var bodyNodes = chainNodes(inp(node, 'DO'));
      // 末尾已有 return 时不再补默认尾表达式（return 是 ! 类型，rustc 能正确推断）。
      if (ret !== 'none' && !(bodyNodes.length && bodyNodes[bodyNodes.length - 1].type === 'rs_return')) {
        lines.push(L(ind + '    ', defaultVal(ret)));
      }
      return lines;
    });
  }

  /** 积木上的「注释」字段：打开项目时保留 /// 文档注释，手填时自动补 // */
  function noteLines(f, ind) {
    var n = sv(f, 'NOTE', '');
    if (!n) return [];
    return String(n).split('\n').map(function (l) {
      l = l.trim();
      if (!l) return L(ind, '');
      return L(ind, /^(\/\/|\/\*|#\[)/.test(l) ? l : '// ' + l);
    });
  }

  function itemOf(node, ctx, ind) {
    var f = node.fields || {};
    switch (node.type) {
      case 'rs_main': {
        ctx.counts.mains++;
        var body = fnBody(node, ctx, ind, 'none', '', '');
        return { kind: 'main', name: '__main',
          lines: noteLines(f, ind).concat([L(ind, 'fn main() {')], body, [L(ind, '}')]) };
      }
      case 'rs_fn': {
        var name = sv(f, 'NAME', '');
        if (!isIdent(name)) ctx.errors.push('函数名非法：' + rs(name));
        var params = withLegacyParams(node, ctx, 'PARAMS', 'PARAMS');
        var ret = sv(f, 'RET', 'none');
        var pub = truthy(f.PUB) ? 'pub ' : '';
        ctx.counts.fns++;
        var sig = pub + 'fn ' + name + '(' + params + ')' + (ret !== 'none' ? ' -> ' + ret : '');
        return { kind: 'fn', name: name,
          lines: noteLines(f, ind).concat([L(ind, sig + ' {')],
                 fnBody(node, ctx, ind, ret, '', params), [L(ind, '}')]) };
      }
      case 'rs_struct': {
        var sname = sv(f, 'NAME', '');
        if (!isIdent(sname)) ctx.errors.push('结构体名非法：' + rs(sname));
        if (!/^[A-Z]/.test(sname)) ctx.warnings.push('Rust 约定类型名用 PascalCase：' + sname);
        ctx.counts.structs++;
        var fields = fieldDefs(node, ctx);
        // 旧版：FIELDS 是文本框
        if (!fields.length && f.FIELDS !== undefined) fields = splitFields(raw(f, 'FIELDS', ''));
        fields.forEach(function (fd) {
          if (fd.indexOf(':') < 0) ctx.errors.push('结构体字段应为 name: type —— ' + rs(fd));
        });
        var pub = truthy(f.PUB) ? 'pub ' : '';
        var derive = sv(f, 'DERIVE', 'Debug, Clone');
        var out = noteLines(f, ind);
        // 单元结构体：struct Name; —— 没有字段槽时不要生成 { }
        if (!fields.length && f.FIELDS === undefined) {
          out.push(L(ind, pub + 'struct ' + sname + ';'));
          return { kind: 'struct', name: sname, lines: out };
        }
        if (derive) out.push(L(ind, '#[derive(' + derive + ')]'));
        out.push(L(ind, pub + 'struct ' + sname + ' {'));
        fields.forEach(function (fd, i) {
          out.push(L(ind + '    ', fd + (i < fields.length - 1 ? ',' : '')));
        });
        out.push(L(ind, '}'));
        return { kind: 'struct', name: sname, lines: out };
      }
      case 'rs_impl': {
        var iname = sv(f, 'NAME', '');
        if (!isIdent(iname)) ctx.errors.push('impl 目标非法：' + rs(iname));
        if (!ctx.structs[iname]) {
          ctx.warnings.push('impl ' + iname + ' 对应的结构体未在本工作区定义，编译前请确认');
        }
        ctx.counts.impls++;
        var nodes = chainNodes(inp(node, 'DO'));
        nodes.forEach(function (m) {
          if (m.type !== 'rs_method') ctx.errors.push('「为 X 添加方法」里只能放「方法」积木，发现 ' + m.type);
        });
        var trait = sv(f, 'TRAIT', '').trim();
        var implHead = 'impl ' + (trait ? trait + ' for ' : '') + iname + ' {';
        var lines = noteLines(f, ind).concat([L(ind, implHead)]);
        var seenM = {};
        nodes.filter(function (m) { return m.type === 'rs_method'; }).forEach(function (m) {
          var mf = m.fields || {};
          var mname = sv(mf, 'NAME', '');
          if (!isIdent(mname)) ctx.errors.push('方法名非法：' + rs(mname));
          if (seenM[mname]) ctx.errors.push('impl ' + iname + ' 里方法名重复：' + mname);
          seenM[mname] = 1;
          ctx.counts.methods++;
          var rv = sv(mf, 'RECEIVER', 'ref');
          var recv = rv === 'mutref' ? '&mut self' : (rv === 'none' ? '' : '&self');
          var extra = withLegacyParams(m, ctx, 'EXTRA', 'EXTRA');
          var mret = sv(mf, 'RET', 'none');
          var mpub = truthy(mf.PUB) ? 'pub ' : '';
          var args = recv + (extra ? (recv ? ', ' : '') + extra : '');
          var msig = mpub + 'fn ' + mname + '(' + args + ')' +
            (mret !== 'none' ? ' -> ' + mret : '');
          lines = lines.concat(noteLines(mf, ind + '    '), [L(ind + '    ', msig + ' {')]);
          lines = lines.concat(fnBody(m, ctx, ind + '    ', mret, iname, extra));
          lines.push(L(ind + '    ', '}'));
        });
        lines.push(L(ind, '}'));
        return { kind: 'impl', name: iname, lines: lines };
      }
      case 'rs_doc': {
        var t = raw(f, 'TEXT', '');
        var ls = String(t).split('\n').map(function (l) {
          l = l.trim();
          return L(ind, !l ? '' : (/^\/\//.test(l) ? l : '// ' + l));
        });
        return { kind: 'raw', name: '__doc', lines: ls };
      }
      case 'rs_use': {
        var up = raw(f, 'PATH', '').trim().replace(/;$/, '');
        if (!up) { ctx.errors.push('「引入」积木的路径不能为空'); return null; }
        return { kind: 'raw', name: '__use_' + up,
                 lines: [L(ind, 'use ' + up + ';')] };
      }
      case 'rs_mod': {
        var mn = sv(f, 'NAME', '');
        if (!isIdent(mn)) ctx.errors.push('模块名非法：' + rs(mn));
        return { kind: 'raw', name: '__mod_' + mn,
                 lines: [L(ind, 'mod ' + mn + ';')] };
      }
      case 'rs_trait': {
        var tn = sv(f, 'NAME', '');
        if (!isIdent(tn)) ctx.errors.push('特征名非法：' + rs(tn));
        var tpub = truthy(f.PUB) ? 'pub ' : '';
        var body = raw(f, 'BODY', '');
        var tls = noteLines(f, ind).concat([L(ind, tpub + 'trait ' + tn + ' {')]);
        String(body).split('\n').forEach(function (l) {
          if (l.trim()) tls.push(L(ind + '    ', l.trim()));
        });
        tls.push(L(ind, '}'));
        return { kind: 'trait', name: tn, lines: tls };
      }
      case 'rs_enum': {
        var en = sv(f, 'NAME', '');
        if (!isIdent(en)) ctx.errors.push('枚举名非法：' + rs(en));
        var epub = truthy(f.PUB) ? 'pub ' : '';
        var ederive = sv(f, 'DERIVE', 'Debug, Clone');
        var els = noteLines(f, ind);
        if (ederive) els.push(L(ind, '#[derive(' + ederive + ')]'));
        els.push(L(ind, epub + 'enum ' + en + ' {'));
        String(raw(f, 'BODY', '')).split('\n').forEach(function (l) {
          if (l.trim()) els.push(L(ind + '    ', l.trim()));
        });
        els.push(L(ind, '}'));
        return { kind: 'enum', name: en, lines: els };
      }
      case 'rs_type_alias': {
        var an = sv(f, 'NAME', ''), at = raw(f, 'TARGET', '').trim();
        if (!isIdent(an)) ctx.errors.push('类型别名非法：' + rs(an));
        if (!at) ctx.errors.push('类型别名「' + an + '」的目标不能为空');
        var apub = truthy(f.PUB) ? 'pub ' : '';
        return { kind: 'raw', name: '__type_' + an,
                 lines: noteLines(f, ind).concat([L(ind, apub + 'type ' + an + ' = ' + at + ';')]) };
      }
      case 'rs_const': {
        var cn = sv(f, 'NAME', ''), ct = sv(f, 'TYPE', 'f64'), cv = raw(f, 'VALUE', '').trim();
        if (!isIdent(cn)) ctx.errors.push('常量名非法：' + rs(cn));
        if (!cv) ctx.errors.push('常量「' + cn + '」的值不能为空');
        return { kind: 'raw', name: '__const_' + cn,
                 lines: [L(ind, 'const ' + cn + ': ' + ct + ' = ' + cv + ';')] };
      }
      case 'rs_code_item':
      case 'rs_item_raw': {
        // 复杂顶层代码：代码可直接编辑，生成时原样写回
        var ir = raw(f, 'CODE', '').replace(/\s+$/, '');
        return ir ? { kind: 'raw', name: '__code', lines: ir.split('\n') } : null;
      }
      default:
        ctx.errors.push('顶层积木 ' + node.type + ' 不能直接放在最外层，请放进主程序 / 函数 / 方法里');
        return null;
    }
  }

  /* ── 组装 ───────────────────────────────────────────────────── */

  function build(state, ctx) {
    var tops = topBlocks(state);

    // 预扫描：收集 struct 名，供结构体字面量 / impl 校验
    tops.forEach(function (b) {
      if (b.type === 'rs_struct') {
        var n = sv(b.fields || {}, 'NAME', '');
        if (n) ctx.structs[n] = 1;
      }
    });

    var items = [];
    tops.forEach(function (b) {
      var it = itemOf(b, ctx, '');
      if (!it) return;
      items.push(it);
      if (b.type === 'rs_main') {
        ctx.mains++;
        if (ctx.mains > 1) ctx.errors.push('fn main() 只能有一个');
      } else if (b.type === 'rs_fn' || b.type === 'rs_struct') {
        var key = b.type + ':' + it.name;
        if (ctx.seenNames[key]) ctx.errors.push('顶层名称重复：' + it.name);
        ctx.seenNames[key] = 1;
      }
    });

    // 原样顶层代码（use / mod / const 等）排在最前，避免属性顺序问题
    var order = { raw: -1, struct: 0, impl: 1, fn: 2, main: 3 };
    items.sort(function (a, b) { return order[a.kind] - order[b.kind]; });

    var head = [
      '// ===============================================================',
      '// FarShore-tool — 生成的【普通 Rust】源码',
      '// 仅用标准库：不依赖 far-shore 引擎、不依赖任何外部 crate',
      '// 编译： rustc --edition 2021 generated.rs -o generated',
      '// 运行： ./generated   （Windows: generated.exe）',
      '// ===============================================================',
      '#![allow(dead_code, unused_variables, unused_mut, unreachable_code, unused_parens, unused_assignments)]',
      ''
    ];
    var sections = items.map(function (it) { return it.lines.join('\n'); });
    if (!ctx.mains) {
      ctx.warnings.push('工作区没有主程序，已自动补一个空入口，保证 rustc 直接可编译');
      sections.push('fn main() {}');
    }
    var rust = head.concat(sections.length ? [sections.join('\n\n')] : [], ['']).join('\n');
    return { rust: rust, counts: ctx.counts };
  }

  function generate(state) {
    var ctx = newCtx();
    var b = build(state, ctx);
    return { rust: b.rust, report: validate(state, ctx), counts: b.counts };
  }

  /** 校验：既不依赖浏览器，也能独立调用（会先跑一次生成以收集上下文）。 */
  function validate(state, genCtx) {
    var ctx = genCtx;
    if (!ctx) { ctx = newCtx(); build(state, ctx); }

    var errors = ctx.errors.slice(), warnings = ctx.warnings.slice();
    var blocks = allBlocks(state);
    var tops = topBlocks(state);
    var counts = {
      mains: 0, fns: 0, structs: 0, impls: 0, methods: 0,
      statements: 0, values: 0, helpers: 0
    };

    tops.forEach(function (b) {
      if (ITEM_RE.test(b.type)) {
        if (b.type === 'rs_main') counts.mains++;
        if (b.type === 'rs_fn') counts.fns++;
        if (b.type === 'rs_struct') counts.structs++;
        if (b.type === 'rs_impl') counts.impls++;
      }
    });
    blocks.forEach(function (b) {
      var f = b.fields || {};
      if (VALUE_RE.test(b.type)) counts.values++;
      else if (HELPER_RE.test(b.type)) counts.helpers++;
      else if (b.type === 'rs_method') counts.methods++;
      else if (!ITEM_RE.test(b.type)) counts.statements++;

      // 标准库没有 rand()；任何字段中出现都提示（不是错误，普通 Rust 不设禁令）
      Object.keys(f).forEach(function (k) {
        if (/\brand\s*\(/.test(String(f[k]))) {
          warnings.push('字段 ' + k + ' 里出现 rand()：标准库无此函数，需要外部 crate 才能编译');
        }
      });
      // 单独调用 validate 时也能拦住非法标识符
      if (b.type === 'rs_var' && !isIdent(sv(f, 'NAME', ''))) {
        errors.push('变量名非法：' + rs(sv(f, 'NAME', '')));
      }
      if (b.type === 'rs_let' && !isIdent(sv(f, 'NAME', ''))) {
        errors.push('变量名非法：' + rs(sv(f, 'NAME', '')));
      }
      if (b.type === 'rs_fn' && !isIdent(sv(f, 'NAME', ''))) {
        errors.push('函数名非法：' + rs(sv(f, 'NAME', '')));
      }
      // 空输入提示（只针对值输入；语句槽留空是正常的）
      if (b.inputs) Object.keys(b.inputs).forEach(function (k) {
        var v = b.inputs[k];
        if (v && !v.block && !v.shadow && /^(COND|A|B|VALUE|ITER)$/.test(k)) {
          warnings.push('积木 ' + b.type + ' 的 ' + k + ' 输入为空，已按默认值处理');
        }
      });
    });

    errors = uniq(errors); warnings = uniq(warnings);
    return {
      ok: errors.length === 0,
      errors: errors, warnings: warnings,
      counts: counts
    };
  }

  var API = {
    generate: generate, validate: validate, build: build,
    topBlocks: topBlocks, allBlocks: allBlocks,
    valueOf: function (n, ctx) { return val(n, ctx || newCtx()).s; },
    stmtOf: function (n, ctx) { return stmt(n, ctx || newCtx(), ''); },
    itemOf: function (n) { return itemOf(n, newCtx(), ''); },
    rs: rs, num: num, isIdent: isIdent, isPath: isPath
  };
  global.FSGen = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
