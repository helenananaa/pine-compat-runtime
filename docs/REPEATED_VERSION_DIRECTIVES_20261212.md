# 重复的 `//@version` 声明（2026-12-12）

在合并 #38 后的 main（`9e5bd7a1`）上，10-29 冻结策略库（7,255 份）里有 83 份源码的首个错误是 `E_LANGUAGE_VERSION_DUPLICATE`。
其中 66 份的所有声明版本号相同，17 份有版本号冲突。

## 依据

TradingView 官方手册 [Script structure](https://www.tradingview.com/pine-script-docs/language/script-structure/) 的 Version 一节（2026-12-12 在浏览器中核对）：

- 声明格式是 `//@version=N`，省略时视为 v1。
- 手册明确写道，版本声明放在脚本的任何位置在语法上都是正确的，只是放在开头更便于阅读。
- 手册没有提到重复声明，也没有说明版本号冲突时以哪条为准。

TradingView 上公开发布的开源策略里有重复的相同声明，例如 myncrypto 的 Strategy Myth-Busting 系列。
2026-12-12 在浏览器中打开以下两份的 Source code 页，各有 3 行 `//@version=5`，页面同时显示策略报告，说明 TradingView 能编译并运行它们：

- [#5 POKI+GTREND+ADX](https://www.tradingview.com/script/B3J5Ledg-Strategy-Myth-Busting-5-POKI-GTREND-ADX-MYN/)
- [#9 HullSuite+LSMA](https://www.tradingview.com/script/SypjeOFx-Strategy-Myth-Busting-9-HullSuite-LSMA-MYN/)

这个系列的 #2 到 #10 都在策略库里，每份有 2 到 4 条相同的 `//@version=5`。
重复的声明通常出现在从其他脚本粘贴过来的段落开头。

## 已实现行为

- 第一条声明决定方言，这一点不变。
- 之后的声明若版本号相同，不再报错。
- 若版本号与第一条不同，仍报 `E_LANGUAGE_VERSION_DUPLICATE` 并在分析前停止。
  诊断落在冲突的那一条上，信息写明两条各自的版本号。手册没有说明冲突时以哪条为准，所以不猜测。
- 版本声明对语句语法而言就是注释。解析器收集完所有声明后，就把声明标记从标记流里去掉。
  以前只有顶层语句之间的声明会被跳过；写在缩进代码块里或换行的函数调用参数里的声明会被当成语句，导致解析错误。

## 验证

- `crates/pine-syntax/src/parser_tests.rs`：
  - 相同声明重复出现在开头、语句之间、空格写法不同时，都没有诊断，语句数与单条声明相同。
  - 写在代码块里和换行调用参数里的声明，解析出的语法树与没有这些声明时相同。
  - 只有与第一条冲突的声明才报错，报错位置正确。
- `crates/pine-runtime/tests/repeated_version_directives.rs`：
  - v4、v5、v6 的均线交叉策略，在声明后、`if` 代码块里、最后一个 plot 前各插入一条相同声明。
  - 在一次性历史运行、逐根追加、实时历史更新、实时未完成 K 线更新四种模式下，公开输出都与只有一条声明的源码相同（不比较 plot ID），且至少有两笔已平仓交易。
  - v5 脚本插入 `//@version=6` 时仍报 3 条 `E_LANGUAGE_VERSION_DUPLICATE`，不生成 HIR。

### 云端复测

在云端用同一份 7,255 份策略库（512 根合成 K 线，`V-BTC-SPOT`、1 分钟、默认参数）分别跑 main（`9e5bd7a1`）和本分支（`ee54e034`），逐份比较完整运行输出：

| 指标 | main | 本分支 |
| --- | ---: | ---: |
| 编译准入 | 6,190 | 6,242 |
| `runtime_passed` | 5,399 | 5,445 |
| 缺少 request 数据（`missing_request_input`） | 644 | 650 |
| 分析阶段拒绝 | 1,065 | 1,013 |
| 首个错误是 `E_LANGUAGE_VERSION_DUPLICATE` | 83 | 17 |

- 新增准入 52 份，以前的首个错误都是 `E_LANGUAGE_VERSION_DUPLICATE`。
  - 46 份运行通过。
  - 6 份需要宿主提供 request 数据。
  - Myth-Busting 系列 #2 到 #10 里，除 #8 外的 8 份都运行通过。
- 没有新增拒绝，也没有分类变化。原来已准入的 6,190 份输出全部不变。
- 有 16 份首个错误变了，但仍被拒绝：
  - 14 份以前被相同的重复声明挡住，现在报的是它们自己的下一个错误，例如未知函数、参数取值、声明重复。
    #8 属于这一类，现在报 `E_PARSE_FUNCTION`（`expected parameter name`）。
  - 2 份是格式损坏的 FMZ 摘录，代码块里的一行代码末尾跟着 `//@version=N`，以前报 `E_PARSE_EXPR`。
    现在这条声明按注释处理，两份分别报 `E_STRATEGY_MODE` 和 `E_LEGACY_VERSION_FEATURE`。
- 剩下 17 份的声明版本号互相冲突，继续拒绝，信息里写明两个版本号。

## 局限

- 没有在 TradingView 上验证版本号冲突的脚本会怎样。目前继续拒绝。
- 词法器一直把代码行末尾的注释 `//@version=N` 也当作版本声明，这次没有改。
  新增准入的源码里有 4 份在第 2 行的 `strategy(...)` 末尾写了 `//@version=5`，与第 1 行版本相同。
  TradingView 是否把这种写法当作版本声明，还没有核对。
- 声明出现在第一条语句之后时，词法器在看到它之前按无声明（v1）的规则处理缩进换行。这是已有行为，这次没有改。
