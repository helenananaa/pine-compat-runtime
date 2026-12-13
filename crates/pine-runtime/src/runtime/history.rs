use pine_ir::{HirBinaryOp, HirExpr, HirExprKind, HirHistoryOffset};

use crate::*;

// A skipped boolean or ternary operand can still contain a historical
// numeric expression in it needs a sample for the next bar. Restrict this
// to computations that cannot run user code or mutate external state.
fn can_sample_history(expr: &HirExpr, depth: u32, timenow: Option<pine_ir::SymbolId>) -> bool {
    if depth >= MAX_RUNTIME_EVAL_DEPTH
        || !matches!(
            expr.pine_type.kind,
            pine_ir::ValueKind::Int | pine_ir::ValueKind::Float
        )
    {
        return false;
    }
    let safe = |input: &HirExpr| can_sample_history(input, depth + 1, timenow);
    match &expr.kind {
        HirExprKind::Literal(_) | HirExprKind::Builtin(_) => true,
        HirExprKind::Symbol(id) => Some(*id) != timenow,
        HirExprKind::Unary { expr, .. } => safe(expr),
        HirExprKind::Binary {
            op:
                HirBinaryOp::Add
                | HirBinaryOp::Sub
                | HirBinaryOp::Mul
                | HirBinaryOp::Div
                | HirBinaryOp::Mod,
            left,
            right,
        } => safe(left) && safe(right),
        HirExprKind::Call { callee, args, .. } => {
            matches!(callee.as_str(), "ta.atr" | "ta.ema" | "ta.sma" | "ta.rma")
                && args.iter().all(|a| safe(&a.value))
        }
        _ => false,
    }
}

impl<'a> HistoricalRuntime<'a> {
    pub(super) fn advance_skipped_history(&mut self, rhs: &HirExpr) -> Result<(), RuntimeError> {
        if self.program.series_history.is_empty() {
            return Ok(());
        }
        self.sample_history_operands(rhs, self.eval_expr_depth, true)
    }

    // An if-expression is also lowered as a ternary. A skipped if arm
    // carries its last sample instead of evaluating the source again.
    pub(super) fn advance_ternary_history(&mut self, rhs: &HirExpr) -> Result<(), RuntimeError> {
        if self.program.series_history.is_empty() {
            return Ok(());
        }
        self.sample_history_operands(rhs, self.eval_expr_depth, false)
    }

