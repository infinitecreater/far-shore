# vendor/ — Blockly 9.3.3（离线内置）

本目录是**固定版本**的 Blockly 浏览器包，随工具一起提交，保证完全离线可用：

| 文件 | 来源 | 大小 |
|---|---|---|
| `blockly_compressed.js` | `https://unpkg.com/blockly@9.3.3/blockly_compressed.js` | ~889 KB |
| `blocks_compressed.js` | `https://unpkg.com/blockly@9.3.3/blocks_compressed.js` | ~99 KB |
| `msg_en.js` | `https://unpkg.com/blockly@9.3.3/msg/en.js` | ~32 KB |

## 为什么固定 9.3.3

`generators.js` 依赖 `Blockly.serialization.workspaces.save()` 产出的 state 结构
（顶层 `blocks.blocks[]`、字段在 `fields`、串联子块在 `inputs.<name>.block` 与 `next.block`）。
这是 Blockly ≥ 9 的序列化格式。升级大版本前请先跑 `node tests/run.js`
并复核 `generators.js` 的 `topBlocks()` / `pairChain()`。

## 刷新方式

```bash
curl -L https://unpkg.com/blockly@9.3.3/blockly_compressed.js -o blockly_compressed.js
curl -L https://unpkg.com/blockly@9.3.3/blocks_compressed.js -o blocks_compressed.js
curl -L https://unpkg.com/blockly@9.3.3/msg/en.js -o msg_en.js
```

`index.html` 里的加载顺序是 **core → Msg 兼容垫片 → msg_en → blocks**，
改顺序会导致 `Blockly.Msg` 未定义而启动失败。

## 许可

Blockly 由 Google 以 Apache License 2.0 发布。此处仅原样分发压缩产物，未做修改。
