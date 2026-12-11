# strategy.close 平光仓位时撤销未指定 from_entry 的平仓单（2026-12-11）

## 发现经过

用完整的 7,255 份 10-29 冻结策略库（512 根合成 K 线，`V-BTC-SPOT`、1 分钟、默认参数），在云端分别跑 v0.4.0（`b9666e36`）和合并 #35、#37 后的 main（`c7e7f453`），然后逐份比较完整运行输出（比较时去掉 strategy diagnostics 字段）。

| 指标 | v0.4.0 | main |
| --- | ---: | ---: |
| 编译准入 | 6,186 | 6,190 |
| `runtime_passed` | 5,395 | 5,399 |
| 有 `E_STRATEGY_EXIT_PRICE` 的源码 | 174 | 0 |
| 有 `E_STRATEGY_EXIT_TICKS` 的源码 | 61 | 2 |
| 工具失败（超时、崩溃、非法输出） | 0 | 0 |

- 新增准入的 4 份正是 10-29 记录的 `accdist` v3 源码。
- 没有新增拒绝。
- 有 230 份只少了退出诊断，输出不变。

4 份输出有变化：

- 其中 3 份就是 [na 退出价位复测](STRATEGY_EXIT_NA_LEVELS_20261211.md)里已确认的 ticks61 源码，变化是恢复了被丢掉的有效平仓腿。
- 剩下 1 份 v5 策略（Kahlman HullMA / WT Cross Strategy，源码 SHA 前缀 `d233e941508f`）在第 383 根开空，同一根就按入场价平掉，盈亏为 0；v0.4.0 的这笔空单持有到第 431 根。

这份脚本在持多期间，每根 K 线都会不指定 `from_entry` 地调用 `strategy.exit("SHORT", stop=priceStopS, limit=exitTP, qty_percent=50)`。持多时 `priceStopS` 为 na：

- 按 #35 的规则，这个调用变成只有限价的平仓单。
- v0.4.0 把同时写了 stop/limit、未指定 `from_entry`、又按比例计量的调用整个忽略。

多头被 `strategy.close("LONG")` 全部平掉后，这张单子并没有被撤销。250 多根 K 线后开空单时，它又挂到了空单上：数量仍是多头仓位的 50%，限价也高于市价，所以立即成交。

## 根因

broker 的 `strategy.close(id)` 在平光仓位时只撤销 `from_entry == id` 的平仓单，见 `crates/pine-runtime/src/strategy/broker/close_orders.rs`。下面两条路径都会清掉不指定 `from_entry` 的平仓单，只有这条路径没有：

- `strategy.close_all`：只保留挂在待成交入场单上的平仓单；
- 平仓单成交后仓位归零：清空全部平仓单。

[CONFORMANCE](CONFORMANCE.md) 里 Stage 13 Slice 20 的约定是：不指定 `from_entry` 的平仓单"持续作用于之后开的仓，直到仓位平掉"。这个缺陷违反的正是这条约定。

用云端最小复现，两个版本各跑一次：

1. 第 10 根开多；
2. 持多期间每根调用一次 `strategy.exit("X", …)`，价位定在多头碰不到的地方；
3. 第 14 根 `strategy.close("L")`；
4. 第 30 根开空。

| 平仓单 | v0.4.0 | main（#35 后） |
| --- | --- | --- |
| `limit=close * 1.5, qty_percent=50` | X 平掉新空单 | X 平掉新空单 |
| `stop=na, limit=close * 1.5, qty_percent=50` | 调用被忽略 | X 平掉新空单 |
| `limit=close * 1.5`（全部数量） | X 平掉新空单 | X 平掉新空单 |
| `stop=close * 0.5, qty_percent=50` | X 平掉新空单 | X 平掉新空单 |
| `"L", limit=close * 1.5, qty_percent=50` | 正确撤销 | 正确撤销 |

可见这个缺陷 v0.4.0 就已经存在，和止损、限价、计量方式都无关；#35 只是让 na 止损的写法也进入了这条路径。

## 修复

`strategy.close(id)` 平光仓位时，除了撤销 `from_entry == id` 的平仓单，也撤销不指定 `from_entry` 的平仓单（包括尚未换算的相对价位单），与 `strategy.close_all` 一致。部分平仓不变：仓位还在，这类平仓单继续作用于剩下的仓位。

## 验证

- `tests/strategy_close_all_entry_exits.rs`：
  - 在 v4/v5/v6 和历史、增量、实时、forming 四种模式下，覆盖上表的单一价位、括号、固定数量、按比例和 na 止损写法。
  - 每种写法都要求和绑定 `"L"` 的同一脚本输出完全相同，X 不成交，最终持有空单。
  - 另一组部分平仓的用例要求 X 继续平掉剩下的 1 张。
- broker 单元测试覆盖全部平仓撤单、部分平仓保留。
- 验证在 GitHub Actions CI 上完成，本机没有编译。

### 云端复测

最小复现在修复后的提交上重跑：
- 前四种写法不再平掉新空单；
- 绑定 `"L"` 的写法不变；
- 部分平仓后，X 仍在第 6 根平掉剩下的 1 张。

全库 7,255 份在同样冻结条件下比较 main（`c7e7f453`）与修复提交：编译准入（6,190）和各运行分类计数都不变，没有工具失败，只有 4 份输出变化。4 份都是残留平仓单不再挂到后来的入场单上：

| 源码 SHA 前缀 | 修复前 | 修复后 |
| --- | --- | --- |
| `d233e941508f`（Kahlman） | 空单在入场同一根按入场价被 SHORT/SHORT1 平掉 | 空单持有；第 429 根 LONG 平仓单（持空时只有限价）平掉 10%，第 431 根 `strategy.close` 平掉剩余部分 |
| `2439fec34ca5` | 第 99 根有一笔数量为 0 的 TP2 平仓成交 | 没有这笔；之后的 TP1 正常成交，订单 405 → 401 |
| `84f70e40a436` | 第 480 根新开的空单当根被残留的 EXIT 平掉 | 空单由脚本在第 481 根的 `strategy.close` 平掉，订单数不变 |
| `fa73affa83d4` | 第 38 根新开的空单在第 39 根被残留的 LONG 平仓单整笔平掉 | 空单按脚本在第 40、44、48 根分三次 `strategy.close`，订单 42 → 56 |

Kahlman 修复后多了 2 条 `E_STRATEGY_EXIT_QTY`（保留数量必须为正）：几张按比例的平仓单把空单数量全部占满后，再下单就没有可用数量了。这是已有的保留数量规则，以前被残留平仓单的成交提前掩盖了。

## 局限

- 没有 TradingView 原生运行对照。"平仓后撤单"依据的是 TradingView 文档里平仓单与入场单的绑定关系，以及本项目已有的 close_all 规则。
- 强平（margin call）路径按单个入场单 id 撤单，本次没有改动。
- 按静态规则粗略统计，全库有 133 份能正常运行的策略同时用了不指定 `from_entry` 的平仓单和 `strategy.close`，但在冻结行情下只有上面 4 份的输出实际改变。
