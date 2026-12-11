# 重复的 `//@version` 声明（2026-12-12）

在 10-29 冻结策略库（7,255 份）里，`E_LANGUAGE_VERSION_DUPLICATE` 是剩余拒绝原因里数量较多的一类。
按运行时词法器的同一规则（行首可有空白，`//` 与 `@version` 之间、`=` 两侧可有水平空白）扫描源码：

| 情况 | 源码数 | 其中首个错误是 `E_LANGUAGE_VERSION_DUPLICATE` |
| --- | ---: | ---: |
| 至少两条声明，版本号全部相同 | 67 | 62 |
| 至少两条声明，版本号不同 | 18 | 16 |

另有 5 份版本号相同的源码，首个错误是 `E_LEX_CHAR`，与本问题无关。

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
  策略库里有 1 份源码在 `if` 代码块里缩进写了一条重复声明。

## 验证

- `crates/pine-syntax/src/parser_tests.rs`：
  - 相同声明重复出现在开头、语句之间、空格写法不同时，都没有诊断，语句数与单条声明相同。
  - 写在代码块里和换行调用参数里的声明，解析出的语法树与没有这些声明时相同。
  - 只有与第一条冲突的声明才报错，报错位置正确。
- `crates/pine-runtime/tests/repeated_version_directives.rs`：
  - v4、v5、v6 的均线交叉策略，在声明后、`if` 代码块里、最后一个 plot 前各插入一条相同声明。
  - 在一次性历史运行、逐根追加、实时历史更新、实时未完成 K 线更新四种模式下，公开输出都与只有一条声明的源码相同（不比较 plot ID），且至少有两笔已平仓交易。
  - v5 脚本插入 `//@version=6` 时仍报 3 条 `E_LANGUAGE_VERSION_DUPLICATE`，不生成 HIR。

## 局限

- 没有在 TradingView 上验证版本号冲突的脚本会怎样。目前继续拒绝。
- 声明出现在第一条语句之后时，词法器在看到它之前按无声明（v1）的规则处理缩进换行。这是已有行为，这次没有改。
