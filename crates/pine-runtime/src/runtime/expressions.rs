use pine_ir::{HirBinaryOp, HirExpr, HirExprKind, HirLiteral, HirUnaryOp};

use crate::builtins::colors::parse_color_hex;
use crate::*;

impl<'a> HistoricalRuntime<'a> {
    pub(crate) fn eval_expr(&mut self, expr: &HirExpr) -> Result<PineValue, RuntimeError> {
        self.resource_budget.check()?;
        self.charge_execution_steps(1)?;
        if self.eval_expr_depth >= MAX_RUNTIME_EVAL_DEPTH {
            return Err(RuntimeError {
                message: "runtime expression evaluation exceeded maximum depth".to_owned(),
            });
        }

        self.eval_expr_depth += 1;
        let result = self.eval_expr_inner(expr);
        self.eval_expr_depth -= 1;

        self.resource_budget.check()?;
        let value = result?;
        if let Some(series_id) = expr.series_id
            && self.activate_bar_aligned_series(series_id)
        {
            self.current_series
                .insert(series_id, value.clone().materialize_boolean());
        }

        Ok(value)
    }

    fn eval_expr_inner(&mut self, expr: &HirExpr) -> Result<PineValue, RuntimeError> {
        let value = match &expr.kind {
            HirExprKind::Literal(literal) => eval_literal(literal),
            HirExprKind::Symbol(symbol) if self.program.timenow_symbol == Some(*symbol) => self
                .current_execution_time
                .map(PineValue::Int)
                .ok_or_else(|| RuntimeError {
                    message:
                        "timenow requires an explicit execution timestamp for this script execution"
                            .to_owned(),
                })?,
            HirExprKind::Symbol(symbol) => self
                .current_symbols
                .get(symbol)
                .cloned()
                .unwrap_or(PineValue::Na),
            HirExprKind::Builtin(name) => self.eval_builtin_value(name),
            HirExprKind::Unary { op, expr } => {
                let value = self.eval_expr(expr)?;
                eval_unary(*op, value)
            }
            HirExprKind::Binary { op, left, right } => self.eval_binary_expr(*op, left, right)?,
            HirExprKind::Ternary {
                condition,
                then_expr,
                else_expr,
            } => self.eval_ternary_expr(condition, then_expr, else_expr)?,
            HirExprKind::Switch { selector, arms } => {
                self.eval_switch(selector.as_deref(), arms)?
            }
            HirExprKind::For {
                counter,
                from,
                to,
                step,
                statements,
                result,
            } => self.eval_for_loop(
                *counter,
                from,
                to,
                step.as_deref(),
                statements,
                Some(result),
            )?,
            HirExprKind::ForIn {
                index,
                value,
                iterable,
                statements,
                result,
            } => self.eval_for_in_expr(*index, *value, iterable, statements, result)?,
            HirExprKind::While {
                condition,
                statements,
                result,
            } => self.eval_while_loop(condition, statements, Some(result))?,
            HirExprKind::Tuple(items) => PineValue::Tuple(
                items
                    .iter()
                    .map(|item| self.eval_expr(item).map(PineValue::materialize_boolean))
                    .collect::<Result<_, _>>()?,
            ),
            HirExprKind::UserTypeConstruct { fields, identity } => {
                let fields = fields
                    .iter()
                    .map(|field| self.eval_expr(field).map(PineValue::materialize_boolean))
                    .collect::<Result<_, _>>()?;
                self.allocate_object(fields, identity)?
            }
            HirExprKind::UserTypeArrayConstruct {
                type_name,
                elements,
            } => self.eval_user_type_array_construct(type_name, elements)?,
            HirExprKind::FieldAccess { value, index } => self.eval_field_access(value, *index)?,
            HirExprKind::Block { statements, result } => {
                self.eval_block_expr(statements, result)?
            }
            HirExprKind::Call {
                callee,
                call_site_id,
                args,
            } => self.eval_call(callee, *call_site_id, args)?,
            HirExprKind::History { expr, offset } => self.eval_history(expr, offset)?,
        };

        // In v6 a control structure with no selected/evaluated result has a
        // false boolean default. Other result types and legacy boolean NA
        // retain their missing value, including across function boundaries.
        if self.uses_v6_semantics()
            && expr.pine_type.kind == pine_ir::ValueKind::Bool
            && value.is_na()
            && matches!(
                expr.kind,
                HirExprKind::Switch { .. }
                    | HirExprKind::For { .. }
                    | HirExprKind::ForIn { .. }
                    | HirExprKind::While { .. }
            )
        {
            Ok(PineValue::Bool(false))
        } else {
            Ok(value)
        }
    }

