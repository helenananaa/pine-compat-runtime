# 同名加仓、分批退出与 FIFO 复核（2026-12-12）

[Issue #49](https://github.com/helenananaa/pine-compat-runtime/issues/49) 接续
[#47 的数量边界](NATIVE_EXIT_QUANTITY_20261212.md) 和
[#48 的形成中回放](NATIVE_FORMING_REPLAY_20261212.md)。修复前为 `d4fa2ccff`。
沿用 COINBASE:ETHUSD 日线、价格步长 0.01、数量精度 4、点值 1 和 Pine 实读行情，
比较截至 2026-12-11 的 3,855 根已确认 K 线。

## 结果

前三份使用 [#46 的交易列表](NATIVE_EXIT_CHANGES_20261212.md)。
第四份来自全库回放，本轮在 Chrome 的 TradingView 编辑器内另行运行。
四份的开平日期、开平价格、带方向数量、逐笔顺序和期末净仓均与原生一致。

| 样本 | 旧版平仓 | 原生平仓 | 新版平仓 | 期末净仓 |
| --- | ---: | ---: | ---: | ---: |
| p14 | 1,515 | 216 | 216 | 0 |
| p19 | 812 | 141 | 141 | 0 |
| p22 | 1,491 | 677 | 677 | 0.1352 |
| Lots4906，源码摘要 `f6abb49e` | 332 | 227 | 227 | 3 |

前三份合计 1,034 笔。另计 Lots4906 后为 1,261 笔。
按现有美元显示模型，p14 有 4 行、p19 有 2 行的单笔净盈亏与导出值不同，
最大绝对差为 0.000377 美元。本轮未改变金额精度或匹配阈值。

## 为什么报表只剩一笔，仍无法继续加仓

设置 `pyramiding=2`，第一笔买入 10，分别退出 10% 和 50%，余 4。
第二笔同名买入 8，按其原始数量退出 0.8 和 4。FIFO 报表先从旧仓扣掉 4，
再从新仓扣掉 0.8。此时 Pine 读到 `strategy.opentrades=1`，持仓为 7.2。
但这两笔入场各自还有 4 和 3.2 未被自己的退出单消耗，原生拒绝了随后的第三次加仓。
同样的初始仓位若直接用 `strategy.close` 平掉 11，则允许第三次加仓。

解释器现在分别记录每笔入场的原始数量、未退出数量及已使用的退出 ID，
按入场来源计算退出和加仓名额。成交、手续费及公开持仓仍按实际分配记录。
在同一持仓内，普通分批退出可以等待后续匹配入场。等待时不预占数量，
显式取消或完全平仓后不再沿用。具名 OCA 组和跟踪退出保留各自的处理路径。

## 五组原生实验

在 Chrome 独立标签页中分别运行并导出以下 v5 策略。脚本未保存或发布。
五组共 127 笔全部按序匹配。另从订单注释读取 41 个不同的脚本观察点，
核对持仓笔数、净仓、前两笔数量和平均成本。数值一致，绝对误差小于 1e-7。

| 实验 | 检查项 | 原生与本地平仓 |
| --- | --- | ---: |
| Lots4901 | 同名多仓、10% 配合 20%、50% 或 90% 退出、再次加仓 | 26 |
| Lots4902 | 同根先下退出或先下入场、重新定价、分次退出 | 28 |
| Lots4903 | 同名和不同名入场，部分退出、直接平仓与反向净额订单 | 23 |
| Lots4904 | 单次挂单后延迟加仓、取消、改用另一入场 ID | 24 |
| Lots4905 | Lots4901 的空头对照 | 26 |

以下为可独立运行的多头实验。空头对照将方向换为 `strategy.short`，
将所有限价换为 90000。日期按 UTC 日线计算。

```pine
//@version=5
strategy("Lots4901", overlay=true, pyramiding=2, initial_capital=1000000)
d=int((time-1722124800000)/86400000)
if d>=0 and d<40
    z=int(d/10)
    i=d%10
    note=str.tostring(strategy.opentrades)+"|"+str.tostring(strategy.position_size)+"|"+str.tostring(strategy.opentrades.size(0))+"|"+str.tostring(strategy.opentrades.size(1))+"|"+str.tostring(strategy.position_avg_price)
    if i==0 or i==2 or i==4 or i==6
        strategy.entry("A",strategy.long,qty=i==0?10:i==2?8:i==4?12:6,comment=note)
    if i>=1 and i<8
        strategy.exit("P","A",limit=1,qty_percent=10)
        if z==0
            strategy.exit("Q",limit=1,qty_percent=50)
        if z==1
            strategy.exit("Q","A",limit=1,qty_percent=50)
        if z==2
            strategy.exit("Q",limit=1,qty_percent=20)
        if z==3
            strategy.exit("Q",limit=1,qty_percent=90)
    if i==8
        strategy.close_all(comment=note)
```

## 多张网格限价单

Lots4906 使用 v3 的 `strategy.order`。在 2017-06-21，四张买入限价单
依次以 225.87、170.86、115.85、60.84 成交。其后三个退出目标在当日回升时
依次以 170.87、225.87、280.88 成交。FIFO 显示最早的三笔已经平仓，
最后一张有效的退出指令仍属于最早的入场 ID。若仅按报表中可见的 ID 查找，
会漏掉目标或让已成交的退出单再次生效。

普通 `strategy.order` 限价现在与入场限价一样，买入向下、卖出向上对齐价格步长。
在同一根价格路径内，通用订单建立新的仓位后也会更新对应的退出数量。

## 覆盖范围

原 34 份有交易列表的样本中，完整匹配从 23 份增至 26 份，覆盖 13,548 笔。
另两组 35 份仍匹配 43,405 笔。Lots4906 和五组独立实验不计入这些数字。
p06、p07 仍在 bar 394 报负权益错误，p35 仍无交易。
p16、p21、p26、p30、p31、p32、p34、p36 仍有成交差异。其中 p36 从
159 笔变为 178 笔，原生 230 笔，首个差异仍为第 11 笔。

四份策略和五组实验均复跑批量、增量、实时历史、形成中回放，四种模式的策略输出一致。
7,255 份合成回放的成功名单未变，5,457 份成功、1,798 份失败。9 份输出改变，
其中 5 份平仓笔数发生变化。合成分钟线上的笔数不能与原生日线直接比较。
四份目标之外的第 5 份为 p36，合成平仓从 18 笔变为 19 笔。
另 186 份多周期和 79 份时钟样本均运行成功，批量与实时历史结果相同。
其中多周期样本 `7e7f426a` 输出改变但仍为 38 笔，时钟样本 `f65496e5`
从 28 笔变为 27 笔。这两份没有单独的原生验证。
早期 25 份对照的 3,675 笔仍然匹配，包括 Grid 的 1,855 笔。

## 复跑

```sh
cargo test --locked -p pine-runtime --test strategy_close_all_entry_exits --test strategy_market_batch
```

[摘要清单](native_pyramiding_20261212.csv) 记录了本地输入和原生 CSV 的 SHA-256。
前三份归档位于 `.local/native-pass-46/`，其余归档位于 `.local/native-pass-49/`。
五份独立实验没有第三方源文件，清单的原始源码摘要留空。
本机 `summary.csv`、`trades.csv`、`states.csv` 和 `amounts.csv` 分别列出
核验汇总、逐笔对照、脚本读数与显示金额差异。第三方源码、原始行情和报表不入库。