    fn sample_history_operands(
        &mut self,
        rhs: &HirExpr,
        depth: u32,
        include_scoped: bool,
    ) -> Result<(), RuntimeError> {
        if depth >= MAX_RUNTIME_EVAL_DEPTH {
            return Ok(());
        }
        match &rhs.kind {
            HirExprKind::History {
                expr,
                offset: HirHistoryOffset::Constant(1..),
            } if expr.series_id.is_some_and(|id| {
                self.metadata.requires_history(id)
                    && (include_scoped || !self.metadata.execution_scoped(id))
            }) && !matches!(expr.kind, HirExprKind::Symbol(_) | HirExprKind::Builtin(_))
                && can_sample_history(expr, depth + 1, self.program.timenow_symbol) =>
            {
                self.eval_expr(expr)?;
            }
            HirExprKind::Unary { expr, .. } => {
                self.sample_history_operands(expr, depth + 1, include_scoped)?
            }
            HirExprKind::Binary { left, right, .. } => {
                self.sample_history_operands(left, depth + 1, include_scoped)?;
                self.sample_history_operands(right, depth + 1, include_scoped)?;
            }
            HirExprKind::Call { args, .. } => {
                for arg in args {
                    self.sample_history_operands(&arg.value, depth + 1, include_scoped)?;
                }
            }
            // A skipped local branch, loop or function body stays inactive.
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn eval_history(
        &mut self,
        expr: &HirExpr,
        offset: &HirHistoryOffset,
    ) -> Result<PineValue, RuntimeError> {
        let is_dynamic_offset = matches!(offset, HirHistoryOffset::Dynamic(_));
        let Some(offset) = self.eval_history_offset(offset)? else {
            self.eval_expr(expr)?;
            return Ok(PineValue::Na);
        };

        if offset == 0 {
            return self.eval_expr(expr).map(PineValue::materialize_boolean);
        }

        if let pine_ir::HirExprKind::Builtin(name) = &expr.kind
            && name == "strategy.position_size"
        {
            return Ok(self
                .bars
                .checked_sub(offset)
                .and_then(|bar| bar.checked_sub(self.strategy_position_size_history_origin))
                .and_then(|index| {
                    self.strategy_position_size_at_script_pass
                        .get(index)
                        .copied()
                })
                .map(PineValue::Float)
                .unwrap_or(PineValue::Na));
        }

        self.eval_expr(expr)?;
        if let Some(series_id) = expr.series_id {
            if is_dynamic_offset
                && let Some(max_depth) = self.series_retention.max_depth_for(series_id)
                && offset > max_depth
            {
                self.history_dynamic_retention_misses =
                    self.history_dynamic_retention_misses.saturating_add(1);
                self.history_dynamic_retention_max_bars_back = Some(
                    self.history_dynamic_retention_max_bars_back
                        .map_or(max_depth, |current| current.min(max_depth)),
                );
                self.history_dynamic_retention_max_missed_offset = Some(
                    self.history_dynamic_retention_max_missed_offset
                        .map_or(offset, |current| current.max(offset)),
                );
            }
            let value = self.series_store.read(series_id, offset);
            let value = if self.uses_v6_semantics()
                && expr.pine_type.kind == pine_ir::ValueKind::Bool
                && value.is_na()
            {
                PineValue::Bool(false)
            } else {
                value.materialize_boolean()
            };
            self.clone_collection_history_value(value)
        } else {
            Ok(PineValue::Na)
        }
    }

    pub(crate) fn eval_history_offset(
        &mut self,
        offset: &HirHistoryOffset,
    ) -> Result<Option<usize>, RuntimeError> {
        let value = match offset {
            HirHistoryOffset::Constant(offset) => return Ok(Some(*offset as usize)),
            HirHistoryOffset::Dynamic(expr) => self.eval_expr(expr)?,
        };

        match value {
            PineValue::Int(value) if value >= 0 => {
                usize::try_from(value).map(Some).map_err(|_| RuntimeError {
                    message: "history offset is too large".to_owned(),
                })
            }
            PineValue::Int(_) => Err(RuntimeError {
                message: "history offset must be non-negative".to_owned(),
            }),
            // Pine converts numeric history indices toward zero before checking
            // their sign. In particular, -0.8 selects the current bar.
            PineValue::Float(value) if value.is_finite() && value.trunc() >= 0.0 => {
                if value.trunc() >= (usize::MAX as u128 + 1) as f64 {
                    Err(RuntimeError {
                        message: "history offset is too large".to_owned(),
                    })
                } else {
                    Ok(Some(value.trunc() as usize))
                }
            }
            PineValue::Float(value) if value.trunc() < 0.0 => Err(RuntimeError {
                message: "history offset must be non-negative".to_owned(),
            }),
            PineValue::Na => Ok(None),
            _ => Err(RuntimeError {
                message: "history offset must be an int".to_owned(),
            }),
        }
    }

    pub(crate) fn clone_collection_history_value(
        &mut self,
        value: PineValue,
    ) -> Result<PineValue, RuntimeError> {
        match value {
            PineValue::Array(id) => {
                let Some(kind) = self.array_kinds.get(&id).copied() else {
                    return Ok(PineValue::Na);
                };
                let Some(values) = self.array_values_clone(id)? else {
                    return Ok(PineValue::Na);
                };
                Ok(self.new_array_from_values_with_user_type_metadata(id, kind, values))
            }
            PineValue::Matrix(id) => Ok(self.copy_matrix(id)),
            PineValue::Map(id) => Ok(self.copy_map(id)),
            value => Ok(value),
        }
    }
}
