/*!
 * blocks.js — FarShore-tool 积木定义（中文优先版）
 *
 * 设计原则：**只填「名字」，其余全靠下拉 / 子积木**。
 *   · 以前要手敲 `days: i32` / `x: f64, y: f64` / `1.0, 2.0` / `day={}` 这类
 *     Rust 语法，现在改成「参数」「字段」「列表项」「文本片段」子积木 + 类型下拉。
 *   · 用户唯一需要敲键盘的地方是「命名」（变量名 / 函数名 / 结构体名 / 字段名），
 *     而且这些输入框带 datalist 自动补全，敲一两个字母就能选已声明的名字。
 *   · 所有积木标签、下拉选项都用中文；生成的仍然是普通、独立、只用标准库的 Rust。
 *
 * 连接类型：
 *   rs_top    顶层 item（主程序 / 函数 / 结构体 / impl）
 *   rs_method 方法（只能放进「为 X 添加方法」）
 *   rs_stmt   语句（函数体 / 控制流）
 *   rs_value  值（表达式输入）
 *   rs_param  参数（只能放进「函数/方法 的 参数」槽）
 *   rs_field_def  结构体字段定义
 *   rs_field_set  结构体字面量的字段赋值
 *   rs_item   列表元素
 *   rs_part   文本拼接片段
 *
 * 扩展点 1：加一种积木 = DEFS 加一个定义 + index.html 的 toolbox 加一项 + generators.js 加分支
 */