    // `eval_expr_inner` sits on every level of expression recursion, so the
    // larger arms live in separate frames. This keeps the deepest permitted
    // expression within the thread stack, including unoptimized Windows builds.
    #[inline(never)]
    fn eval_binary_expr(
        &mut self,
        op: HirBinaryOp,
        left: &HirExpr,
        right: &HirExpr,
    ) -> Result<PineValue, RuntimeError> {
        let string_equality = self
            .program
            .language_version
            .is_some_and(|version| version >= 5)
            && matches!(op, HirBinaryOp::Eq | HirBinaryOp::NotEq)
            && string_comparison_context(left.pine_type.kind, right.pine_type.kind);
        let materialize_booleans = left.pine_type.kind == pine_ir::ValueKind::Bool
            && right.pine_type.kind == pine_ir::ValueKind::Bool
            && (left.pine_type.qualifier != pine_ir::Qualifier::Const
                || right.pine_type.qualifier != pine_ir::Qualifier::Const);
        if self.uses_v6_semantics() {
            match op {
                HirBinaryOp::And => {
                    let left = self.eval_expr(left)?;
                    let left = if materialize_booleans {
                        left.materialize_boolean()
                    } else {
                        left
                    };
                    if matches!(left, PineValue::Bool(false)) {
                        self.advance_skipped_history(right)?;
                        return Ok(PineValue::Bool(false));
                    }
                    let right = self.eval_expr(right)?;
                    let right = if materialize_booleans {
                        right.materialize_boolean()
                    } else {
                        right
                    };
                    return eval_binary_with_semantics(op, left, right, true);
                }
                HirBinaryOp::Or => {
                    let left = self.eval_expr(left)?;
                    let left = if materialize_booleans {
                        left.materialize_boolean()
                    } else {
                        left
                    };
                    if left.is_condition_true() {
                        self.advance_skipped_history(right)?;
                        return Ok(left);
                    }
                    let right = self.eval_expr(right)?;
                    let right = if materialize_booleans {
                        right.materialize_boolean()
                    } else {
                        right
                    };
                    return eval_binary_with_semantics(op, left, right, true);
                }
                _ => {}
            }
        }
        let left = self.eval_expr(left)?;
        let right = self.eval_expr(right)?;
        let (left, right) = if string_equality {
            // Only the comparison consumes missing strings as empty.
            // Stored values and na() observations keep their missing identity.
            (
                string_comparison_value(left),
                string_comparison_value(right),
            )
        } else if materialize_booleans {
            (left.materialize_boolean(), right.materialize_boolean())
        } else {
            (left, right)
        };
        if self.program.language_version == Some(4)
            && matches!(op, HirBinaryOp::Eq | HirBinaryOp::NotEq)
            && matches!(
                (&left, &right),
                (PineValue::Bool(_), PineValue::Int(_) | PineValue::Float(_))
                    | (PineValue::Int(_) | PineValue::Float(_), PineValue::Bool(_))
            )
        {
            // v4 permits this comparison but keeps the operand types:
            // true == 1 and false == 0 are both false on TradingView.
            return Ok(PineValue::Bool(matches!(op, HirBinaryOp::NotEq)));
        }
        eval_binary_with_semantics(op, left, right, self.uses_v6_semantics())
    }

