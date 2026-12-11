# 旧版成交量内建变量别名（2026-12-11）

这是 [10-29 策略库复测](STRATEGY_CORPUS_RETEST_20261029.md) 修复顺序里的第 5 项：
4 份 v3 源码因 `unknown symbol accdist` 被拒，其中 3 份只有这一类错误。

## 版本依据

2026-12-11 在浏览器中核对了 TradingView 官方参考手册。v1/v2 手册已不在线，返回 404。

| 名称 | v3 手册 | v4 手册 | v5/v6 名称 |
| --- | --- | --- | --- |
| `accdist` | 变量 | 变量，`series[float]` | `ta.accdist` |
| `iii`、`nvi`、`pvi`、`wad`、`wvad` | 未列出 | 变量，`series[float]` | `ta.*` |
| `pvt`（已有规则，仅 v4） | 未列出 | 变量 | `ta.pvt` |
| `tr`、`vwap`（已有规则，v1–v4） | 变量和函数 | 变量和函数 | `ta.tr`、`ta.vwap` |
| `obv`（已有规则，v1–v4） | 未列出 | 变量 | `ta.obv` |

## 已实现行为

新增 6 条按版本限定的值别名，均指向已有的 `ta.*` 实现：

- `accdist` 在 v3–v4 映射到 `ta.accdist`；
- `iii`、`nvi`、`pvi`、`wad`、`wvad` 只在 v4 映射到对应的 `ta.*`，与已有 `pvt` 规则一致。

别名只在没有同名用户变量时生效：用户自己声明的同名变量仍优先。范围外的版本
（v1/v2 的 `accdist`、v1–v3 的另外 5 个名称、v5/v6 的裸名）照旧拒绝。运行时语义就是
已有 `ta.*` 的实现，包括首值和序列历史，见各自的 conformance 行和 fixture。
旧版翻译器修订号从 40 升为 41，使语义缓存不会跨越这次规则变化。

## 验证

`legacy_volume_variable_aliases_follow_documented_versions_and_shadowing` 覆盖 6 个
名称，每个名称检查：

- 每个允许的版本上，旧名的当前值和 `[1]` 历史，都与 v5 的 `ta.*` 逐值相同；
- 同名用户变量优先；
- 范围外的版本被拒绝。

验证在 GitHub Actions CI 上完成，本机没有编译。

## 局限

- 没有 TradingView 原生运行对照；版本范围只依据参考手册是否列出。v1/v2 的
  `accdist` 没有证据，暂不开放。
- 已有的 `obv` 规则允许 v1–v3，但 v3 手册没有列出 `obv`。本次没有改动它。
- 10-29 的 4 份 `accdist` 源码不在已上传的私有语料里；准入数量的变化尚未在原始
  源码上复测。
