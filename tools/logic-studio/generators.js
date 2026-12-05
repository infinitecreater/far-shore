/*!
 * generators.js — 积木 JSON → Rust 游戏逻辑源码 + 校验。
 *
 * 只读 Blockly.serialization.workspaces.save() 的纯 JSON，不碰 Blockly 对象，
 * 因此可在 Node 里单测：node tests/run.js
 *
 * 生成的 Rust 严格对齐 framework demo / far-shore 的真实 API：
 *   World::{get, var, set_var, execute, snapshot}
 *   Command::{Set, Produce, AdvanceDay}
 *   DaySystem::{id, priority, tick}
 *   hash64(seed, day, id64(tag), seq) / Suite::add
 * 不使用 rand()、系统时间、文件 IO；所有写入走 Command 单一入口（§22）。
 *
 * 扩展点 2：加一种积木 = valueOf() 或 stmtOf() 里加一个 case + validate() 加检查。
 */
(function (global) {
  'use strict';

  var TICK_BUDGET = 10000; // §16 沙箱：10,000 操作/tick

  /* ── 小工具 ─────────────────────────────────────────────────── */

  function num(x) {
    var v = Number(x);
    if (!isFinite(v)) return '0f32';
    return String(parseFloat(v.toFixed(4))) + 'f32';
  }
  function intOf(x, d) {
    var v = Math.round(Number(x));
    return isFinite(v) ? v : d;
  }
  function sv(f, k, d) {
    var v = f[k];
    return (v === undefined || v === null) ? d : String(v).trim();
  }
  function rs(s) {
    return '"' + String(s == null ? '' : s)
      .replace(/\\/g, '\\\\').replace(/"/g, '\\"')
      .replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t') + '"';
  }
  /** 放进 format! 字符串字面量里的文本：额外转义 { } */
  function fmtText(s) {
    return rs(s).slice(1, -1).replace(/\{/g, '{{').replace(/\}/g, '}}');
  }
  function snake(s) {
    var v = String(s || '').toLowerCase().replace(/[^a-z0-9_]+/g, '_')
      .replace(/^_+|_+$/g, '');
    if (!v) return 'unnamed';
    if (/^[0-9]/.test(v)) v = '_' + v;
    return v;
  }
  function pascal(s) {
    var parts = String(s || '').split(/[^A-Za-z0-9]+/).filter(Boolean);
    var v = parts.length
      ? parts.map(function (p) { return p.charAt(0).toUpperCase() + p.slice(1); }).join('')
      : 'Unnamed';
    if (/^[0-9]/.test(v)) v = 'S' + v;
    return /System$/.test(v) ? v : v + 'System';
  }
  function isSnake(s) { return /^[a-z_][a-z0-9_]*$/.test(s); }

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
  function inp(node, name) {
    var i = node && node.inputs && node.inputs[name];
    return i ? (i.block || i.shadow) : null;
  }
  /** 深度遍历所有块（含 value / statement / next），用于校验。 */
  function allBlocks(state) {
    var out = [], seen = new Set();
    function walk(n) {
      if (!n || typeof n !== 'object' || seen.has(n)) return;
      seen.add(n);
      out.push(n);
      if (n.inputs) {
        Object.keys(n.inputs).forEach(function (k) {
          var v = n.inputs[k];
          walk(v && (v.block || v.shadow));
        });
      }
      walk(n.next && n.next.block);
    }
    (state && state.blocks && state.blocks.blocks || []).forEach(walk);
    return out;
  }

  /* ── 表达式 ─────────────────────────────────────────────────── */

  function valueOf(node, ctx) {
    if (!node) {
      ctx.warnings.push('有一个空的表达式输入，已按 0.0 处理');
      return '0f32';
    }
    var f = node.fields || {};
    switch (node.type) {
      case 'gl_number':
        return num(f.NUM);

      case 'gl_var': {
        var k = sv(f, 'KEY', '');
        if (!isSnake(k)) ctx.errors.push('变量 key 非法：' + rs(k));
        return 'w.var(' + rs(k) + ')';
      }
      case 'gl_stock': {
        var it = sv(f, 'ITEM', '');
        if (!isSnake(it)) ctx.errors.push('物品 id 非法：' + rs(it));
        return 'w.get(' + rs(it) + ')';
      }
      case 'gl_world': {
        var fld = sv(f, 'FIELD', 'day');
        if (fld === 'day') return '(w.day as f32)';
        if (fld === 'seed') return '(w.seed as f32)';
        if (fld === 'errors') return '(w.invariant_errors.len() as f32)';
        if (fld === 'battery') return 'w.var("battery_kwh")';
        return 'w.var("weather_coeff")';
      }
      case 'gl_sensor': {
        var s = snake(sv(f, 'SENSOR', 'sensor'));
        if (!ctx.hints.sensor) {
          ctx.hints.sensor = true;
          ctx.warnings.push('传感器值读的是 w.var("sensor_x")；P2 实现 §16 传感器后由引擎写入');
        }
        return 'w.var(' + rs('sensor_' + s) + ')';
      }
      case 'gl_hash': {
        var tag = sv(f, 'TAG', '');
        var n = Math.max(1, intOf(f.N, 100));
        if (!tag) ctx.warnings.push('确定性随机缺少 TAG，已用 "default"');
        ctx.refs.hash = true;
        ctx.hints.hash = true;
        return '(hash64(w.seed, w.day, id64(' + rs(tag || 'default') + '), 0) % ' + n + 'u64) as f32';
      }
      case 'gl_compare': {
        var a = valueOf(inp(node, 'A'), ctx);
        var b = valueOf(inp(node, 'B'), ctx);
        var op = sv(f, 'OP', 'LT');
        if (op === 'EQ' || op === 'NEQ') {
          ctx.hints.floatEq = true;
          return '((' + a + ') - (' + b + ')).abs() ' +
            (op === 'EQ' ? '<' : '>=') + ' 1e-4f32';
        }
        var ops = { LT: '<', LE: '<=', GT: '>', GE: '>=' };
        return '((' + a + ') ' + (ops[op] || '<') + ' (' + b + '))';
      }
      case 'gl_logic': {
        var la = valueOf(inp(node, 'A'), ctx);
        var lb = valueOf(inp(node, 'B'), ctx);
        return '((' + la + ') ' + (sv(f, 'OP', 'AND') === 'OR' ? '||' : '&&') + ' (' + lb + '))';
      }
      case 'gl_not':
        return '(!(' + valueOf(inp(node, 'A'), ctx) + '))';

      case 'gl_arith': {
        var x = valueOf(inp(node, 'A'), ctx);
        var y = valueOf(inp(node, 'B'), ctx);
        var o = sv(f, 'OP', 'ADD');
        if (o === 'DIV') {
          ctx.hints.div = true;
          return '((' + x + ') / ((' + y + ').max(f32::EPSILON)))';
        }
        var map = { ADD: '+', SUB: '-', MUL: '*' };
        return '((' + x + ') ' + (map[o] || '+') + ' (' + y + '))';
      }
      default:
        ctx.warnings.push('未知的值积木 ' + node.type + '，已按 0.0 处理');
        return '0f32';
    }
  }

  /* ── 语句 ───────────────────────────────────────────────────── */

  function stmtChain(node, ctx, ind) {
    var lines = [], seen = new Set();
    while (node && !seen.has(node)) {
      seen.add(node);
      lines = lines.concat(stmtOf(node, ctx, ind));
      node = node.next && node.next.block;
    }
    return lines;
  }
  function L(ind, s) { return ind + s; }

  function stmtOf(node, ctx, ind) {
    var f = node.fields || {};
    switch (node.type) {
      case 'gl_if': {
        var cond = valueOf(inp(node, 'COND'), ctx);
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
      case 'gl_repeat': {
        var n = Math.max(1, Math.min(TICK_BUDGET, intOf(f.N, 1)));
        ctx.budgetUsed += n;
        var prev = ctx.inLoop; ctx.inLoop = true;
        var out = [L(ind, 'for _ in 0..' + n + ' {')];
        out = out.concat(stmtChain(inp(node, 'DO'), ctx, ind + '    '));
        out.push(L(ind, '}'));
        ctx.inLoop = prev;
        return out;
      }
      case 'gl_while': {
        var c = valueOf(inp(node, 'COND'), ctx);
        var bv = 'gl_budget_' + (++ctx.counter);
        ctx.hints.whileBudget = true;
        ctx.budgetUsed += TICK_BUDGET;
        var prev2 = ctx.inLoop; ctx.inLoop = true;
        var out2 = [
          L(ind, 'let mut ' + bv + ': u32 = ' + TICK_BUDGET + ';'),
          L(ind, 'while ' + c + ' && ' + bv + ' > 0 {'),
          L(ind + '    ', bv + ' -= 1;')
        ];
        out2 = out2.concat(stmtChain(inp(node, 'DO'), ctx, ind + '    '));
        out2.push(L(ind, '}'));
        ctx.inLoop = prev2;
        return out2;
      }
      case 'gl_set_var': {
        var k = sv(f, 'KEY', '');
        if (!isSnake(k)) ctx.errors.push('变量 key 非法：' + rs(k));
        var v = valueOf(inp(node, 'VALUE'), ctx);
        var mode = sv(f, 'MODE', 'set');
        var expr = {
          set: v,
          add: 'w.var(' + rs(k) + ') + ' + v,
          sub: 'w.var(' + rs(k) + ') - ' + v,
          mul: 'w.var(' + rs(k) + ') * ' + v
        }[mode] || v;
        return [L(ind, 'w.set_var(' + rs(k) + ', ' + expr + ');')];
      }
      case 'gl_set_stock': {
        var it = sv(f, 'ITEM', '');
        if (!isSnake(it)) ctx.errors.push('物品 id 非法：' + rs(it));
        ctx.refs.command = true;
        return [L(ind, 'let _ = w.execute(Command::Set { item: ' + rs(it) +
          '.into(), kg: ' + valueOf(inp(node, 'KG'), ctx) + ' });')];
      }
      case 'gl_produce': {
        var r = sv(f, 'RECIPE', '');
        if (!isSnake(r)) ctx.errors.push('配方 id 非法：' + rs(r));
        var times = Math.max(1, Math.min(1000, intOf(f.TIMES, 1)));
        ctx.refs.command = true;
        return [
          L(ind, 'if let Ok(eff) = w.execute(Command::Produce { recipe: ' + rs(r) +
            '.into(), times: ' + times + ' }) {'),
          L(ind + '    ', 'log.extend(eff.log);'),
          L(ind, '} else {'),
          L(ind + '    ', 'log.push(' + rs('缺料或未知配方: ' + r) + '.to_string());'),
          L(ind, '}')
        ];
      }
      case 'gl_robot': {
        var op = sv(f, 'OP', 'move_to');
        var target = sv(f, 'TARGET', '');
        var arg = sv(f, 'ARG', '');
        ctx.hints.robot = true;
        return [
          L(ind, '// TODO(P2 §16): w.robot_' + snake(op) + '(' + rs(target) + ')'),
          L(ind, 'log.push(format!("d{} robot ' + fmtText(op) + ' -> ' +
            fmtText(target) + (arg ? ' ' + fmtText(arg) : '') + '", w.day));')
        ];
      }
      case 'gl_log':
        return [L(ind, 'log.push(format!("d{} ' +
          fmtText(sv(f, 'MSG', '')) + '", w.day));')];
      case 'gl_comment':
        return [L(ind, '// ' + String(sv(f, 'TEXT', '')).replace(/\r?\n/g, ' '))];
      case 'gl_break':
        if (!ctx.inLoop) ctx.warnings.push('有一个「跳出循环」不在循环体内，生成的 break 会编译失败');
        return [L(ind, 'break;')];
      default:
        ctx.warnings.push('未知的语句积木 ' + node.type + '，已跳过');
        return [];
    }
  }

  /* ── 顶层结构 ───────────────────────────────────────────────── */

  function topOf(node, ctx) {
    var f = node.fields || {};
    switch (node.type) {
      case 'gl_system': {
        var name = sv(f, 'NAME', '');
        var id = snake(name);
        var st = pascal(name);
        var pr = Math.max(0, intOf(f.PRIORITY, 40));
        if (!isSnake(id)) ctx.errors.push('系统名非法：' + rs(name));
        ctx.refs.daySystem = true;
        var out = [
          'pub struct ' + st + ';',
          'impl DaySystem for ' + st + ' {',
          '    fn id(&self) -> &str { ' + rs(id) + ' }',
          '    fn priority(&self) -> u32 { ' + pr + ' }',
          '    fn tick(&mut self, w: &mut World) -> Vec<String> {',
          '        let _ = &w;',
          '        let mut log: Vec<String> = Vec::new();'
        ];
        out = out.concat(stmtChain(inp(node, 'DO'), ctx, '        '));
        out = out.concat([
          '        log',
          '    }',
          '}',
          '// main.rs::build_world(): w.add_system(Box::new(systems::' + st + '));'
        ]);
        return out;
      }
      case 'gl_program': {
        var fn = snake(sv(f, 'NAME', ''));
        var budget = Math.max(1, Math.min(TICK_BUDGET, intOf(f.BUDGET, 64)));
        if (!isSnake(fn)) ctx.errors.push('程序名非法：' + rs(sv(f, 'NAME', '')));
        var out = [
          'pub fn ' + fn + '(w: &mut World) -> Vec<String> {',
          '    let _ = &w;',
          '    let mut log: Vec<String> = Vec::new();',
          '    // §16 沙箱：单次调用最多 ' + budget + ' 条顶层指令，超出即提前返回',
          '    let mut __ops: u32 = 0;'
        ];
        var chain = inp(node, 'DO');
        var seen = new Set();
        while (chain && !seen.has(chain)) {
          seen.add(chain);
          out.push('    if __ops >= ' + budget + 'u32 {');
          out.push('        log.push(' + rs('操作预算耗尽') + '.to_string());');
          out.push('        return log;');
          out.push('    }');
          out.push('    __ops += 1;');
          out = out.concat(stmtOf(chain, ctx, '    '));
          chain = chain.next && chain.next.block;
        }
        out = out.concat(['    log', '}']);
        return out;
      }
      case 'gl_check': {
        var cn = sv(f, 'NAME', '');
        if (!cn) ctx.errors.push('自检项名为空');
        var out2 = [
          'suite.add(' + rs(cn) + ', |w| {',
          '    let _ = &w;',
          '    let mut log: Vec<String> = Vec::new();'
        ];
        out2 = out2.concat(stmtChain(inp(node, 'DO'), ctx, '    '));
        out2 = out2.concat([
          '    drop(log);',
          '    Ok(())',
          '});'
        ]);
        return out2;
      }
      default:
        return null;
    }
  }

  function newCtx() {
    return {
      errors: [], warnings: [], hints: {}, refs: {},
      counter: 0, inLoop: false, budgetUsed: 0
    };
  }

  function generate(state) {
    var ctx = newCtx();
    var tops = topBlocks(state);
    var counts = { systems: 0, programs: 0, checks: 0 };
    var sections = [];

    tops.forEach(function (b) {
      var out = topOf(b, ctx);
      if (out === null) return;
      if (b.type === 'gl_system') counts.systems++;
      if (b.type === 'gl_program') counts.programs++;
      if (b.type === 'gl_check') counts.checks++;
      sections.push(out.join('\n'));
    });

    // 按实际引用生成 use 行，避免 unused import 警告
    var names = ['World'];
    if (ctx.refs.command) names.push('Command');
    if (ctx.refs.hash) names.push('hash64', 'id64');
    var uses = ['use crate::engine::{' + names.join(', ') + '};'];
    if (ctx.refs.daySystem) uses.push('use crate::systems::DaySystem;');

    var head = [
      '// ===============================================================',
      '// FAR SHORE Logic Studio — 生成的 Rust 游戏逻辑',
      '// 目标：far-shore / far-shore-framework-demo（§22 确定性引擎约束）',
      '// ===============================================================',
      '//',
      '// 放置位置：',
      '//   · DaySystem / pub fn  -> src/systems.rs',
      '//   · w.add_system(...)   -> main.rs::build_world()（见各段末尾注释）',
      '//   · suite.add(...)      -> main.rs::run_selftest()',
      '//',
      '// 确定性：不使用外部随机源、系统时间或 IO；随机一律 hash64(seed, day, id, seq)。',
      '// 所有状态变更走 Command 单一写入口；不变式由 World::assert_invariants 检查。',
      '// 生成结果可复现：同一份积木状态永远得到同一份源码。',
      '// ===============================================================',
      ''
    ].concat(uses, ['']);

    var rust = head.concat(
      sections.length ? sections : ['// （拖入「每日系统 / 机器人程序 / 自检项」后，这里会生成 Rust 代码）'],
      ['']
    ).join('\n');

    return {
      rust: rust,
      report: validate(state, ctx),
      counts: counts,
      budgetUsed: ctx.budgetUsed
    };
  }

  /** 校验：把「生成能编译的 Rust」和「守住 §22 / §16 约束」前置。 */
  function validate(state, genCtx) {
    var ctx = genCtx || newCtx();
    var errors = ctx.errors.slice(), warnings = ctx.warnings.slice();
    var blocks = allBlocks(state);
    var tops = topBlocks(state);
    var counts = { systems: 0, programs: 0, checks: 0, statements: 0, values: 0 };

    var topTypes = { gl_system: 1, gl_program: 1, gl_check: 1 };
    var entry = 0;
    tops.forEach(function (b) {
      if (topTypes[b.type]) {
        entry++;
        if (b.type === 'gl_system') counts.systems++;
        if (b.type === 'gl_program') counts.programs++;
        if (b.type === 'gl_check') counts.checks++;
      } else {
        warnings.push('顶层有一个游离的「' + b.type + '」积木，请放进某个入口的 DO 槽里');
      }
    });
    if (!entry) errors.push('至少需要一个入口积木（每日系统 / 机器人程序 / 自检项）');

    blocks.forEach(function (b) {
      var f = b.fields || {};
      if (b.output === 'gl_value' || /^gl_(number|text|var|stock|world|compare|logic|not|arith|hash|sensor)$/.test(b.type)) {
        counts.values++;
      } else if (!topTypes[b.type]) {
        counts.statements++;
      }
      // 禁止 rand()：任何文本字段里出现即拦截
      Object.keys(f).forEach(function (k) {
        if (/\brand\s*\(/.test(String(f[k]))) {
          errors.push('字段 ' + k + ' 里出现了 rand()：§22.2 要求一律用 hash64(seed, day, id, seq)');
        }
      });
      // 标识符合法性（单独调用 validate 时也要能拦住，不依赖生成过程）
      if (b.type === 'gl_set_var' || b.type === 'gl_var') {
        var key = sv(f, 'KEY', '');
        if (!isSnake(key)) errors.push('变量 key 非法：' + rs(key));
      }
      if (b.type === 'gl_set_stock' || b.type === 'gl_stock') {
        var item = sv(f, 'ITEM', '');
        if (!isSnake(item)) errors.push('物品 id 非法：' + rs(item));
      }
      if (b.type === 'gl_produce') {
        var recipe = sv(f, 'RECIPE', '');
        if (!isSnake(recipe)) errors.push('配方 id 非法：' + rs(recipe));
      }
      // 空的 value 输入
      if (b.inputs) {
        Object.keys(b.inputs).forEach(function (k) {
          var v = b.inputs[k];
          if (v && !v.block && !v.shadow && /^(COND|A|B|VALUE|KG)$/.test(k)) {
            warnings.push('积木 ' + b.type + ' 的 ' + k + ' 输入为空，已按 0.0 处理');
          }
        });
      }
      if (b.type === 'gl_repeat' && intOf(f.N, 1) > TICK_BUDGET) {
        warnings.push('重复次数超过 ' + TICK_BUDGET + '，已自动截到上限（§16 沙箱）');
      }
    });

    if (ctx.hints.floatEq) warnings.push('使用了浮点 = / ≠，已自动改为 (a-b).abs() < 1e-4 容差比较');
    if (ctx.hints.div) warnings.push('使用了除法，已自动加 .max(f32::EPSILON) 除零保护');
    if (ctx.hints.whileBudget) warnings.push('循环已自动插入 __budget 上限（' + TICK_BUDGET + '），保证休眠 tick 不死循环');
    if (ctx.hints.robot) warnings.push('机器人动作生成的是带 TODO(P2) 的可编译占位；P2 实现 §16 后替换真实调用');
    if (ctx.hints.sensor) warnings.push('传感器读的是 w.var("sensor_x")，需 P2 由引擎写入');
    if (ctx.hints.hash) warnings.push('随机使用 hash64，未使用 rand() —— 60 天回放可复现');
    if (ctx.budgetUsed > TICK_BUDGET) {
      warnings.push('估算操作量 ' + ctx.budgetUsed + ' 超过单 tick 预算 ' + TICK_BUDGET + '，建议拆分');
    }

    // 生成过程与校验遍历可能重复报同一条，去重后展示
    errors = errors.filter(function (e, i, a) { return a.indexOf(e) === i; });
    warnings = warnings.filter(function (e, i, a) { return a.indexOf(e) === i; });
    return {
      ok: errors.length === 0,
      errors: errors, warnings: warnings,
      counts: counts, budgetUsed: ctx.budgetUsed
    };
  }

  var API = {
    generate: generate, validate: validate, topBlocks: topBlocks,
    allBlocks: allBlocks, valueOf: valueOf, stmtOf: stmtOf,
    snake: snake, pascal: pascal, rs: rs, fmtText: fmtText, num: num
  };
  global.FSGen = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
