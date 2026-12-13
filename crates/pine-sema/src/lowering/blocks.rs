use crate::prelude::*;

pub(crate) fn prepend_block_statements(mut prefix: Vec<HirStmt>, expr: HirExpr) -> HirExpr {
    match expr.kind {
        HirExprKind::Block { statements, result } => {
            prefix.extend(statements);
            HirExpr {
                kind: HirExprKind::Block {
                    statements: prefix,
                    result,
                },
                pine_type: expr.pine_type,
                series_id: expr.series_id,
            }
        }
        _ => HirExpr {
            pine_type: expr.pine_type,
            series_id: expr.series_id,
            kind: HirExprKind::Block {
                statements: prefix,
                result: Box::new(expr),
            },
        },
    }
}

impl Analyzer {
    // Equal expressions in different branches need independent samples.
    // Bound identifiers keep their declaration's series across this boundary.
    fn in_if_body<T>(&mut self, lower: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.compatibility.language_version.is_none_or(|v| v < 5) {
            return lower(self);
        }
        let outer = std::mem::replace(&mut self.lowering_if_body, true);
        let cache = std::mem::take(&mut self.pure_expr_series_ids);
        let result = lower(self);
        self.pure_expr_series_ids = cache;
        self.lowering_if_body = outer;
        result
    }

    pub(super) fn lower_if_statements(
        &mut self,
        body: &[Stmt],
        param_exprs: &HashMap<String, HirExpr>,
        param_types: &HashMap<String, PineType>,
    ) -> Option<Vec<HirStmt>> {
        self.in_if_body(|this| {
            body.iter()
                .map(|stmt| this.lower_stmt_with_params(stmt, param_exprs, param_types))
                .collect()
        })
    }

    pub(super) fn lower_if_expression(
        &mut self,
        condition: &Expr,
        then_branch: &[Stmt],
        else_branch: &[Stmt],
        param_exprs: &HashMap<String, HirExpr>,
        param_types: &HashMap<String, PineType>,
    ) -> Option<HirExprKind> {
        let condition = self.lower_expr_with_params(condition, param_exprs, param_types)?;
        let then_expr = self.in_if_body(|this| {
            this.lower_expr_branch_return(then_branch, param_exprs, param_types)
        })?;
        let else_expr = if else_branch.is_empty() {
            self.implicit_conditional_default(then_expr.pine_type.kind)
        } else {
            self.in_if_body(|this| {
                this.lower_expr_branch_return(else_branch, param_exprs, param_types)
            })?
        };
        Some(HirExprKind::Ternary {
            condition: Box::new(condition),
            then_expr: Box::new(then_expr),
            else_expr: Box::new(else_expr),
        })
    }
}