    #[inline(never)]
    fn eval_ternary_expr(
        &mut self,
        condition: &HirExpr,
        then_expr: &HirExpr,
        else_expr: &HirExpr,
    ) -> Result<PineValue, RuntimeError> {
        let (selected, skipped) = match self.eval_expr(condition)? {
            PineValue::Bool(true) | PineValue::ConstantBool { .. } => (then_expr, else_expr),
            PineValue::Bool(false) | PineValue::Na => (else_expr, then_expr),
            _ => return Ok(PineValue::Na),
        };
        if self.program.language_version.is_some_and(|v| v >= 5) {
            self.advance_ternary_history(skipped)?;
        }
        let value = self.eval_expr(selected)?;
        if condition.pine_type.qualifier == pine_ir::Qualifier::Const {
            Ok(value)
        } else {
            Ok(value.materialize_boolean())
        }
    }

    #[inline(never)]
    fn eval_field_access(
        &mut self,
        value: &HirExpr,
        index: usize,
    ) -> Result<PineValue, RuntimeError> {
        Ok(match self.eval_expr(value)? {
            PineValue::UserType(fields) => fields.get(index).cloned().unwrap_or(PineValue::Na),
            PineValue::UserTypeRef(id) | PineValue::ChartPointRef(id) => {
                self.object_field(id, index)?
            }
            PineValue::ChartPoint(point) => point.field(index),
            PineValue::Na if value.pine_type.kind == pine_ir::ValueKind::UserType => {
                return Err(RuntimeError {
                    message: format!(
                        "E_UDT_NA_FIELD: cannot access field {index} of an undefined (na) user-defined object"
                    ),
                });
            }
            PineValue::Na if value.pine_type.kind == pine_ir::ValueKind::ChartPoint => {
                return Err(RuntimeError {
                    message: format!(
                        "E_CHART_POINT_NA_FIELD: cannot access field {index} of an undefined (na) chart.point"
                    ),
                });
            }
            PineValue::Na => PineValue::Na,
            _ => {
                return Err(RuntimeError {
                    message: "field access receiver is not an object value".to_owned(),
                });
            }
        })
    }

    #[inline(never)]
    fn eval_block_expr(
        &mut self,
        statements: &[pine_ir::HirStmt],
        result: &HirExpr,
    ) -> Result<PineValue, RuntimeError> {
        for statement in statements {
            match self.eval_stmt(statement)? {
                StmtControl::None => {}
                StmtControl::Break => {
                    return Err(self.raise_loop_control(crate::error::RuntimeLoopControl::Break));
                }
                StmtControl::Continue => {
                    return Err(self.raise_loop_control(crate::error::RuntimeLoopControl::Continue));
                }
            }
        }
        self.eval_expr(result)
    }

    fn eval_user_type_array_construct(
        &mut self,
        type_name: &str,
        elements: &[HirExpr],
    ) -> Result<PineValue, RuntimeError> {
        if elements.len() > MAX_ARRAY_ELEMENTS {
            return Err(RuntimeError {
                message: format!(
                    "user-defined type array cannot exceed {MAX_ARRAY_ELEMENTS} elements"
                ),
            });
        }
        let values = elements
            .iter()
            .map(|element| self.eval_expr(element))
            .collect::<Result<_, _>>()?;
        Ok(self.new_user_type_array_from_values(type_name.to_owned(), values))
    }

