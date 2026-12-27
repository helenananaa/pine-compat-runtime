use super::{
    BrokerState, StrategyExitMetadata,
    ledger::TradeDirection,
    pending_exits::{ExitQuantityRequest, PendingExit, PendingExitQuantity, PendingExitTrigger},
    types::{InternalOrderKey, StrategyCommandOrigin},
};
use crate::RuntimeDiagnostic;

impl BrokerState {
    pub(super) fn exit_tick_signed_offset(&mut self, ticks: f64, mintick: f64) -> Option<f64> {
        let price_offset = self.exit_tick_price_offset(ticks, mintick)?;
        Some(match self.active_close_direction() {
            Some(TradeDirection::Short) => -price_offset,
            _ => price_offset,
        })
    }

    pub(crate) fn exit_profit_price_from_ticks(&mut self, ticks: f64, mintick: f64) -> Option<f64> {
        self.exit_tick_signed_offset(ticks, mintick)
            .map(|price_offset| self.avg_price + price_offset)
    }

    pub(crate) fn exit_loss_price_from_ticks(&mut self, ticks: f64, mintick: f64) -> Option<f64> {
        self.exit_tick_signed_offset(ticks, mintick)
            .map(|price_offset| self.avg_price - price_offset)
    }

    pub(crate) fn exit_profit_price_from_ticks_for_entry(
        &mut self,
        from_entry: &str,
        ticks: f64,
        mintick: f64,
    ) -> Option<f64> {
        let base_price = self
            .first_open_entry_price_for_entry(from_entry)
            .unwrap_or(self.avg_price);
        self.exit_tick_signed_offset(ticks, mintick)
            .map(|price_offset| base_price + price_offset)
    }

    pub(crate) fn exit_loss_price_from_ticks_for_entry(
        &mut self,
        from_entry: &str,
        ticks: f64,
        mintick: f64,
    ) -> Option<f64> {
        let base_price = self
            .first_open_entry_price_for_entry(from_entry)
            .unwrap_or(self.avg_price);
        self.exit_tick_signed_offset(ticks, mintick)
            .map(|price_offset| base_price - price_offset)
    }

    pub(super) fn exit_trail_points_activation_price_for_entry(
        &mut self,
        from_entry: &str,
        ticks: f64,
        mintick: f64,
    ) -> Option<f64> {
        let base_price = self
            .first_open_entry_price_for_entry(from_entry)
            .unwrap_or(self.avg_price);
        self.exit_tick_signed_offset(ticks, mintick)
            .map(|price_offset| base_price + price_offset)
    }

