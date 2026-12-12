# `strategy.exit` 的 `na` 价位审计（2026-12-11）

**2026-12-12 更新**　本文记录当时的结果。关于全部价位为 `na` 时保留旧触发价的推断
已由 [TradingView 原生对照](EXIT_NATIVE_20261212.md) 修正。单个空价位仍不影响另一条有效腿。

这是 [10-29 修复报告](STRATEGY_COMPAT_FIXES_20261029.md) 里排在下一轮的结果正确性审计：
复测中有 **174 份**完成源码带 `E_STRATEGY_EXIT_PRICE`，**61 份**带
`E_STRATEGY_EXIT_TICKS`。

## 结论

两类诊断的主要来源相同。`strategy.exit` 原先按“参数有没有写”选择订单形状，
不看参数当次的值。参数写了、但当次求值为 `na` 时，会被当作非法价位：报诊断，
并丢掉整次调用，包括同一调用里有效的另一条腿。

这个运行时的算术会把非有限结果归一化为 `na`（`finite_float_or_na`）。因此脚本
能传给 `strategy.exit` 的非有限价位，实际上只有 `na`。原计划要区分的四类：

- 缺省 `na`；
- 没有有效的退出参数；
- 尚无持仓；
- 源码计算结果。

在这个运行时里，它们都归到同一个来源：价位当次为 `na`。
“尚无持仓”这类通常是 `stop = strategy.position_avg_price * 0.98` 这样的写法：
空仓时均价为 `na`，而价格检查排在持仓检查之前，所以每个空仓 bar 都会报诊断。

TradingView 参考手册把这些价位参数的默认值写作 NaN，即 `na` 等于没写。10-29 的
`strategy.entry/order` 修复用的也是这条规则。

## 已实现行为

每个价位参数（`stop`、`limit`、`profit`、`loss`、`trail_price`、`trail_points`、
`trail_offset`）在每次调用时只求值一次。值为 `na` 的参数按未指定处理，再用剩下
的价位选择订单形状。

| 调用 | 之前 | 之后 |
| --- | --- | --- |
| `stop=na` | 报 `E_STRATEGY_EXIT_PRICE`，不下单 | 不下单，无诊断 |
| `stop=na, profit=250` | 报价格诊断，整次调用丢弃 | 只挂 profit 腿 |
| `stop=95, profit=na` | 报 tick 诊断，整次调用丢弃 | 只挂 stop 腿 |
| `loss=na, limit=x`、`loss=x, limit=na` 等 | 报诊断，整次调用丢弃 | 只挂有值的那条腿 |
| `trail_price=na, trail_offset=50` | 报诊断 | 不下单，与没有激活价位时一致 |
| 省略 `from_entry`，带 `qty`，`stop=na, limit=x` | 不下单 | 按只写 `limit` 处理 |

保持不变的部分：

- 同时写了同侧绝对价位和相对价位（如 `stop` 和 `loss`）、或带 trailing 的组合
  调用，原本就走组合解析器，它已把 `na` 当未指定。这类调用的路由和结果不变。
- 负的 tick 距离、非法 mintick、数量等检查保留；broker 层对非有限价格的检查
  也保留。
- 全部价位都是 `na` 时，不下新单，也不改动同 id 的已有挂单。这与之前一致，
  只是不再报诊断。

另一处行为变化：价位参数现在在选择订单形状之前统一求值。原先在若干提前返回的
分支里（如省略 `from_entry` 但形状不合格、不支持的 trailing 组合），价位表达式
不会被求值。现在只要调用执行，就会求值一次，与 Pine 每次调用都对实参求值的规则
一致。这只影响写在价位参数里的有状态函数调用。

## 验证

新增 `crates/pine-runtime/tests/strategy_exit_na_levels.rs`。每组都在 historical、
incremental、realtime、forming 四种执行模式下运行，并与不写该参数的脚本逐项比对
orders、trades、position、equity、alerts 和 plots，同时要求没有诊断：

- 17 种腿组合 × 4 种 `na` 写法（`na`、`float(na)`、除以零、条件表达式）× v5/v6；
- 省略 `from_entry` 的 5 种组合；
- 价位先为 `na`、之后才有值的写法，对照“有值后才调用”的脚本；每个 bar 都用
  `strategy.position_avg_price` 计算止损的写法，对照“有持仓才调用”的脚本；
- v4 的 `profit` 加 `trail_points` 写法；
- 每个价位参数每次调用只求值一次；`na` 腿去掉后，负的 tick 距离仍报
  `E_STRATEGY_EXIT_TICKS`。

原有测试 `strategy_exit_bracket_invalid_downside_price_preempts_upside_tick_diagnostic`
的前提是 `na` 止损属于非法价格，现已不成立，改为
`strategy_exit_bracket_na_downside_price_leaves_the_upside_tick_leg`。