    pub(crate) fn eval_switch(
        &mut self,
        selector: Option<&HirExpr>,
        arms: &[pine_ir::HirSwitchArm],
    ) -> Result<PineValue, RuntimeError> {
        let selector_value = match selector {
            Some(selector) => Some(self.eval_expr(selector)?),
            None => None,
        };

        for arm in arms {
            let matches = match (&selector_value, &arm.condition) {
                (Some(selector_value), Some(case_expr)) => {
                    let case_value = self.eval_expr(case_expr)?;
                    let selector_value = selector_value.clone();
                    let (selector_value, case_value) = if self
                        .program
                        .language_version
                        .is_some_and(|version| version >= 5)
                        && selector.is_some_and(|expr| {
                            string_comparison_context(expr.pine_type.kind, case_expr.pine_type.kind)
                        }) {
                        (
                            string_comparison_value(selector_value),
                            string_comparison_value(case_value),
                        )
                    } else {
                        (selector_value, case_value)
                    };
                    matches!(
                        eval_binary_with_semantics(
                            HirBinaryOp::Eq,
                            selector_value,
                            case_value,
                            self.uses_v6_semantics(),
                        )?,
                        PineValue::Bool(true)
                    )
                }
                (None, Some(condition)) => self.eval_expr(condition)?.is_condition_true(),
                (_, None) => true,
            };

            if matches {
                return self.eval_expr(&arm.result);
            }
        }

        Ok(PineValue::Na)
    }
}

pub(crate) fn eval_literal(literal: &HirLiteral) -> PineValue {
    match literal {
        HirLiteral::Int(value) => PineValue::Int(*value),
        HirLiteral::Float(value) => PineValue::Float(*value),
        HirLiteral::Bool(value) => PineValue::Bool(*value),
        HirLiteral::String(value) => PineValue::String(value.clone()),
        HirLiteral::ColorHex(value) => PineValue::Color(parse_color_hex(value)),
    }
}

pub(crate) fn eval_unary(op: HirUnaryOp, value: PineValue) -> PineValue {
    if op == HirUnaryOp::MaterializeBool {
        return value.materialize_boolean();
    }
    if let HirUnaryOp::FunctionBoolReturn { materialize } = op {
        return if materialize {
            value.materialize_boolean()
        } else {
            value
        };
    }
    if let HirUnaryOp::ConstantBoolIdentity(identity) = op {
        return match value.materialize_boolean() {
            PineValue::Bool(value) => PineValue::ConstantBool { value, identity },
            _ => PineValue::Na,
        };
    }
    if value.is_na() {
        return if op == HirUnaryOp::Not {
            PineValue::Bool(true)
        } else {
            PineValue::Na
        };
    }

    match op {
        HirUnaryOp::Plus => value,
        HirUnaryOp::Minus => match value {
            PineValue::Int(value) => value
                .checked_neg()
                .map_or_else(|| finite_float_or_na(-(value as f64)), PineValue::Int),
            PineValue::Float(value) => PineValue::Float(-value),
            _ => PineValue::Na,
        },
        HirUnaryOp::Not => match value {
            PineValue::Bool(value) => PineValue::Bool(!value),
            PineValue::ConstantBool { .. } => PineValue::Bool(false),
            _ => PineValue::Na,
        },
        HirUnaryOp::ConstantBoolIdentity(_)
        | HirUnaryOp::MaterializeBool
        | HirUnaryOp::FunctionBoolReturn { .. } => unreachable!(),
    }
}

fn string_comparison_context(left: pine_ir::ValueKind, right: pine_ir::ValueKind) -> bool {
    use pine_ir::ValueKind::{Na, String};
    matches!(left, String | Na)
        && matches!(right, String | Na)
        && (left == String || right == String)
}

fn string_comparison_value(value: PineValue) -> PineValue {
    match value {
        PineValue::Na => PineValue::String(String::new()),
        value => value,
    }
}

pub(crate) fn eval_binary(
    op: HirBinaryOp,
    left: PineValue,
    right: PineValue,
) -> Result<PineValue, RuntimeError> {
    eval_binary_with_semantics(op, left, right, false)
}