(function (global) {
  'use strict';

  /* 类型下拉：值是 Rust 类型（生成器用），显示是中文（人看的） */
  var RET = [
    ['不返回', 'none'],
    ['小数 f64', 'f64'],
    ['整数 i32', 'i32'],
    ['真假 bool', 'bool'],
    ['文本 String', 'String'],
    ['小数列表 Vec<f64>', 'Vec<f64>'],
    ['整数列表 Vec<i32>', 'Vec<i32>'],
    ['文本列表 Vec<String>', 'Vec<String>']
  ];
  var TYPE = [['自动推断', 'auto']].concat(RET.filter(function (o) { return o[1] !== 'none'; }));
  var DECL_TYPE = RET.filter(function (o) { return o[1] !== 'none'; });
  var DERIVE = [
    ['默认 Debug, Clone', 'Debug, Clone'],
    ['克隆优先 Clone, Debug', 'Clone, Debug'],
    ['不派生', '']
  ];
  var VEC_TYPE = [
    ['小数 f64', 'f64'], ['整数 i32', 'i32'], ['文本 String', 'String']
  ];

  /* 打开已有 Rust 项目时，源码里会出现下拉没预置的类型 / 派生属性。
     Blockly 的 field_dropdown 持有这里的数组引用，直接 push 就能让
     「之后新建的积木」多出选项；序列化装载自定义值也不受选项限制。
     这样既能保住中文下拉，又不必把整个函数退化成「原样 Rust」大块。 */
  function ensureExtras(types, derives) {
    var out = { types: [], derives: [] };
    (types || []).forEach(function (t) {
      t = String(t == null ? '' : t).trim();
      if (!t || t === 'none' || t === 'auto') return;
      [RET, TYPE, DECL_TYPE].forEach(function (list) {
        if (!list.some(function (o) { return o[1] === t; })) list.push(['其它 · ' + t, t]);
      });
      out.types.push(t);
    });
    (derives || []).forEach(function (d) {
      d = String(d == null ? '' : d).trim();
      if (!DERIVE.some(function (o) { return o[1] === d; })) DERIVE.push(['自定义 · ' + d, d]);
      out.derives.push(d);
    });
    return out;
  }

  /* 名称输入框：注册自定义字段，编辑时挂上 datalist 自动补全。
     注册失败就退化成普通的 field_input（功能完全一样，只是没有补全）。 */
  function NAME(n, d) { return { type: 'field_fsname', name: n, text: d, _auto: true }; }

  var DEFS = [
    /* ── ① 程序结构 ─────────────────────────────────────────────── */
    {
      type: 'rs_doc',
      message0: '注释 %1',
      args0: [{ type: 'field_input', name: 'TEXT', text: '//! 说明' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 60,
      tooltip: '文件顶部的 //! 或 // 说明。一行一个积木，生成器原样写回。'
    },
    {
      type: 'rs_use',
      message0: '引入 %1',
      args0: [{ type: 'field_input', name: 'PATH', text: 'std::collections::BTreeMap' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'use 路径; —— 只填路径，分号由生成器补。'
    },
    {
      type: 'rs_mod',
      message0: '模块 %1',
      args0: [NAME('NAME', 'engine')],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'mod engine; —— 引入同目录的 engine.rs 或 engine/mod.rs。'
    },
    {
      type: 'rs_const',
      message0: '常量 %1 类型 %2 值 %3',
      args0: [NAME('NAME', 'SEED'),
              { type: 'field_dropdown', name: 'TYPE', options: DECL_TYPE },
              { type: 'field_input', name: 'VALUE', text: '1' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'const 名字: 类型 = 值; —— 只填名字和数字/表达式，不用写冒号与分号。'
    },
    {
      type: 'rs_main',
      message0: '主程序（从这里开始跑）',
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '注释 %1',
      args2: [{ type: 'field_input', name: 'NOTE', text: '' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: '程序入口 fn main() { ... }。整个文件有且只有一个，没放会自动补一个空的。'
    },
    {
      type: 'rs_fn',
      message0: '定义函数 %1   返回 %2   公开 %3',
      args0: [NAME('NAME', 'simulate'), { type: 'field_dropdown', name: 'RET', options: RET },
              { type: 'field_checkbox', name: 'PUB', checked: false }],
      message1: '参数 %1',
      args1: [{ type: 'input_statement', name: 'PARAMS', check: 'rs_param' }],
      message2: '执行 %1',
      args2: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message3: '注释 %1',
      args3: [{ type: 'field_input', name: 'NOTE', text: '' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: '普通 Rust 函数 fn 名字(参数) -> 返回类型 { ... }。参数用「参数」积木一条条加。'
    },
    {
      type: 'rs_param',
      message0: '参数 %1 类型 %2',
      args0: [NAME('NAME', 'value'), { type: 'field_dropdown', name: 'TYPE', options: DECL_TYPE }],
      previousStatement: 'rs_param', nextStatement: 'rs_param',
      colour: 290,
      tooltip: '一个参数，生成 name: type。只填名字，类型下拉选，不用写冒号。'
    },
    {
      type: 'rs_struct',
      message0: '定义结构体 %1   公开 %2   派生 %3',
      args0: [NAME('NAME', 'Robot'),
              { type: 'field_checkbox', name: 'PUB', checked: false },
              { type: 'field_dropdown', name: 'DERIVE', options: DERIVE }],
      message1: '字段 %1',
      args1: [{ type: 'input_statement', name: 'FIELDS', check: 'rs_field_def' }],
      message2: '注释 %1',
      args2: [{ type: 'field_input', name: 'NOTE', text: '' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'struct 名字 { ... }，自动加 #[derive(Debug, Clone)]。'
    },
    {
      type: 'rs_field_def',
      message0: '字段 %1 类型 %2 公开 %3',
      args0: [NAME('NAME', 'x'), { type: 'field_dropdown', name: 'TYPE', options: DECL_TYPE },
              { type: 'field_checkbox', name: 'PUB', checked: false }],
      previousStatement: 'rs_field_def', nextStatement: 'rs_field_def',
      colour: 290,
      tooltip: '结构体里的一个字段：name: type。只填名字，类型下拉选。'
    },
    {
      type: 'rs_impl',
      message0: '为 %1 添加方法  特征 %2',
      args0: [NAME('NAME', 'Robot'), { type: 'field_input', name: 'TRAIT', text: '' }],
      message1: '方法 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_method' }],
      message2: '注释 %1',
      args2: [{ type: 'field_input', name: 'NOTE', text: '' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'impl 名字 { ... }；填上「特征」就是 impl 特征 for 名字。里面只能放「方法」积木。'
    },
    {
      type: 'rs_trait',
      message0: '特征 %1   公开 %2',
      args0: [NAME('NAME', 'DaySystem'), { type: 'field_checkbox', name: 'PUB', checked: false }],
      message1: '方法签名 %1',
      args1: [{ type: 'field_input', name: 'BODY', text: 'fn id(&self) -> &str;' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'trait 名字 { 方法签名 }；签名一行一个，分号由原文保留。'
    },
    {
      type: 'rs_enum',
      message0: '枚举 %1   公开 %2   派生 %3',
      args0: [NAME('NAME', 'Command'),
              { type: 'field_checkbox', name: 'PUB', checked: false },
              { type: 'field_dropdown', name: 'DERIVE', options: DERIVE }],
      message1: '变体 %1',
      args1: [{ type: 'field_input', name: 'BODY', text: 'AdvanceDay,' }],
      message2: '注释 %1',
      args2: [{ type: 'field_input', name: 'NOTE', text: '' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'enum 名字 { 变体 }；变体一行一个，保留原文写法。'
    },
    {
      type: 'rs_type_alias',
      message0: '类型别名 %1 是 %2   公开 %3',
      args0: [NAME('NAME', 'Check'), { type: 'field_input', name: 'TARGET', text: 'i32' },
              { type: 'field_checkbox', name: 'PUB', checked: false }],
      previousStatement: 'rs_top', nextStatement: 'rs_top',
      colour: 290,
      tooltip: 'type 名字 = 类型; —— 只填名字和目标类型。'
    },
    {
      type: 'rs_method',
      message0: '方法 %1   %2   返回 %3   公开 %4',
      args0: [
        NAME('NAME', 'step'),
        {
          type: 'field_dropdown', name: 'RECEIVER',
          options: [['只读自身 &self', 'ref'], ['可改自身 &mut self', 'mutref'],
                    ['无自身（关联函数）', 'none']]
        },
        { type: 'field_dropdown', name: 'RET', options: RET },
        { type: 'field_checkbox', name: 'PUB', checked: false }
      ],
      message1: '额外参数 %1',
      args1: [{ type: 'input_statement', name: 'EXTRA', check: 'rs_param' }],
      message2: '执行 %1',
      args2: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message3: '注释 %1',
      args3: [{ type: 'field_input', name: 'NOTE', text: '' }],
      previousStatement: 'rs_method', nextStatement: 'rs_method',
      colour: 300,
      tooltip: 'impl 里的方法。要改 self.x 就选「可改自身」。'
    },

    /* ── ② 流程控制 ─────────────────────────────────────────────── */
    {
      type: 'rs_if',
      message0: '如果 %1 成立',
      args0: [{ type: 'input_value', name: 'COND', check: 'rs_value' }],
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      message2: '否则 %1',
      args2: [{ type: 'input_statement', name: 'ELSE', check: 'rs_stmt' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'if 条件 { ... } else { ... }。条件必须是「真假」值。'
    },
    {
      type: 'rs_for',
      message0: '循环：变量 %1 从 %2 到 %3（不含终点），每次加 %4',
      args0: [
        NAME('VAR', 'i'),
        { type: 'field_number', name: 'START', value: 0, min: -100000, precision: 1 },
        { type: 'field_number', name: 'END', value: 10, min: -100000, precision: 1 },
        { type: 'field_number', name: 'STEP', value: 1, min: 1, max: 10000, precision: 1 }
      ],
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'for 变量 in 起点..终点 { ... }；步长大于 1 时生成 .step_by(步长)。'
    },
    {
      type: 'rs_for_each',
      message0: '遍历 %2，把每一项叫 %1',
      args0: [NAME('VAR', 'x'), { type: 'input_value', name: 'ITER', check: 'rs_value' }],
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'for 变量 in 列表 { ... }。列表用「列表」积木造。'
    },
    {
      type: 'rs_while',
      message0: '当 %1 时重复',
      args0: [{ type: 'input_value', name: 'COND', check: 'rs_value' }],
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'rs_stmt' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'while 条件 { ... }'
    },
    {
      type: 'rs_break', message0: '跳出循环',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'break; —— 只能放在循环里'
    },
    {
      type: 'rs_continue', message0: '进入下一轮',
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'continue; —— 只能放在循环里'
    },
    {
      type: 'rs_return',
      message0: '返回 %1',
      args0: [{
        type: 'field_dropdown', name: 'MODE',
        options: [['这个值', 'val'], ['空（函数不返回值）', 'void']]
      }],
      message1: '值 %1',
      args1: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 30,
      tooltip: 'return 值; 或 return;。生成器会按函数的返回类型自动转换。'
    },
    {
      type: 'rs_comment',
      message0: '备注 %1',
      args0: [{ type: 'field_input', name: 'TEXT', text: '写点说明' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 60,
      tooltip: 'Rust 行注释 // ...，可以随便写中文'
    },

    /* ── ③ 变量与输出 ───────────────────────────────────────────── */
    {
      type: 'rs_let',
      message0: '新建变量 %1   可修改 %2   类型 %3',
      args0: [
        NAME('NAME', 'total'),
        { type: 'field_checkbox', name: 'MUT', checked: true },
        { type: 'field_dropdown', name: 'TYPE', options: TYPE }
      ],
      message1: '初始值 %1',
      args1: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 160,
      tooltip: 'let [mut] name: type = 值;。以后要改它就勾「可修改」。类型一般选「自动推断」。'
    },
    {
      type: 'rs_assign',
      message0: '把 %1 %2 %3',
      args0: [
        NAME('NAME', 'total'),
        {
          type: 'field_dropdown', name: 'OP',
          options: [['设为', 'set'], ['加上', 'add'], ['减去', 'sub'], ['乘上', 'mul'], ['除以', 'div']]
        },
        { type: 'input_value', name: 'VALUE', check: 'rs_value' }
      ],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 160,
      tooltip: '给已建的「可修改」变量赋值；也支持 self.x 加上 ...'
    },
    {
      type: 'rs_print',
      message0: '打印 %1',
      args0: [{ type: 'field_input', name: 'LABEL', text: '' }],
      message1: '内容 %1',
      args1: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 120,
      tooltip: 'println!。只填标题就打印一行字；接上内容就把值一起打出来。'
    },
    {
      type: 'rs_assert',
      message0: '断言 %1 必须为真',
      args0: [{ type: 'input_value', name: 'COND', check: 'rs_value' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 120,
      tooltip: 'assert!(条件); —— 条件必须是「真假」值，不成立程序会停下并报错'
    },
    {
      type: 'rs_call',
      message0: '调用 %1   参数 %2',
      args0: [NAME('NAME', 'helper'), { type: 'field_input', name: 'ARGS', text: '' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 120,
      tooltip: '调用语句 fn(参数);。参数用逗号分隔，填数字或变量名即可（不用写英文关键字）。'
    },

    /* ── ④ 数据 ─────────────────────────────────────────────────── */
    {
      type: 'rs_number', message0: '小数 %1',
      args0: [{ type: 'field_number', name: 'NUM', value: 1, precision: 0.001 }],
      output: 'rs_value', colour: 230, tooltip: 'f64 浮点字面量，如 1.0f64'
    },
    {
      type: 'rs_int', message0: '整数 %1',
      args0: [{ type: 'field_number', name: 'NUM', value: 1, min: -1000000, precision: 1 }],
      output: 'rs_value', colour: 230, tooltip: 'i32 整数字面量，如 3i32'
    },
    {
      type: 'rs_bool', message0: '%1',
      args0: [{ type: 'field_dropdown', name: 'BOOL', options: [['真 true', 'TRUE'], ['假 false', 'FALSE']] }],
      output: 'rs_value', colour: 230, tooltip: 'bool 字面量'
    },
    {
      type: 'rs_text', message0: '文本 %1',
      args0: [{ type: 'field_input', name: 'TEXT', text: '你好' }],
      output: 'rs_value', colour: 230, tooltip: 'String::from("...")，内容随便写中文'
    },
    {
      type: 'rs_var', message0: '变量 %1',
      args0: [NAME('NAME', 'total')],
      output: 'rs_value', colour: 160, tooltip: '读取已建的变量 / 参数（输入框有自动补全）'
    },
    {
      type: 'rs_field_get', message0: '取 %1 的字段 %2',
      args0: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }, NAME('NAME', 'x')],
      output: 'rs_value', colour: 160, tooltip: '读结构体的一个字段，生成 (对象).字段'
    },
    {
      type: 'rs_vec',
      message0: '列表，元素类型 %1',
      args0: [{ type: 'field_dropdown', name: 'TYPE', options: VEC_TYPE }],
      message1: '元素 %1',
      args1: [{ type: 'input_statement', name: 'ITEMS', check: 'rs_item' }],
      output: 'rs_value', colour: 230,
      tooltip: 'vec![...]。一条「一项」积木就是一个元素；不加元素就是空列表。'
    },
    {
      type: 'rs_item', message0: '一项 %1',
      args0: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      previousStatement: 'rs_item', nextStatement: 'rs_item', colour: 230,
      tooltip: '列表里的一个元素'
    },
    {
      type: 'rs_struct_lit',
      message0: '造一个 %1',
      args0: [NAME('NAME', 'Robot')],
      message1: '字段值 %1',
      args1: [{ type: 'input_statement', name: 'FIELDS', check: 'rs_field_set' }],
      output: 'rs_value', colour: 290,
      tooltip: '结构体字面量。用「字段 = 值」积木逐条填，不用写 x: 0.0 这种语法。'
    },
    {
      type: 'rs_field_set', message0: '字段 %1 = %2',
      args0: [NAME('NAME', 'x'), { type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      previousStatement: 'rs_field_set', nextStatement: 'rs_field_set', colour: 290,
      tooltip: '结构体字面量里的一个字段赋值'
    },
    {
      type: 'rs_join',
      message0: '拼接文本',
      message1: '片段 %1',
      args1: [{ type: 'input_statement', name: 'PARTS', check: 'rs_part' }],
      output: 'rs_value', colour: 120,
      tooltip: '把「固定文字」和「插入值」拼成一句 String，生成 format!(...)。不用写 {} 模板。'
    },
    {
      type: 'rs_join_text', message0: '固定文字 %1',
      args0: [{ type: 'field_input', name: 'TEXT', text: '结果是 ' }],
      previousStatement: 'rs_part', nextStatement: 'rs_part', colour: 120,
      tooltip: '拼接片段里的一句固定文字，可以写中文'
    },
    {
      type: 'rs_join_value', message0: '插入值 %1',
      args0: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      previousStatement: 'rs_part', nextStatement: 'rs_part', colour: 120,
      tooltip: '拼接片段里插入一个值'
    },
    {
      type: 'rs_len', message0: '%1 的长度',
      args0: [{ type: 'input_value', name: 'VALUE', check: 'rs_value' }],
      output: 'rs_value', colour: 230, tooltip: '列表 / 文本的 .len()，转成小数 f64'
    },
    {
      type: 'rs_call_expr',
      message0: '调用 %1 并取结果',
      args0: [NAME('NAME', 'f')],
      message1: '参数 %1',
      args1: [{ type: 'field_input', name: 'ARGS', text: '' }],
      output: 'rs_value', colour: 120,
      tooltip: '函数调用表达式，返回结果可以再接给别的积木'
    },
    {
      type: 'rs_format',
      message0: '格式化文本（高级） %1',
      args0: [{ type: 'field_input', name: 'FMT', text: 'day={}' }],
      message1: '参数 %1',
      args1: [{ type: 'field_input', name: 'ARGS', text: '1' }],
      output: 'rs_value', colour: 120,
      tooltip: '高级积木，兼容旧工作区；日常请用「拼接文本」。'
    },
    {
      type: 'rs_code_value',
      message0: '表达式 · %1 %2',
      args0: [{ type: 'field_input', name: 'LABEL', text: '代码' },
              { type: 'field_input', name: 'CODE', text: '0' }],
      output: 'rs_value', colour: 60,
      tooltip: '复杂 Rust 表达式（如位运算、方法链、宏、match）。左边标签可改，右边代码可直接编辑，生成时原样写回。'
    },
    {
      type: 'rs_code_stmt',
      message0: '语句 · %1 %2',
      args0: [{ type: 'field_input', name: 'LABEL', text: '代码' },
              { type: 'field_input', name: 'CODE', text: '' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 60,
      tooltip: '复杂 Rust 语句。代码可直接编辑，生成时原样写回。'
    },
    {
      type: 'rs_code_item',
      message0: '顶层代码 · %1 %2',
      args0: [{ type: 'field_input', name: 'LABEL', text: '代码' },
              { type: 'field_input', name: 'CODE', text: '' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top', colour: 60,
      tooltip: '暂时没有专属积木的顶层项。代码可直接编辑，生成时原样写回。'
    },
    {
      type: 'rs_raw',
      message0: '原样 Rust 表达式（兼容旧工作区） %1',
      args0: [{ type: 'field_input', name: 'CODE', text: '0.0' }],
      output: 'rs_value', colour: 60,
      tooltip: '逃生口：积木拼不出来的表达式可以直接写。旧工作区迁移时也会用到。'
    },

    /* ── ⑤ 运算 ─────────────────────────────────────────────────── */
    {
      type: 'rs_arith', message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'rs_value' },
        {
          type: 'field_dropdown', name: 'OP',
          options: [['加', 'ADD'], ['减', 'SUB'], ['乘', 'MUL'], ['除', 'DIV'], ['取余', 'REM']]
        },
        { type: 'input_value', name: 'B', check: 'rs_value' }
      ],
      output: 'rs_value', colour: 20, tooltip: '四则运算；整数与小数混用会自动转成小数'
    },
    {
      type: 'rs_compare', message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'rs_value' },
        {
          type: 'field_dropdown', name: 'OP',
          options: [['小于', 'LT'], ['小于等于', 'LE'], ['大于', 'GT'],
                    ['大于等于', 'GE'], ['等于', 'EQ'], ['不等于', 'NEQ']]
        },
        { type: 'input_value', name: 'B', check: 'rs_value' }
      ],
      output: 'rs_value', colour: 20, tooltip: '比较，结果是「真假」值'
    },
    {
      type: 'rs_logic', message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'rs_value' },
        { type: 'field_dropdown', name: 'OP', options: [['并且', 'AND'], ['或者', 'OR']] },
        { type: 'input_value', name: 'B', check: 'rs_value' }
      ],
      output: 'rs_value', colour: 20, tooltip: '逻辑且 / 或；两侧必须是「真假」值'
    },
    {
      type: 'rs_not', message0: '不是 %1',
      args0: [{ type: 'input_value', name: 'A', check: 'rs_value' }],
      output: 'rs_value', colour: 20, tooltip: '逻辑非'
    },
    {
      type: 'rs_cast', message0: '把 %1 转成 %2',
      args0: [
        { type: 'input_value', name: 'VALUE', check: 'rs_value' },
        {
          type: 'field_dropdown', name: 'TO',
          options: [['小数 f64', 'f64'], ['整数 i32', 'i32'],
                    ['无符号整数 u32', 'u32'], ['长度 usize', 'usize']]
        }
      ],
      output: 'rs_value', colour: 20, tooltip: '数值类型转换 as'
    },

    /* ── ⑦ 原样 Rust（打开项目文件时的兜底，代码绝不丢） ───────── */
    {
      type: 'rs_item_raw',
      message0: '原样顶层 Rust 代码 %1',
      args0: [{ type: 'field_multilinetext', name: 'CODE', text: 'use std::collections::BTreeMap;' }],
      previousStatement: 'rs_top', nextStatement: 'rs_top', colour: 60,
      tooltip: '打开项目时，认不出的顶层代码（use / mod / const / enum / trait 等）原样放在这里，生成时一字不改地写回。'
    },
    {
      type: 'rs_stmt_raw',
      message0: '原样 Rust 语句 %1',
      args0: [{ type: 'field_multilinetext', name: 'CODE', text: 'let x = 1;' }],
      previousStatement: 'rs_stmt', nextStatement: 'rs_stmt', colour: 60,
      tooltip: '打开项目时，认不出的语句原样放在这里，生成时一字不改地写回。可以直接在这里改 Rust。'
    }
  ];

  /* 名称自动补全字段：继承 Blockly.FieldTextInput，
     只在编辑器输入框上挂一个 datalist，不改值校验（随便填什么名字都不报错）。 */
  function registerNameField() {
    var B = global.Blockly;
    if (!B || typeof B.FieldTextInput !== 'function' || !B.registry ||
        !B.registry.register || !B.registry.Type) return false;
    try {
      var Base = B.FieldTextInput;
      var FSNameField = class extends Base {
        static fromJson(a) { return new this(a.text, undefined, a); }
        widgetCreate_() {
          var el = super.widgetCreate_();
          try {
            if (el) {
              el.setAttribute('list', 'fs-name-list');
              el.setAttribute('autocomplete', 'off');
            }
          } catch (e) { /* 补全只是锦上添花，失败不影响输入 */ }
          return el;
        }
      };
      B.registry.register(B.registry.Type.FIELD, 'field_fsname', FSNameField);
      return true;
    } catch (e) { return false; }
  }

  var defined = false;
  function define() {
    if (defined) return;
    if (!global.Blockly || !global.Blockly.defineBlocksWithJsonArray) {
      throw new Error('Blockly 核心未加载（检查 index.html 里 vendor/ 脚本顺序）');
    }
    var ok = registerNameField();
    DEFS.forEach(function (def) {
      for (var i = 0; i < 12; i++) {
        var arr = def['args' + i];
        if (!arr) continue;
        arr.forEach(function (a) {
          if (a._auto) {
            a.type = ok ? 'field_fsname' : 'field_input';
            delete a._auto;
          }
        });
      }
    });
    global.Blockly.defineBlocksWithJsonArray(DEFS);
    defined = true;
  }

  var API = {
    DEFS: DEFS, define: define, ensureExtras: ensureExtras,
    RET_OPTIONS: RET, TYPE_OPTIONS: TYPE, DECL_TYPE_OPTIONS: DECL_TYPE,
    DERIVE_OPTIONS: DERIVE
  };
  global.FSBlocks = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
