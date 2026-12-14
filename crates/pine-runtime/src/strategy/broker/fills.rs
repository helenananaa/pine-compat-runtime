use super::{
    BrokerState, StrategyExitMetadata, StrategyOrderFillAlertEvent, StrategyOrderMetadata,
    closed_trades::{AllocatedEntryFill, ClosedTradeFill},
    ledger::{TradeAllocation, TradeDirection},
    pending_exits::{ExitSlice, PendingExit, PendingExitQuantity, PendingExitTrigger},
};
use crate::{RuntimeDiagnostic, StrategyOrderEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrategyExitFillAlertKind {
    Profit,
    Loss,
    Trailing,
    Generic,
}

// FIFO can assign several exit slices to the same oldest lot. Split
// public records at those boundaries but debit the ledger once per lot.
fn split_exit_records(
    allocations: &[TradeAllocation],
    sizes: &[ExitSlice],
    grid_tolerance: f64,
) -> Vec<TradeAllocation> {
    let mut sizes = sizes
        .iter()
        .map(|slice| slice.qty)
        .filter(|size| *size > 0.0);
    let mut left = sizes.next().unwrap_or(f64::INFINITY);
    let mut records = Vec::with_capacity(allocations.len());
    for allocation in allocations {
        let mut rest = allocation.clone();
        while left < rest.quantity && rest.quantity - left > grid_tolerance {
            let mut part = rest.clone();
            part.quantity = left;
            part.entry_commission *= left / rest.quantity;
            rest.quantity -= left;
            rest.entry_commission -= part.entry_commission;
            records.push(part);
            left = sizes.next().unwrap_or(f64::INFINITY);
        }
        if left - rest.quantity <= grid_tolerance {
            left = sizes.next().unwrap_or(f64::INFINITY);
        } else {
            left -= rest.quantity;
        }
        records.push(rest);
    }
    records
}

fn exit_comment(
    metadata: &StrategyExitMetadata,
    kind: StrategyExitFillAlertKind,
) -> Option<String> {
    let specific = match kind {
        StrategyExitFillAlertKind::Profit => metadata.comment_profit.as_ref(),
        StrategyExitFillAlertKind::Loss => metadata.comment_loss.as_ref(),
        StrategyExitFillAlertKind::Trailing => metadata.comment_trailing.as_ref(),
        StrategyExitFillAlertKind::Generic => None,
    };
    specific.or(metadata.comment.as_ref()).cloned()
}

fn pending_exit_alert_kind(
    trigger: &PendingExitTrigger,
    raw_exit_price: f64,
    direction: TradeDirection,
) -> StrategyExitFillAlertKind {
    match trigger {
        PendingExitTrigger::Limit(_) => StrategyExitFillAlertKind::Profit,
        PendingExitTrigger::Stop(_) => StrategyExitFillAlertKind::Loss,
        PendingExitTrigger::Trailing(trailing) => {
            if trailing
                .spec
                .fixed_limit
                .is_some_and(|price| match direction {
                    TradeDirection::Long => raw_exit_price >= price,
                    TradeDirection::Short => raw_exit_price <= price,
                })
            {
                StrategyExitFillAlertKind::Profit
            } else if trailing
                .spec
                .fixed_stop
                .is_some_and(|price| match direction {
                    TradeDirection::Long => raw_exit_price <= price && !matches!(trailing.state, super::pending_exits::PendingTrailingState::Active { stop_price } if stop_price > price && raw_exit_price <= stop_price),
                    TradeDirection::Short => raw_exit_price >= price && !matches!(trailing.state, super::pending_exits::PendingTrailingState::Active { stop_price } if stop_price < price && raw_exit_price >= stop_price),
                })
            {
                StrategyExitFillAlertKind::Loss
            } else {
                StrategyExitFillAlertKind::Trailing
            }
        }
        PendingExitTrigger::Bracket { downside, upside } if raw_exit_price == *downside => {
            StrategyExitFillAlertKind::Loss
        }
        PendingExitTrigger::Bracket {
            downside: _,
            upside,
        } if raw_exit_price == *upside => StrategyExitFillAlertKind::Profit,
        PendingExitTrigger::Inactive | PendingExitTrigger::Bracket { .. } => {
            StrategyExitFillAlertKind::Generic
        }
    }
}

pub(super) fn pending_exit_is_limit_fill(
    trigger: &PendingExitTrigger,
    direction: TradeDirection,
    raw_exit_price: f64,
) -> bool {
    match trigger {
        PendingExitTrigger::Limit(_) => true,
        PendingExitTrigger::Bracket { upside, .. } => match direction {
            TradeDirection::Long => raw_exit_price >= *upside,
            TradeDirection::Short => raw_exit_price <= *upside,
        },
        PendingExitTrigger::Trailing(trailing) => {
            trailing
                .spec
                .fixed_limit
                .is_some_and(|price| match direction {
                    TradeDirection::Long => raw_exit_price >= price,
                    TradeDirection::Short => raw_exit_price <= price,
                })
        }
        PendingExitTrigger::Inactive | PendingExitTrigger::Stop(_) => false,
    }
}

fn exit_alert_message(metadata: &StrategyExitMetadata, kind: StrategyExitFillAlertKind) -> String {
    let specific = match kind {
        StrategyExitFillAlertKind::Profit => metadata.alert_profit.as_ref(),
        StrategyExitFillAlertKind::Loss => metadata.alert_loss.as_ref(),
        StrategyExitFillAlertKind::Trailing => metadata.alert_trailing.as_ref(),
        StrategyExitFillAlertKind::Generic => None,
    };
    specific
        .or(metadata.alert_message.as_ref())
        .cloned()
        .unwrap_or_default()
}

impl BrokerState {
    pub(super) fn record_position_snapshot(&mut self, bar_index: usize) {
        self.position.push(crate::StrategyPositionSnapshot {
            bar_index,
            size: self.position_size,
            avg_price: (self.position_size != 0.0).then_some(self.avg_price),
        });
    }

    pub(super) fn record_order_event(
        &mut self,
        id: String,
        bar_index: usize,
        time: i64,
        direction: &str,
        qty: f64,
        price: f64,
    ) {
        self.orders.push(StrategyOrderEvent {
            id,
            bar_index,
            time,
            direction: direction.to_owned(),
            qty,
            price,
        });
        self.check_risk_after_fill(bar_index, time, price);
    }

    pub(super) fn record_order_fill_alert_from_order_metadata(
        &mut self,
        metadata: &StrategyOrderMetadata,
        mut event: StrategyOrderFillAlertEvent,
    ) {
        if metadata.disable_alert {
            return;
        }
        event.message = metadata.alert_message.clone().unwrap_or_default();
        self.order_fill_alerts.push(event);
    }

    fn record_order_fill_alert_from_exit_metadata(
        &mut self,
        metadata: &StrategyExitMetadata,
        kind: StrategyExitFillAlertKind,
        mut event: StrategyOrderFillAlertEvent,
    ) {
        if metadata.disable_alert {
            return;
        }
        event.message = exit_alert_message(metadata, kind);
        self.order_fill_alerts.push(event);
    }

    pub(crate) fn evaluate_margin_call_long(
        &mut self,
        bar_index: usize,
        time: i64,
        current_price: f64,
    ) {
        let _ = self.check_risk_before_forced_close();
        if self.position_size <= 0.0 || !self.margin_long.is_active() || !current_price.is_finite()
        {
            return;
        }
        let Some(qty) = self.margin_call_quantity(current_price) else {
            return;
        };

        let entry_id = self
            .entry_id
            .clone()
            .unwrap_or_else(|| "Margin Call".to_owned());
        let exit_id = "Margin Call".to_owned();
        let allocations = self.trade_ledger.allocate_exit_fifo(None, qty);
        let entry_fill = AllocatedEntryFill::from_allocations(
            &allocations,
            self.avg_price,
            self.entry_bar_index.unwrap_or(bar_index),
            self.entry_time.unwrap_or(time),
            self.entry_commission_for_closed_quantity(qty),
        );
        let exit_commission = self.exit_commission_for_fill(qty, current_price);
        let commission = entry_fill.entry_commission + exit_commission;
        let profit =
            self.contract_value((current_price - entry_fill.entry_price) * qty) - commission;
        let closed_entry_commission = entry_fill.entry_commission;

        self.record_order_event(
            exit_id.clone(),
            bar_index,
            time,
            "strategy.short",
            qty,
            current_price,
        );
        self.record_closed_trade_fill(ClosedTradeFill {
            entry_id,
            exit_id,
            entry_fill,
            exit_bar_index: bar_index,
            exit_time: time,
            exit_price: current_price,
            qty,
            profit,
            commission,
            close_metadata: StrategyOrderMetadata::default(),
        });

        self.apply_reduction_cash_and_position(
            self.contract_value(qty * current_price) - exit_commission,
            &allocations,
            None,
            qty,
            closed_entry_commission,
            bar_index,
            current_price,
        );
        self.order_book.after_margin_call(&self.trade_ledger);
    }

    pub(crate) fn evaluate_margin_call_short(
        &mut self,
        bar_index: usize,
        time: i64,
        current_price: f64,
    ) {
        let _ = self.check_risk_before_forced_close();
        if self.position_size >= 0.0
            || !self.margin_short.is_active()
            || !current_price.is_finite()
            || current_price <= 0.0
        {
            return;
        }
        let Some(qty) = self.margin_call_quantity(current_price) else {
            return;
        };

        let entry_id = self
            .entry_id
            .clone()
            .unwrap_or_else(|| "Margin Call".to_owned());
        let exit_id = "Margin Call".to_owned();
        let allocations =
            self.trade_ledger
                .allocate_exit_fifo_for_direction(TradeDirection::Short, None, qty);
        let entry_fill = AllocatedEntryFill::from_allocations(
            &allocations,
            self.avg_price,
            self.entry_bar_index.unwrap_or(bar_index),
            self.entry_time.unwrap_or(time),
            self.entry_commission_for_closed_quantity(qty),
        );
        let exit_commission = self.exit_commission_for_fill(qty, current_price);
        let commission = entry_fill.entry_commission + exit_commission;
        let signed_qty = TradeDirection::Short.signed_quantity(qty);
        let profit =
            self.contract_value((current_price - entry_fill.entry_price) * signed_qty) - commission;
        let closed_entry_commission = entry_fill.entry_commission;

        self.record_order_event(
            exit_id.clone(),
            bar_index,
            time,
            "strategy.long",
            qty,
            current_price,
        );
        self.record_closed_trade_fill(ClosedTradeFill {
            entry_id,
            exit_id,
            entry_fill,
            exit_bar_index: bar_index,
            exit_time: time,
            exit_price: current_price,
            qty: signed_qty,
            profit,
            commission,
            close_metadata: StrategyOrderMetadata::default(),
        });

        self.apply_reduction_cash_and_position(
            self.contract_value(signed_qty * current_price) - exit_commission,
            &allocations,
            None,
            qty,
            closed_entry_commission,
            bar_index,
            current_price,
        );
        self.order_book.after_margin_call(&self.trade_ledger);
    }

    pub(super) fn fill_pending_exit(
        &mut self,
        pending_exit: &mut PendingExit,
        bar_index: usize,
        time: i64,
        exit_price: f64,
    ) {
        let Some(direction) = self.active_close_direction() else {
            return;
        };
        let fifo_lot = pending_exit.fifo_lot_key();
        let mut qty = pending_exit.reserved_quantity.min(self.position_size.abs());
        if let Some(key) = fifo_lot {
            let Some(lot) = self.trade_ledger.exit_lot(key) else {
                return;
            };
            qty = qty.min(lot.quantity);
        }
        if !qty.is_finite() || qty <= 0.0 {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_EXIT_QTY".to_owned(),
                message: "`strategy.exit` quantity must be finite and positive".to_owned(),
            });
            return;
        }
        let raw_exit_price = exit_price;
        let exit_price =
            if pending_exit_is_limit_fill(&pending_exit.trigger, direction, raw_exit_price) {
                self.snap_fill_price(raw_exit_price)
            } else {
                self.exit_fill_price(direction, raw_exit_price)
            };
        if !exit_price.is_finite() {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_PRICE".to_owned(),
                message: "`strategy.exit` slipped fill price must be finite".to_owned(),
            });
            return;
        }
        let alert_kind = pending_exit_alert_kind(&pending_exit.trigger, raw_exit_price, direction);
        let alert_metadata = pending_exit.metadata.clone();
        // Limit numerical reconciliation to a fraction of one configured
        // quantity step. With no grid even a tiny residual is significant.
        let grid_tolerance = self.quantity_rules.grid_tolerance();
        let allocations = if fifo_lot.is_some() {
            self.trade_ledger
                .allocate_fifo(direction, None, qty, grid_tolerance)
        } else if let Some(target_trade_key) = pending_exit.target_trade_key {
            self.trade_ledger
                .allocate_exit_for_key(target_trade_key, qty)
        } else if pending_exit.from_entry.is_empty() && qty == self.position_size.abs() {
            // Consume each lot exactly. Repeatedly subtracting decimal sizes
            // from the aggregate can otherwise leave a fractional last lot.
            self.trade_ledger.allocate_all_for_direction(direction)
        } else if pending_exit.from_entry.is_empty()
            && self.quantity_rules.grid.is_some()
            && matches!(pending_exit.quantity, PendingExitQuantity::PerTrade { .. })
        {
            self.trade_ledger
                .allocate_fifo(direction, None, qty, grid_tolerance)
        } else {
            let from_entry_filter = if pending_exit.from_entry.is_empty() {
                None
            } else {
                Some(pending_exit.from_entry.as_str())
            };
            self.allocate_close_rule_exit_for_direction(direction, from_entry_filter, qty)
        };
        if allocations.is_empty() {
            return;
        }
        let exit_commission = self.exit_commission_for_fill(qty, exit_price);
        let exit_id = &pending_exit.id;
        let slices = match &mut pending_exit.quantity {
            PendingExitQuantity::FullLot { slice, .. } => Some(std::slice::from_ref(slice)),
            PendingExitQuantity::PerTrade { sizes, queue, .. } => {
                self.trade_ledger.order_exit_slices(*queue, sizes);
                Some(sizes.as_slice())
            }
            _ => {
                if qty < self.position_size.abs() && !pending_exit.from_entry.is_empty() {
                    self.trade_ledger
                        .record_single_trade_exit(&pending_exit.from_entry, exit_id);
                }
                None
            }
        };
        let records = slices.map(|sizes| split_exit_records(&allocations, sizes, grid_tolerance));
        let closed_entry_commission = {
            let mut closed_entry_commission = 0.0;
            for allocation in records.as_deref().unwrap_or(&allocations) {
                let allocated_exit_commission = exit_commission * (allocation.quantity / qty);
                let entry_fill = AllocatedEntryFill {
                    extrema: allocation.extrema,
                    entry_price: allocation.entry_price,
                    entry_bar_index: allocation.entry_bar_index,
                    entry_time: allocation.entry_time,
                    entry_commission: allocation.entry_commission,
                    entry_metadata: allocation.entry_metadata.clone(),
                };
                let commission = allocation.entry_commission + allocated_exit_commission;
                let signed_qty = direction.signed_quantity(allocation.quantity);
                let profit = self
                    .contract_value((exit_price - allocation.entry_price) * signed_qty)
                    - commission;

                self.record_order_event(
                    exit_id.clone(),
                    bar_index,
                    time,
                    "strategy.exit",
                    allocation.quantity,
                    exit_price,
                );
                self.record_order_fill_alert_from_exit_metadata(
                    &alert_metadata,
                    alert_kind,
                    StrategyOrderFillAlertEvent {
                        id: exit_id.clone(),
                        bar_index,
                        time,
                        direction: "strategy.exit".to_owned(),
                        qty: allocation.quantity,
                        price: exit_price,
                        entry_id: Some(allocation.entry_id.clone()),
                        exit_id: Some(exit_id.clone()),
                        message: String::new(),
                    },
                );
                self.record_closed_trade_fill(ClosedTradeFill {
                    entry_id: allocation.entry_id.clone(),
                    exit_id: exit_id.clone(),
                    entry_fill,
                    exit_bar_index: bar_index,
                    exit_time: time,
                    exit_price,
                    qty: signed_qty,
                    profit,
                    commission,
                    close_metadata: StrategyOrderMetadata {
                        comment: exit_comment(&alert_metadata, alert_kind),
                        ..StrategyOrderMetadata::default()
                    },
                });
                closed_entry_commission += allocation.entry_commission;
            }
            closed_entry_commission
        };

        self.apply_reduction_cash_and_position(
            self.contract_value(direction.signed_quantity(qty) * exit_price) - exit_commission,
            &allocations,
            slices.map(|sizes| (exit_id.as_str(), sizes)),
            qty,
            closed_entry_commission,
            bar_index,
            exit_price,
        );
    }
}