pub(crate) fn eval_binary_with_semantics(
    op: HirBinaryOp,
    left: PineValue,
    right: PineValue,
    uses_v6_semantics: bool,
) -> Result<PineValue, RuntimeError> {
    Ok(match op {
        HirBinaryOp::And => eval_logical_and(left, right),
        HirBinaryOp::Or => eval_logical_or(left, right),
        HirBinaryOp::Eq
        | HirBinaryOp::NotEq
        | HirBinaryOp::Gt
        | HirBinaryOp::Gte
        | HirBinaryOp::Lt
        | HirBinaryOp::Lte
            if left.is_na() || right.is_na() =>
        {
            if uses_v6_semantics {
                PineValue::Bool(false)
            } else {
                PineValue::Na
            }
        }
        _ if left.is_na() || right.is_na() => PineValue::Na,
        HirBinaryOp::DisplayUnion => super::display_value::combine(left, right, false)?,
        HirBinaryOp::DisplayDifference => super::display_value::combine(left, right, true)?,
        HirBinaryOp::Add => add(left, right)?,
        HirBinaryOp::Sub => numeric_sub(left, right),
        HirBinaryOp::Mul => numeric_mul(left, right),
        HirBinaryOp::Div => numeric_float_binary(left, right, |left, right| left / right),
        HirBinaryOp::Mod => numeric_mod(left, right),
        HirBinaryOp::Eq => PineValue::Bool(if uses_v6_semantics {
            values_equal(&left, &right)
        } else {
            legacy_values_equal(&left, &right)
        }),
        HirBinaryOp::NotEq => PineValue::Bool(!if uses_v6_semantics {
            values_equal(&left, &right)
        } else {
            legacy_values_equal(&left, &right)
        }),
        HirBinaryOp::Gt | HirBinaryOp::Gte | HirBinaryOp::Lt | HirBinaryOp::Lte => {
            compare_binary(op, left, right)
        }
    })
}

// Pine logical operators treat missing boolean operands as false, including
// versions that preserve NA for numeric comparisons. Evaluation eagerness is
// handled separately by eval_expr (v6 short-circuits, older versions do not).
fn eval_logical_and(left: PineValue, right: PineValue) -> PineValue {
    if matches!(left, PineValue::ConstantBool { .. })
        || matches!(right, PineValue::ConstantBool { .. })
    {
        return if left.is_condition_true() {
            if right.is_na() {
                PineValue::Bool(false)
            } else {
                right
            }
        } else {
            PineValue::Bool(false)
        };
    }
    PineValue::Bool(matches!(left, PineValue::Bool(true)) && matches!(right, PineValue::Bool(true)))
}

fn eval_logical_or(left: PineValue, right: PineValue) -> PineValue {
    if matches!(left, PineValue::ConstantBool { .. })
        || matches!(right, PineValue::ConstantBool { .. })
    {
        return if left.is_condition_true() {
            left
        } else if right.is_na() {
            PineValue::Bool(false)
        } else {
            right
        };
    }
    PineValue::Bool(matches!(left, PineValue::Bool(true)) || matches!(right, PineValue::Bool(true)))
}

fn add(left: PineValue, right: PineValue) -> Result<PineValue, RuntimeError> {
    match (left, right) {
        (PineValue::String(mut left), PineValue::String(right)) => {
            let result_chars = left.chars().count().saturating_add(right.chars().count());
            if result_chars > MAX_STRING_CHARS {
                return Err(RuntimeError {
                    message: format!(
                        "string concatenation result cannot exceed {MAX_STRING_CHARS} characters"
                    ),
                });
            }
            left.push_str(&right);
            Ok(PineValue::String(left))
        }
        (left, right) => Ok(numeric_add(left, right)),
    }
}

fn numeric_add(left: PineValue, right: PineValue) -> PineValue {
    match (left, right) {
        (PineValue::Int(left), PineValue::Int(right)) => left.checked_add(right).map_or_else(
            || finite_float_or_na(left as f64 + right as f64),
            PineValue::Int,
        ),
        (left, right) => numeric_float_binary(left, right, |left, right| left + right),
    }
}

fn numeric_sub(left: PineValue, right: PineValue) -> PineValue {
    match (left, right) {
        (PineValue::Int(left), PineValue::Int(right)) => left.checked_sub(right).map_or_else(
            || finite_float_or_na(left as f64 - right as f64),
            PineValue::Int,
        ),
        (left, right) => numeric_float_binary(left, right, |left, right| left - right),
    }
}