验证在 GitHub Actions CI 上完成，本机没有编译。

### 私有语料回归复测

语料是一份私有快照，包含项目 fixtures 和 `.local` 研究资料，以及 TradingView 原生
参考输出，采集于 2026-12-11。复测在 GitHub Actions 上进行：main（`b9666e36`）和本
分支（`eb3910ea`）各编译一版 CLI，在同一份固定种子的 1,000 根合成 1 分钟 K 线上，
运行快照里全部 828 个唯一策略脚本。

- 两版都是 724 个可执行、693 个运行完成；其中 481 个下过单，336 个有成交。
- 两版的 strategy 输出和 plots 按 JSON 哈希逐个比较，**0 处不同**。诊断也相同：
  `E_STRATEGY_MARGIN` 15 个、`E_STRATEGY_EXIT_QTY` 1 个。
- 三个 TradingView 原生对照案例两版都通过：AlphaTrend（BTC 日线）、Bitduke
  （ETH 日线）、SSL Hybrid（ETH 日线）。SSL Hybrid 使用
  `stop=strategy.position_avg_price`。

这批脚本在 main 上本来就没有 `E_STRATEGY_EXIT_PRICE/TICKS`，因此这次复测只能证明
没有回归，不能证明修复对那 174/61 份的效果。

### 原始 174/61 份复测

这 174 份和 61 份原始第三方源码后来整理进了私有语料。规范化后共 235 份，原始文件
238 份，两组之间没有交集。复测条件与 10-29 相同：冻结的 512 根合成 K 线（SHA-256
`d71c8d58…`）、`V-BTC-SPOT`、1 分钟、默认参数。复测在 GitHub Actions 上进行，对比
修复前的 main（`b9666e36`）和合并后的 main（`51fd6a34`）。

| 指标 | 修复前 | 修复后 |
| --- | ---: | ---: |
| 带 `E_STRATEGY_EXIT_PRICE` 的源码 | 174 | **0** |
| `E_STRATEGY_EXIT_PRICE` 出现次数 | 65,675 | 0 |
| 带 `E_STRATEGY_EXIT_TICKS` 的源码 | 61 | **2** |
| `E_STRATEGY_EXIT_TICKS` 出现次数 | 28,894 | 446 |
| 没有任何诊断的源码（共 235） | 0 | 223 |
| 其中 174 份批次 | 0 | 165 |

修复前的结果在全部 235 份上与 10-29 修复后的历史诊断和输出数量一致（0 处差异），
说明复测条件确实复现了当时的环境。

完整策略输出（orders、trades、position、equity、alerts，不含 diagnostics）按规范化
哈希比较：

- **232 份完全相同**。174 份批次里没有任何输出变化：这批被丢弃的调用里没有会产生
  成交的有效腿，修复后只是诊断消失。
- **3 份变化，都来自 61 份 tick 批次**，都是之前被连带丢掉的有效腿现在生效了：

  | 写法 | orders/trades 前 → 后 |
  | --- | --- |
  | `profit` 按首次信号前一直为 `na` 的价格计算 | 202/180 → 394/201 |
  | 固定 `profit`，`loss` 是从未赋值的 `var float … = na` | 12/11 → 24/12 |
  | 用 `x >= 1 ? x : na` 关闭某条腿 | 18/9 → 34/17 |

剩下的诊断都是真实的非法值或分类变化：

- 2 份仍报 `E_STRATEGY_EXIT_TICKS`（各 223 次，前后不变）。它们把 `trail_offset`
  写成持仓均价的负数倍，偏移为负，属于非法输入。
- 1 份有 26 次调用从 `E_STRATEGY_EXIT_TICKS` 变为 `E_STRATEGY_EXIT_QTY`。原先 `na`
  tick 先拦下了调用；现在调用继续往下走，被它本身非法的数量拦下，输出不变。
- 其余诊断前后一致：`E_STRATEGY_EXIT_QTY` 6 份、`E_STRATEGY_MARGIN` 3 份、
  `E_STRATEGY_PRICE` 1 份、`W_MAGNIFIER_FALLBACK` 1 份。

## 局限

- 全库其余约 7,000 份源码没有重跑。它们在 10-29 没有这两类诊断，但本次改动也影响
  少数其他路径（价位提前求值、省略 `from_entry` 且带 `qty` 的调用），这一点没有在
  全库上确认。
- 行情是合成数据，这些源码也没有 TradingView 原生对照。依据是参考手册的默认值
  说明和 10-29 的同类修复。全部价位为 `na` 时保留已有挂单的做法，尚未与
  TradingView 原生行为核对。