    pub(super) fn exit_tick_price_offset(&mut self, ticks: f64, mintick: f64) -> Option<f64> {
        if !ticks.is_finite() || ticks < 0.0 {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_EXIT_TICKS".to_owned(),
                message: "`strategy.exit` tick distance must be finite and non-negative".to_owned(),
            });
            return None;
        }
        if !mintick.is_finite() || mintick <= 0.0 {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_EXIT_MINTICK".to_owned(),
                message: "`strategy.exit` mintick must be finite and positive".to_owned(),
            });
            return None;
        }
        // A relative exit cannot trigger at a fractional tick. TradingView
        // advances the requested distance to the next reachable price level.
        let nearest_tick = ticks.round();
        let whole_ticks = if (ticks - nearest_tick).abs() <= 1e-9 {
            nearest_tick
        } else {
            ticks.ceil()
        };
        Some(whole_ticks * mintick)
    }

    // FIFO can close the public record of an entry before its own
    // targets execute. Resolve the ID against the originating lots.
    pub(super) fn exit_target_quantity(&self, entry: &str) -> f64 {
        if entry.is_empty() || self.close_entries_rule == pine_ir::StrategyCloseEntriesRule::Any {
            return self.open_position_size_for_entry(entry);
        }
        self.trade_ledger
            .exit_lots
            .iter()
            .filter(|lot| lot.id == entry)
            .map(|lot| lot.quantity)
            .sum()
    }

    pub(crate) fn has_exit_target(&self, entry: &str) -> bool {
        self.exit_target_quantity(entry) > 0.0
            || self
                .order_book
                .entries()
                .pending_entry_target(entry)
                .is_some_and(|(_, size)| size > 0.0)
    }

    pub(crate) fn place_inactive_exit(
        &mut self,
        id: String,
        from_entry: String,
        quantity: ExitQuantityRequest,
        bar_index: usize,
        metadata: StrategyExitMetadata,
    ) {
        self.place_exit(
            id,
            from_entry,
            PendingExitTrigger::Inactive,
            quantity,
            bar_index,
            metadata,
        );
    }

    pub(super) fn place_exit(
        &mut self,
        id: String,
        from_entry: String,
        trigger: PendingExitTrigger,
        quantity: ExitQuantityRequest,
        bar_index: usize,
        metadata: StrategyExitMetadata,
    ) {
        if !trigger.prices_are_finite() {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_EXIT_PRICE".to_owned(),
                message: "`strategy.exit` price must be finite".to_owned(),
            });
            return;
        }
        if quantity.has_invalid_fixed_quantity() {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_EXIT_QTY".to_owned(),
                message: "`strategy.exit` quantity must be finite and positive".to_owned(),
            });
            return;
        }
        let inactive = trigger == PendingExitTrigger::Inactive;
        let open_entry_position_size = self.exit_target_quantity(&from_entry);
        let target_position_size = if self.position_size != 0.0 && open_entry_position_size > 0.0 {
            open_entry_position_size
        } else if let Some((_, pending_entry_quantity)) =
            self.order_book.entries().pending_entry_target(&from_entry)
        {
            pending_entry_quantity
        } else {
            return;
        };

        // Resolve the request independently of the available balance. A valid
        // order can wait with zero reserved units until a peer releases them.
        let mut basis = target_position_size;
        if let [trade] = self.trade_ledger.exit_lots.as_slice()
            && (from_entry.is_empty() || trade.id == from_entry)
        {
            // Per-lot exits can still attach to a later matching entry.
            // Their sizing pass skips the lots already consumed by this ID.
            if !from_entry.is_empty()
                && (self.pyramiding_limit <= 1
                    || self.close_entries_rule == pine_ir::StrategyCloseEntriesRule::Any)
                && trade.filled_exit_ids.contains(&id)
            {
                return;
            }
            // Percentages refer to the entry size, even after an earlier
            // partial close. Reservations still clamp to the surviving size.
            basis = trade.original_quantity;
        }
        let request = quantity;
        let Some((quantity, requested)) =
            self.resolve_exit_quantity_request_for_available(quantity, basis, target_position_size)
        else {
            return;
        };
        // A repriced protective stop on a single open trade also needs
        // its own queue sequence when it ties a reversal. Reuse the lot
        // book so unchanged renewals keep that priority.
        let repriced_stop = matches!(trigger, PendingExitTrigger::Stop(_))
            && self
                .order_book
                .exits()
                .find_by_identity(&id, &from_entry)
                .is_some_and(|old| {
                    matches!(old.quantity, PendingExitQuantity::FullLot { .. })
                        || (matches!(old.trigger, PendingExitTrigger::Stop(_))
                            && old.trigger != trigger)
                });
        let multiple_lots = self.pyramiding_limit > 1
            || self.trade_ledger.open_count() > 1
            || self.has_pending_generic_order(&from_entry);
        let by_lot = open_entry_position_size > 0.
            && (repriced_stop || multiple_lots)
            && self.use_full_lot_exits(&id, &from_entry, &trigger, &quantity)
            && (repriced_stop || self.needs_independent_exits(&id, &from_entry));
        if !by_lot
            && self
                .order_book
                .exits()
                .find_by_identity(&id, &from_entry)
                .is_some_and(|exit| matches!(exit.quantity, PendingExitQuantity::FullLot { .. }))
        {
            self.order_book.remove_exit_targets(&id, &from_entry);
        }
        let previous = self
            .order_book
            .exits()
            .find_by_identity_and_key(&id, &from_entry, None);
        // An amended entry keeps its key. After cancellation and a new
        // submission under the same name, a renewed exit belongs in the
        // new queue, even if its prices and quantity happen to be identical.
        let prior_size = if open_entry_position_size == 0.0
            && let Some(exit) = previous
            && let Some(entry) = self.order_book.entries().find_by_id(&from_entry)
            && entry.key.0 > exit.key.0
        {
            self.order_book
                .remove_exit_by_identity_and_key(&id, &from_entry, None);
            0.0
        } else {
            previous.map_or(0.0, |exit| exit.reserved_quantity)
        };
        // A quantity applies to each matching trade. Preserve the slices
        // even when FIFO later routes more than one to the oldest lot.
        let (quantity, requested) =
            self.exit_trade_slices(&id, &from_entry, request, quantity, requested);
        let reserved = self
            .order_book
            .exits()
            .total_reserved_for_entry(&from_entry, Some((&id, &from_entry)));
        let available = self
            .quantity_rules
            .remaining(target_position_size, reserved);
        // Per-lot sizes are already on the quantity grid. Truncating their
        // sum again can turn an unchanged renewal into a new submission.
        let reserved_quantity = if matches!(quantity, PendingExitQuantity::PerTrade { .. }) {
            requested.min(available)
        } else {
            self.quantity_rules.reduction(requested, available)
        };
        if self
            .order_book
            .exits()
            .find_by_identity(&id, &from_entry)
            .is_some_and(|pending_exit| {
                pending_exit.id == id
                    && pending_exit.from_entry == from_entry
                    && pending_exit.trigger.placement_equivalent(&trigger)
                    && pending_exit.quantity.same_request(&quantity)
                    && pending_exit.reserved_quantity == reserved_quantity
                    && pending_exit.metadata == metadata
            })
        {
            return;
        }

        let pending_exit = PendingExit {
            key: InternalOrderKey(0),
            id,
            from_entry,
            target_trade_key: None,
            trigger,
            multiple_reservation: inactive || quantity != PendingExitQuantity::Full,
            quantity,
            reserved_quantity,
            last_update_bar_index: bar_index,
            metadata,
        };
        if by_lot {
            self.place_full_lot_exits(&pending_exit);
            return;
        }
        let exit_id = pending_exit.id.clone();
        let exit_from = pending_exit.from_entry.clone();
        if inactive
            || self
                .order_book
                .exits()
                .has_per_entry_exit(&exit_id, &exit_from)
        {
            // Relative exits may still be waiting for the entry price, or
            // already be expanded into one trigger per open trade.
            self.order_book.remove_exit_targets(&exit_id, &exit_from);
        }
        if exit_from.is_empty() && pending_exit.quantity == PendingExitQuantity::Full && !inactive {
            for template in self.order_book.exits().all_entry_deferred_relative_exits() {
                self.order_book.remove_exit_targets(&template.id, "");
            }
        }
        self.order_book.replace_or_append_exit(pending_exit);
        self.assign_placed_exit_oca(&exit_id, &exit_from);
        if prior_size > reserved_quantity {
            self.redistribute_exit_quantity(&exit_from);
        }
    }

    fn exit_trade_slices(
        &self,
        id: &str,
        entry: &str,
        request: ExitQuantityRequest,
        quantity: PendingExitQuantity,
        requested: f64,
    ) -> (PendingExitQuantity, f64) {
        // The native per-trade allocation probes cover FIFO. Keep explicit
        // ANY entry sizing on its existing entry-scoped allocation path.
        if (!entry.is_empty() && self.close_entries_rule == pine_ir::StrategyCloseEntriesRule::Any)
            || request == ExitQuantityRequest::Full
            || (!entry.is_empty()
                && self.pyramiding_limit <= 1
                && self.trade_ledger.open_count() < 2
                // strategy.order bypasses the pyramiding limit. Several
                // pending limit orders can fill on the same leg.
                && self.order_book.entries().find_by_id(entry).is_none_or(|pending|pending.enforce_pyramiding))
        {
            return (quantity, requested);
        }
        let mut slices = Vec::new();
        request.sizes_for_trades(
            &self.trade_ledger,
            id,
            entry,
            self.quantity_rules,
            &mut slices,
        );
        let total = if self.trade_ledger.open_count() == 0 {
            requested
        } else {
            slices.iter().map(|slice| slice.qty).sum()
        };
        (
            PendingExitQuantity::PerTrade {
                request,
                sizes: slices,
                queue: self.trade_ledger.exit_queue(),
            },
            total,
        )
    }

    // Rebind existing exit calls after a new entry fills, keeping trigger
    // priority and excluding older lots that already used this exit ID.
    pub(super) fn expand_entry_exits(
        &mut self,
        entry: &str,
        price_fill: Option<(f64, StrategyCommandOrigin)>,
    ) {
        let mut all_remaining = self.position_size.abs();
        if !all_remaining.is_finite() || all_remaining == 0.0 {
            return;
        }
        if !self
            .order_book
            .exits()
            .iter()
            .any(|exit| exit.from_entry.is_empty() || exit.from_entry == entry)
        {
            return;
        }
        // strategy.order ignores the entry limit. Give even its first fill
        // a queue slot so an unchanged exit keeps priority over later lots.
        if let Some((price, origin)) = price_fill
            && (self.pyramiding_limit > 1 || origin == StrategyCommandOrigin::Order)
        {
            self.attach_full_lot_exit(entry, price);
        }
        let mut named_remaining = self.exit_target_quantity(entry);
        for exit in self.order_book.exits_mut().iter_mut() {
            if exit.target_trade_key.is_some() {
                continue;
            }
            let remaining = if exit.from_entry.is_empty() {
                &mut all_remaining
            } else if exit.from_entry == entry {
                &mut named_remaining
            } else {
                continue;
            };
            match &mut exit.quantity {
                PendingExitQuantity::PerTrade { request, sizes, .. } => {
                    request.sizes_for_trades(
                        &self.trade_ledger,
                        &exit.id,
                        &exit.from_entry,
                        self.quantity_rules,
                        sizes,
                    );
                    exit.reserved_quantity =
                        remaining.min(sizes.iter().map(|slice| slice.qty).sum());
                }
                // A resting price order can be resized under the same ID.
                // Market entries keep the quantities reserved at submission.
                PendingExitQuantity::Full if exit.from_entry.is_empty() || price_fill.is_some() => {
                    exit.reserved_quantity = *remaining
                }
                _ => {}
            }
            *remaining = self
                .quantity_rules
                .remaining(*remaining, exit.reserved_quantity);
        }
    }

    pub(super) fn redistribute_exit_quantity(&mut self, entry: &str) {
        let open = self.exit_target_quantity(entry);
        let size = if open > 0.0 {
            open
        } else {
            self.order_book
                .entries()
                .pending_entry_target(entry)
                .map_or(0.0, |(_, qty)| qty)
        };
        self.order_book
            .exits_mut()
            .distribute_available(entry, size, self.quantity_rules);
    }

    pub(super) fn resolve_exit_quantity_request_for_available(
        &mut self,
        quantity: ExitQuantityRequest,
        target_quantity: f64,
        available_quantity: f64,
    ) -> Option<(PendingExitQuantity, f64)> {
        if !target_quantity.is_finite() || target_quantity <= 0.0 {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_EXIT_QTY".to_owned(),
                message: "`strategy.exit` target quantity must be positive".to_owned(),
            });
            return None;
        }
        if !available_quantity.is_finite() || available_quantity <= 0.0 {
            self.diagnostics.push(RuntimeDiagnostic {
                code: "E_STRATEGY_EXIT_QTY".to_owned(),
                message: "`strategy.exit` reserved quantity must be positive".to_owned(),
            });
            return None;
        }

        match quantity {
            ExitQuantityRequest::Full => Some((PendingExitQuantity::Full, available_quantity)),
            ExitQuantityRequest::Fixed(qty) => {
                if !PendingExitQuantity::Fixed(qty).is_valid() {
                    self.diagnostics.push(RuntimeDiagnostic {
                        code: "E_STRATEGY_EXIT_QTY".to_owned(),
                        message: "`strategy.exit` quantity must be finite and positive".to_owned(),
                    });
                    return None;
                }
                let qty = self.quantity_rules.explicit_quantity(qty);
                let reserved = self.quantity_rules.reduction(qty, available_quantity);
                (qty.is_finite() && qty > 0. && reserved.is_finite() && reserved > 0.)
                    .then_some((PendingExitQuantity::Fixed(qty), reserved))
            }
            ExitQuantityRequest::Percent(qty_percent) => {
                if !qty_percent.is_finite() || qty_percent <= 0.0 {
                    self.diagnostics.push(RuntimeDiagnostic {
                        code: "E_STRATEGY_EXIT_QTY_PERCENT".to_owned(),
                        message: "`strategy.exit` qty_percent must be finite and positive"
                            .to_owned(),
                    });
                    return None;
                }
                let raw = self
                    .quantity_rules
                    .exit_percent(target_quantity, qty_percent);
                let quantity = self.quantity_rules.explicit_quantity(raw);
                let reserved = self.quantity_rules.reduction(quantity, available_quantity);
                (quantity.is_finite() && quantity > 0. && reserved.is_finite() && reserved > 0.)
                    .then_some((PendingExitQuantity::Fixed(quantity), reserved))
            }
        }
    }
}