fn numeric_mul(left: PineValue, right: PineValue) -> PineValue {
    match (left, right) {
        (PineValue::Int(left), PineValue::Int(right)) => left.checked_mul(right).map_or_else(
            || finite_float_or_na(left as f64 * right as f64),
            PineValue::Int,
        ),
        (left, right) => numeric_float_binary(left, right, |left, right| left * right),
    }
}

fn numeric_mod(left: PineValue, right: PineValue) -> PineValue {
    match (left, right) {
        (PineValue::Int(_), PineValue::Int(0)) => PineValue::Na,
        (PineValue::Int(left), PineValue::Int(right)) => left.checked_rem(right).map_or_else(
            || finite_float_or_na(left as f64 % right as f64),
            PineValue::Int,
        ),
        (left, right) => numeric_float_binary(left, right, |left, right| left % right),
    }
}

fn numeric_float_binary(
    left: PineValue,
    right: PineValue,
    op: impl FnOnce(f64, f64) -> f64,
) -> PineValue {
    match (left.as_f64(), right.as_f64()) {
        (Some(left), Some(right)) => finite_float_or_na(op(left, right)),
        _ => PineValue::Na,
    }
}

fn compare_binary(op: HirBinaryOp, left: PineValue, right: PineValue) -> PineValue {
    match (left.as_f64(), right.as_f64()) {
        (Some(left), Some(right)) => {
            pine_ir::pine_numeric_comparison(op, left, right).map_or(PineValue::Na, PineValue::Bool)
        }
        _ => PineValue::Na,
    }
}

pub(crate) fn values_equal(left: &PineValue, right: &PineValue) -> bool {
    if let (
        PineValue::ConstantBool {
            value: a,
            identity: a_id,
            ..
        },
        PineValue::ConstantBool {
            value: b,
            identity: b_id,
            ..
        },
    ) = (left, right)
    {
        return a == b && a_id == b_id;
    }
    match (left.as_f64(), right.as_f64()) {
        // Array first/last lookup shares the native numeric equality boundary.
        (Some(left), Some(right)) => {
            pine_ir::pine_numeric_comparison(HirBinaryOp::Eq, left, right).unwrap_or(false)
        }
        _ => left == right,
    }
}

fn legacy_values_equal(left: &PineValue, right: &PineValue) -> bool {
    match (left, right) {
        (PineValue::Bool(value), PineValue::Int(number))
        | (PineValue::Int(number), PineValue::Bool(value)) => *value == (*number != 0),
        (PineValue::Bool(value), PineValue::Float(number))
        | (PineValue::Float(number), PineValue::Bool(value)) => *value == (*number != 0.0),
        _ => values_equal(left, right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concatenates_strings_and_propagates_na() {
        assert_eq!(
            eval_binary(
                HirBinaryOp::Add,
                PineValue::String("Pine ".to_owned()),
                PineValue::String("脚本".to_owned()),
            )
            .expect("string concatenation"),
            PineValue::String("Pine 脚本".to_owned())
        );
        assert_eq!(
            eval_binary(
                HirBinaryOp::Add,
                PineValue::Na,
                PineValue::String("suffix".to_owned()),
            )
            .expect("na propagation"),
            PineValue::Na
        );
    }

    #[test]
    fn enforces_string_concatenation_character_limit() {
        let at_limit = "界".repeat(MAX_STRING_CHARS);
        assert_eq!(
            eval_binary(
                HirBinaryOp::Add,
                PineValue::String(at_limit.clone()),
                PineValue::String(String::new()),
            )
            .expect("limit-sized string"),
            PineValue::String(at_limit.clone())
        );

        let error = eval_binary(
            HirBinaryOp::Add,
            PineValue::String(at_limit),
            PineValue::String("x".to_owned()),
        )
        .expect_err("over-limit concatenation");
        assert_eq!(
            error.message,
            "string concatenation result cannot exceed 40960 characters"
        );
    }
}
