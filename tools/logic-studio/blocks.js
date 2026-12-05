/*!
 * blocks.js — FAR SHORE Logic Studio（普通 Rust 模式）的积木定义
 *
 * 目标：拖积木 -> 生成【普通、独立、可编译的 Rust 源码】。
 *   · 只依赖标准库，不依赖 far-shore 引擎 / World / Command / hash64 / 任何外部 crate
 *   · 积木标签尽量用 Rust 语法本身（fn / let / if / for / println! …），所见即所得
 *
 * 连接类型：
 *   rs_top    顶层 item（fn main / fn / struct / impl）
 *   rs_method 方法（只能放进 impl 的 DO 槽）
 *   rs_stmt   语句（放进函数 / 控制流）
 *   rs_value  值（放进表达式输入）
 *
 * 扩展点 1：加一种积木 = DEFS 加一个定义 + index.html 的 toolbox 加一项 + generators.js 加分支
 */
(function (global) {
  'use strict';

  var RET = [
    ['（无返回值）', 'none'], ['-> f64', 'f64'], ['-> i32', 'i32'],
    ['-> bool', 'bool'], ['-> String', 'String'], ['-> Vec<f64>', 'Vec<f64>']
  ];
  var TYPE = [
    ['自动推断', 'auto'], ['f64', 'f64'], ['i32', 'i32'], ['bool', 'bool'],
    ['String', 'String'], ['Vec<f64>', 'Vec<f64>']
  ];

  var DEFS = [
    /* ── 顶层结构：普通 Rust 的 item ─────────────────────────────── */
    {
      type: 'rs_main',
      message0: 'fn main() {',
      message1: '%1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '}',
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: '程序入口 fn main() { ... }。生成的文件保证有且只有一个 main。'
    },
    {
      type: 'rs_fn',
      message0: 'fn %1 ( %2 ) %3',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'simulate' },
        { type: 'field_input', name: 'PARAMS', text: 'days: i32' },
        { type: 'field_dropdown', name: 'RET', options: RET }
      ],
      message1: '{ %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '}',
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: '普通函数 fn name(params) -> ret { ... }；参数写成 name: type, ...'
    },
    {
      type: 'rs_struct',
      message0: 'struct %1 {',
      args0: [{ type: 'field_input', name: 'NAME', text: 'Robot' }],
      message1: '%1',
      args1: [{ type: 'field_input', name: 'FIELDS', text: 'x: f64, y: f64' }],
      message2: '}',
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: '结构体定义（自动加 #[derive(Debug, Clone)]）；字段写成 name: type, ...'
    },
    {
      type: 'rs_impl',
      message0: 'impl %1 {',
      args0: [{ type: 'field_input', name: 'NAME', text: 'Robot' }],
      message1: '%1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_method' }],
      message2: '}',
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'impl 块；里面只能放「方法」积木'
    },
    {
      type: 'rs_method',
      message0: 'fn %1 ( %2 %3 ) %4',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'step' },
        { type: 'field_dropdown', name: 'RECEIVER', options: [['&self', 'ref'], ['&mut self', 'mutref']] },
        { type: 'field_input', name: 'EXTRA', text: '' },
        { type: 'field_dropdown', name: 'RET', options: RET }
      ],
      message1: '{ %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '}',
      previousStatement: 'rs_method', nextStatement: 'rs_method',
      colour: 300,
      tooltip: 'impl 里的方法；接收者选 &self / &mut self，附加参数写成 dx: f64, ...'
    },

    /* ── 语句：控制流 ────────────────────────────────────────────── */
    {
      type: 'rs_if',
      message0: 'if %1 {',
      args0: [{ type: 'input_value', name: 'COND', check: 'rs_value' }],
      message1: '%1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '} else { %1',
      args2: [{ type: 'input_statement', name: 'ELSE', check: 'rs_stmt' }],
      message3: '}',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 30,
      tooltip: 'if cond { ... } else { ... }；条件必须是 bool'
    },
    {
      type: 'rs_for',
      message0: 'for %1 in %2 .. %3  (step %4) {',
      args0: [
        { type: 'field_input', name: 'VAR', text: 'i' },
        { type: 'field_number', name: 'START', value: 0, min: -100000, precision: 1 },
        { type: 'field_number', name: 'END', value: 10, min: -100000, precision: 1 },
        { type: 'field_number', name: 'STEP', value: 1, min: 1, max: 10000, precision: 1 }
      ],
      message1: '%1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '}',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 30,
      tooltip: 'for i in start..end { ... }；step > 1 时生成 (start..end).step_by(step)'
    },
    {
      type: 'rs_for_each',
      message0: 'for %1 in %2 {',
      args0: [
        { type: 'field_input', name: 'VAR', text: 'x' },
        { type: 'input_value', name: 'ITER', check: 'rs_value' }
      ],
      message1: '%1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '}',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 30,
      tooltip: 'for x in <可迭代值> { ... }'
    },
    {
      type: 'rs_while',
      message0: 'while %1 {',
      args0: [{ type: 'input_value', name: 'COND', check: 'rs_value' }],
      message1: '%1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '}',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 30,
      tooltip: 'while cond { ... }'
    },
    {
      type: 'rs_break', message0: 'break;',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: '跳出循环（必须在循环体内，否则 Rust 编译失败）'
    },
    {
      type: 'rs_continue', message0: 'continue;',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: '进入下一轮循环（必须在循环体内）'
    },
    {
      type: 'rs_return',
      message0: 'return %1;',
      args0: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'return expr; 或 return;（与函数返回类型一致）'
    },
    {
      type: 'rs_comment',
      message0: '// %1',
      args0: [{ type: 'field_input', name: 'TEXT', text: '说明' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 60,
      tooltip: 'Rust 行注释'
    },

    /* ── 语句：变量与输出 ────────────────────────────────────────── */
    {
      type: 'rs_let',
      message0: 'let %1 %2 = %3;',
      args0: [
        { type: 'field_checkbox', name: 'MUT', checked: true },
        { type: 'field_input', name: 'NAME', text: 'total' },
        { type: 'input_value', name: 'VALUE', check: 'rs_value' }
      ],
      message1: '类型 : %1',
      args1: [{ type: 'field_dropdown', name: 'TYPE', options: TYPE }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 160,
      tooltip: 'let [mut] name[: type] = expr;；勾上 mut 才能重新赋值'
    },
    {
      type: 'rs_assign',
      message0: '%1 %2 %3;',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'total' },
        { type: 'field_dropdown', name: 'OP',
          options: [['=', 'set'], ['+=', 'add'], ['-=', 'sub'], ['*=', 'mul'], ['/=', 'div']] },
        { type: 'input_value', name: 'VALUE', check: 'rs_value' }
      ],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 160,
      tooltip: '给已声明的 mut 变量赋值；也支持 self.x += ...'
    },
    {
      type: 'rs_print',
      message0: 'println!("%1", %2);',
      args0: [
        { type: 'field_input', name: 'LABEL', text: '' },
        { type: 'input_value', name: 'VALUE', check: 'rs_value' }
      ],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 120,
      tooltip: 'println!；有值时用 {:?}（Debug），标签为空则只打印值'
    },
    {
      type: 'rs_assert',
      message0: 'assert!(%1);',
      args0: [{ type: 'input_value', name: 'COND', check: 'rs_value' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 120,
      tooltip: 'assert!(cond); —— 条件必须是 bool'
    },
    {
      type: 'rs_call',
      message0: '%1(%2);',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'helper' },
        { type: 'field_input', name: 'ARGS', text: '' }
      ],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt',
      colour: 120,
      tooltip: '调用语句 fn(args);；名字可写 obj.method'
    },

    /* ── 值：字面量 / 变量 / 复合值 ──────────────────────────────── */
    {
      type: 'rs_number', message0: '%1',
      args0: [{ type: 'field_number', name: 'NUM', value: 1, precision: 0.001 }],
      output: 'rs_value', colour: 230, tooltip: 'f64 浮点字面量，如 1.0f64'
    },
    {
      type: 'rs_int', message0: '%1',
      args0: [{ type: 'field_number', name: 'NUM', value: 1, min: -1000000, precision: 1 }],
      output: 'rs_value', colour: 230, tooltip: 'i32 整数字面量，如 3i32'
    },
    {
      type: 'rs_bool', message0: '%1',
      args0: [{ type: 'field_dropdown', name: 'BOOL', options: [['true', 'TRUE'], ['false', 'FALSE']] }],
      output: 'rs_value', colour: 230, tooltip: 'bool 字面量'
    },
    {
      type: 'rs_text', message0: '"%1"',
      args0: [{ type: 'field_input', name: 'TEXT', text: 'hello' }],
      output: 'rs_value', colour: 230, tooltip: 'String::from("...")'
    },
    {
      type: 'rs_var', message0: '%1',
      args0: [{ type: 'field_input', name: 'NAME', text: 'total' }],
      output: 'rs_value', colour: 160, tooltip: '读取变量 / 参数（自动推断类型）'
    },
    {
      type: 'rs_vec', message0: 'vec![%1]',
      args0: [{ type: 'field_input', name: 'ITEMS', text: '1.0, 2.0' }],
      message1: '元素类型 %1',
      args1: [{ type: 'field_dropdown', name: 'TYPE',
                options: [['f64', 'f64'], ['i32', 'i32'], ['String', 'String']] }],
      output: 'rs_value', colour: 230, tooltip: 'vec![...]；留空时生成 Vec::<T>::new()'
    },
    {
      type: 'rs_struct_lit', message0: '%1 { %2 }',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'Robot' },
        { type: 'field_input', name: 'FIELDS', text: 'x: 0.0, y: 0.0' }
      ],
      output: 'rs_value', colour: 290, tooltip: '结构体字面量 Name { field: value, ... }'
    },
    {
      type: 'rs_format', message0: 'format!("%1", %2)',
      args0: [
        { type: 'field_input', name: 'FMT', text: 'day={}' },
        { type: 'field_input', name: 'ARGS', text: '1' }
      ],
      output: 'rs_value', colour: 120, tooltip: 'format!("模板", 参数...) —— 返回 String'
    },
    {
      type: 'rs_len', message0: '(%1).len() as f64',
      args0: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      output: 'rs_value', colour: 230, tooltip: 'Vec / String 的长度，转成 f64'
    },
    {
      type: 'rs_call_expr', message0: '%1(%2)',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'f' },
        { type: 'field_input', name: 'ARGS', text: '' }
      ],
      output: 'rs_value', colour: 120, tooltip: '函数 / 方法调用表达式，返回类型视为未知'
    },

    /* ── 值：运算 ───────────────────────────────────────────────── */
    {
      type: 'rs_arith', message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'rs_value' },
        { type: 'field_dropdown', name: 'OP',
          options: [['+', 'ADD'], ['-', 'SUB'], ['*', 'MUL'], ['/', 'DIV'], ['%', 'REM']] },
        { type: 'input_value', name: 'B', check: 'rs_value' }
      ],
      output: 'rs_value', colour: 20, tooltip: '四则运算；i32 / f64 混用会自动 as f64'
    },
    {
      type: 'rs_compare', message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'rs_value' },
        { type: 'field_dropdown', name: 'OP',
          options: [['<', 'LT'], ['<=', 'LE'], ['>', 'GT'], ['>=', 'GE'],
                    ['==', 'EQ'], ['!=', 'NEQ']] },
        { type: 'input_value', name: 'B', check: 'rs_value' }
      ],
      output: 'rs_value', colour: 20, tooltip: '比较运算，生成标准 Rust 的 == / != / < ...（不加容差）'
    },
    {
      type: 'rs_logic', message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'rs_value' },
        { type: 'field_dropdown', name: 'OP', options: [['&&', 'AND'], ['||', 'OR']] },
        { type: 'input_value', name: 'B', check: 'rs_value' }
      ],
      output: 'rs_value', colour: 20, tooltip: '&& / ||；两侧必须是 bool'
    },
    {
      type: 'rs_not', message0: '!%1',
      args0: [{ type: 'input_value', name: 'A', check: 'rs_value' }],
      output: 'rs_value', colour: 20, tooltip: '逻辑非'
    },
    {
      type: 'rs_cast', message0: '(%1) as %2',
      args0: [
        { type: 'input_value', name: 'VALUE', check: 'rs_value' },
        { type: 'field_dropdown', name: 'TO',
          options: [['f64', 'f64'], ['i32', 'i32'], ['u32', 'u32'], ['usize', 'usize']] }
      ],
      output: 'rs_value', colour: 20, tooltip: '数值类型转换 as'
    }
  ];

  function define() {
    if (!global.Blockly || !global.Blockly.defineBlocksWithJsonArray) {
      throw new Error('Blockly 核心未加载（检查 index.html 里 vendor/ 脚本顺序）');
    }
    global.Blockly.defineBlocksWithJsonArray(DEFS);
  }

  var API = { DEFS: DEFS, define: define, RET_OPTIONS: RET, TYPE_OPTIONS: TYPE };
  global.FSBlocks = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
