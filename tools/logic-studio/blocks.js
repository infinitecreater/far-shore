/*!
 * blocks.js — FAR SHORE Logic Studio 的积木定义
 *
 * 这是「开发游戏用的可视化编程器」：拖积木 → 生成 Rust 游戏逻辑源码。
 * 不编辑物品 / 配方 / 建筑等游戏内容数据。
 *
 * 连接类型：
 *   gl_top   入口块（系统 / 程序 / 自检），只能放在最外层
 *   gl_stmt  语句块，串在入口块的 DO 槽或控制流里
 *   gl_value 值块，插在表达式输入里
 *
 * 扩展点 1：加一种积木 = 在 DEFS 里加一个定义 + index.html 的 toolbox 加一项
 *                        + generators.js 里加对应的生成分支。
 */
(function (global) {
  'use strict';

  var DEFS = [
    /* ── 入口：三种可生成的 Rust 结构 ───────────────────────────── */
    {
      type: 'gl_system',
      message0: '每日系统 %1  优先级 %2',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'irrigation' },
        { type: 'field_number', name: 'PRIORITY', value: 40, min: 0, precision: 1 }
      ],
      message1: '每天执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'gl_stmt' }],
      previousStatement: 'gl_top', nextStatement: 'gl_top',
      colour: 290,
      tooltip: '生成 pub struct XxxSystem + impl DaySystem（对齐框架 demo 的 trait）'
    },
    {
      type: 'gl_program',
      message0: '机器人程序 %1  操作预算 %2',
      args0: [
        { type: 'field_input', name: 'NAME', text: 'greenhouse_round' },
        { type: 'field_number', name: 'BUDGET', value: 64, min: 1, precision: 1 }
      ],
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'gl_stmt' }],
      previousStatement: 'gl_top', nextStatement: 'gl_top',
      colour: 210,
      tooltip: '生成 pub fn <name>(w: &mut World) -> Vec<String>，对应 §16 机器人脚本'
    },
    {
      type: 'gl_check',
      message0: '自检项 %1',
      args0: [{ type: 'field_input', name: 'NAME', text: '新检查' }],
      message1: '断言 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'gl_stmt' }],
      previousStatement: 'gl_top', nextStatement: 'gl_top',
      colour: 330,
      tooltip: '生成 suite.add(name, |w| { ... Ok(()) })，粘到 main.rs::run_selftest()'
    },

    /* ── 语句：控制流 + 世界操作 ─────────────────────────────────── */
    {
      type: 'gl_if',
      message0: '如果 %1',
      args0: [{ type: 'input_value', name: 'COND', check: 'gl_value' }],
      message1: '则 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'gl_stmt' }],
      message2: '否则 %1',
      args2: [{ type: 'input_statement', name: 'ELSE', check: 'gl_stmt' }],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 30,
      tooltip: '条件语句；浮点相等会自动改用 1e-4 容差比较'
    },
    {
      type: 'gl_repeat',
      message0: '重复 %1 次',
      args0: [{ type: 'field_number', name: 'N', value: 3, min: 1, max: 10000, precision: 1 }],
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'gl_stmt' }],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 30,
      tooltip: 'for _ in 0..N；N 上限 10000（§16 沙箱操作预算）'
    },
    {
      type: 'gl_while',
      message0: '当 %1 时循环',
      args0: [{ type: 'input_value', name: 'COND', check: 'gl_value' }],
      message1: '执行 %1',
      args1: [{ type: 'input_statement', name: 'DO', check: 'gl_stmt' }],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 30,
      tooltip: '自动插入 __budget 上限，保证休眠期 tick 不会死循环'
    },
    {
      type: 'gl_set_var',
      message0: '变量 %1 %2 %3',
      args0: [
        { type: 'field_input', name: 'KEY', text: 'my_key' },
        {
          type: 'field_dropdown', name: 'MODE',
          options: [['设为', 'set'], ['加上', 'add'], ['减去', 'sub'], ['乘以', 'mul']]
        },
        { type: 'input_value', name: 'VALUE', check: 'gl_value' }
      ],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 160,
      tooltip: 'w.set_var(...)；通用变量表，不用改 World 结构体定义'
    },
    {
      type: 'gl_set_stock',
      message0: '设置库存 %1 为 %2 kg',
      args0: [
        { type: 'field_input', name: 'ITEM', text: 'water' },
        { type: 'input_value', name: 'KG', check: 'gl_value' }
      ],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 160,
      tooltip: 'w.execute(Command::Set { item, kg }) —— 必须走单一写入口'
    },
    {
      type: 'gl_produce',
      message0: '生产 %1  × %2',
      args0: [
        { type: 'field_input', name: 'RECIPE', text: 'auto_charcoal' },
        { type: 'field_number', name: 'TIMES', value: 1, min: 1, max: 1000, precision: 1 }
      ],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 160,
      tooltip: 'w.execute(Command::Produce { recipe, times })；缺料会被 Err 吞掉并记日志'
    },
    {
      type: 'gl_robot',
      message0: '机器人 %1  目标 %2  参数 %3',
      args0: [
        {
          type: 'field_dropdown', name: 'OP',
          options: [
            ['move_to 移动', 'move_to'], ['transfer 搬运', 'transfer'],
            ['operate 操作设备', 'operate'], ['sense 传感', 'sense'],
            ['wait 等待', 'wait'], ['charge 充电', 'charge'],
            ['measure 代测', 'measure'], ['log 记录', 'log']
          ]
        },
        { type: 'field_input', name: 'TARGET', text: 'greenhouse' },
        { type: 'field_input', name: 'ARG', text: '' }
      ],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 210,
      tooltip: '§16 机器人原语；生成带 TODO(P2) 的可编译占位，P2 实现后替换真实调用'
    },
    {
      type: 'gl_log',
      message0: '写日志 %1',
      args0: [{ type: 'field_input', name: 'MSG', text: 'ok' }],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 120,
      tooltip: 'log.push(format!("d{} ...", w.day))'
    },
    {
      type: 'gl_comment',
      message0: '注释 %1',
      args0: [{ type: 'field_input', name: 'TEXT', text: '说明' }],
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 60,
      tooltip: '输出为 Rust 行注释'
    },
    {
      type: 'gl_break',
      message0: '跳出循环',
      previousStatement: 'gl_stmt', nextStatement: 'gl_stmt',
      colour: 30,
      tooltip: 'break;（只在循环体内有意义，校验会提示游离使用）'
    },

    /* ── 值：表达式 ─────────────────────────────────────────────── */
    {
      type: 'gl_number',
      message0: '%1',
      args0: [{ type: 'field_number', name: 'NUM', value: 1, precision: 0.001 }],
      output: 'gl_value', colour: 230,
      tooltip: 'f32 数字字面量'
    },
    {
      type: 'gl_var',
      message0: '变量 %1',
      args0: [{ type: 'field_input', name: 'KEY', text: 'weather_coeff' }],
      output: 'gl_value', colour: 160,
      tooltip: 'w.var("key")'
    },
    {
      type: 'gl_stock',
      message0: '库存 %1 kg',
      args0: [{ type: 'field_input', name: 'ITEM', text: 'straw' }],
      output: 'gl_value', colour: 160,
      tooltip: 'w.get("item")'
    },
    {
      type: 'gl_world',
      message0: '世界 %1',
      args0: [{
        type: 'field_dropdown', name: 'FIELD',
        options: [
          ['当前天 day', 'day'], ['种子 seed', 'seed'],
          ['天气系数', 'weather'], ['电池电量', 'battery'],
          ['不变量错误数', 'errors']
        ]
      }],
      output: 'gl_value', colour: 160,
      tooltip: '读 World 的确定性状态，不用改引擎'
    },
    {
      type: 'gl_compare',
      message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'gl_value' },
        {
          type: 'field_dropdown', name: 'OP',
          options: [['<', 'LT'], ['<=', 'LE'], ['>', 'GT'], ['>=', 'GE'],
                    ['=', 'EQ'], ['≠', 'NEQ']]
        },
        { type: 'input_value', name: 'B', check: 'gl_value' }
      ],
      output: 'gl_value', colour: 20,
      tooltip: '= / ≠ 会生成 (a-b).abs() < 1e-4 的容差比较，避免 f32 精度坑'
    },
    {
      type: 'gl_logic',
      message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'gl_value' },
        { type: 'field_dropdown', name: 'OP', options: [['且', 'AND'], ['或', 'OR']] },
        { type: 'input_value', name: 'B', check: 'gl_value' }
      ],
      output: 'gl_value', colour: 20,
      tooltip: '&& / ||'
    },
    {
      type: 'gl_not',
      message0: '非 %1',
      args0: [{ type: 'input_value', name: 'A', check: 'gl_value' }],
      output: 'gl_value', colour: 20,
      tooltip: '!expr'
    },
    {
      type: 'gl_arith',
      message0: '%1 %2 %3',
      args0: [
        { type: 'input_value', name: 'A', check: 'gl_value' },
        {
          type: 'field_dropdown', name: 'OP',
          options: [['+', 'ADD'], ['-', 'SUB'], ['×', 'MUL'], ['÷', 'DIV']]
        },
        { type: 'input_value', name: 'B', check: 'gl_value' }
      ],
      output: 'gl_value', colour: 230,
      tooltip: '除法自动用 max(f32::EPSILON) 保护，不会 panic'
    },
    {
      type: 'gl_hash',
      message0: '确定性随机 %1 取 0..%2',
      args0: [
        { type: 'field_input', name: 'TAG', text: 'weather' },
        { type: 'field_number', name: 'N', value: 100, min: 1, precision: 1 }
      ],
      output: 'gl_value', colour: 20,
      tooltip: 'hash64(w.seed, w.day, id64("tag"), 0) % N —— 禁止 rand()，保证 60 天回放一致'
    },
    {
      type: 'gl_sensor',
      message0: '传感器 %1  @ %2',
      args0: [
        { type: 'field_input', name: 'SENSOR', text: 'soil_moisture' },
        { type: 'field_input', name: 'TARGET', text: 'greenhouse' }
      ],
      output: 'gl_value', colour: 210,
      tooltip: '读 w.var("sensor_x")；P2 实现传感器后由引擎写入（§16 / §27）'
    }
  ];

  function define() {
    if (!global.Blockly || !global.Blockly.defineBlocksWithJsonArray) {
      throw new Error('Blockly 核心未加载（检查 index.html 里 vendor/ 脚本顺序）');
    }
    global.Blockly.defineBlocksWithJsonArray(DEFS);
  }

  var API = { DEFS: DEFS, define: define };
  global.FSBlocks = API;
  if (typeof module !== 'undefined' && module.exports) module.exports = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
