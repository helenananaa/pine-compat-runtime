# `commission_type="percent"` 字符串写法（2026-12-12）

在合并 #39 后的 main 上，10-29 冻结策略库（7,255 份）里有 19 份源码的首个错误是 `strategy` 的 `commission_type` 取值不受支持（`E_CALL_ARG_VALUE`）。

去掉注释后扫描源码，没有写成 `strategy.commission.*` 常量的 `commission_type` 参数值如下：

| 写法 | 版本 | 源码数 | 本次之前 |
| --- | --- | ---: | --- |
| `"percent"` 或 `'percent'` | v5 | 7 | 已接受 |
| `"percent"` | v4 | 13 | 拒绝 |
| `"percent"` | v3 | 1（FMZ 摘录，`commission_value=0.0`） | 拒绝 |
| `strategy.cash` | v5 | 4 | 拒绝（这是下单数量类型） |
| `'strategy.commission_percent'` | v5 | 1 | 拒绝 |
| `format.percent` | v6 | 1 | 拒绝 |

另有 2 份传的是变量，取值不在编译期确定。

## 依据

2026-12-12 在浏览器中核对：

- **TradingView 手册**
  - [v4 参考手册](https://www.tradingview.com/pine-script-reference/v4/#fun_strategy)：`commission_type` 的类型是 `const string`，允许的值只列了三个 `strategy.commission.*` 常量，没有写默认值。
  - [v5 参考手册](https://www.tradingview.com/pine-script-reference/v5/#fun_strategy)：明确写着默认值是 `strategy.commission.percent`，而且这项设置可以在策略的 Properties 里修改。
  - 两版手册都没写这三个常量对应的字符串值。
- **TradingView 上公开发布的 v4 策略 [Trend Surfers - Premium Breakout + Alerts](https://www.tradingview.com/script/w91kwvnX-Trend-Surfers-Premium-Breakout-Alerts/)**
  - 源码里生效的 `strategy()` 写的是 `commission_type="percent", commission_value=0.04`。
  - 页面上策略报告的 Properties 显示 `Commission: 0.04 %`。初始资金 100,000 和按 100% 权益下单也与源码声明一致。
  - 只有 pyramiding 显示 1，而源码没有声明这一项，说明作者在设置里改过它。所以报告属性不一定全部来自源码，但佣金与声明完全一致。
- **另一份公开的 v4 策略 [Super Guppy Strategy](https://www.tradingview.com/script/vPStjyWz-Super-Guppy-Strategy/)**
  - 源码里也写了 `commission_type="percent"`。TradingView 只允许发布能编译的脚本，所以这说明 v4 能编译这种写法。
  - 但这个页面上的策略报告属于另一个脚本，所以不拿它当佣金语义的证据。
- **反例**
  - Strategy Myth-Busting #8 源码里的 `'percent'` 在一行被注释掉的 `strategy()` 里，不算证据。
  - 它报告里的佣金（0 %）也与生效那行的声明（0.075）不同，说明报告属性可能被作者改过。

即使 TradingView 不认 `"percent"`、改用默认值，结果也还是按百分比收佣金。v5 手册写明了这个默认值；v4 的 Trend Surfers 报告也显示按声明值的百分比收取。

试过在 TradingView 的 Pine 编辑器里直接显示这三个常量的字符串值，但把脚本加到图表需要登录，所以没有验证。

## 已实现行为

- Pine v4 和 v5 里，`commission_type` 的编译期字符串值为 `"percent"` 时，等同于 `strategy.commission.percent`。单引号和双引号都可以。以前只对 v5 生效。
- v1–v3 和 v6 写 `"percent"` 仍然拒绝：v3 只有 1 份 FMZ 摘录，v6 没有任何证据。
- 其他字符串（例如 `"cash_per_order"`、大写的 `'Percent'`）仍然拒绝。
- 写错类型的常量（例如 `strategy.cash`）仍然拒绝。

## 验证

- `crates/pine-sema/src/tests/type_inputs_outputs.rs`：v4 双引号和 v5 单引号写法都得到 `StrategyCommission::Percent(0.04)`；v3、v6、`"cash_per_order"`、`'Percent'` 都报 `E_CALL_ARG_VALUE`。
- `crates/pine-runtime/tests/strategy_percent_commission_string.rs`：v4 和 v5 用两种引号写 `"percent"`，在四种执行模式下公开输出都与写 `strategy.commission.percent` 的源码相同。交易利润也比不收佣金时少 1 以上，说明佣金确实被扣除。

### 云端复测

用同一份 7,255 份策略库（512 根合成 K 线，`V-BTC-SPOT`、1 分钟、默认参数），在云端分别跑 main（`79d1683b`）和本分支（`01605914`），逐份比较完整运行输出：

| 指标 | main | 本分支 |
| --- | ---: | ---: |
| 编译准入 | 6,242 | 6,254 |
| `runtime_passed` | 5,445 | 5,455 |
| 缺少执行时钟（`missing_execution_clock`） | 79 | 81 |
| 首个错误是 `commission_type` 取值不受支持 | 19 | 6 |

- **新增准入 12 份**：全部是写 `"percent"` 的 v4 策略，包括 Trend Surfers 和 Super Guppy。其中 10 份跑通，2 份需要宿主提供执行时钟。
- **无副作用**：没有新增拒绝，也没有分类变化；原来已准入的 6,242 份输出全部不变。
- **仍被拒绝的 v4 源码 1 份**：这是一份 FMZ 摘录，现在报它自己的下一个错误：`ta.lowest` 的 `length` 传了 input float（`E_CALL_ARG_TYPE`）。
- **剩下 6 份 `commission_type` 拒绝**：
  - 1 份 v3 的 `"percent"`；
  - 4 份 `strategy.cash`；
  - 1 份 `'strategy.commission_percent'`。
