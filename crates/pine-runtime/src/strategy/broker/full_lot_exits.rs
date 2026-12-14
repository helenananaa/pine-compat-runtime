use super::{
    BrokerState,
    pending_entries::PendingEntryKind,
    pending_exits::{ExitSlice, PendingExit, PendingExitQuantity, PendingExitTrigger},
};

impl PendingExitTrigger {
    fn fixed_legs(&self) -> (Option<f64>, Option<f64>) {
        match *self {
            Self::Stop(price) => (Some(price), None),
            Self::Limit(price) => (None, Some(price)),
            Self::Bracket { downside, upside } => (Some(downside), Some(upside)),
            _ => (None, None),
        }
    }
}

impl BrokerState {
    // A named FIFO exit needs independent triggers when other names can
    // consume its public trade, or a price order can add a later lot.
    // Keep an aggregate exit for an isolated batch of existing trades.
    pub(super) fn use_full_lot_exits(
        &self,
        id: &str,
        entry: &str,
        trigger: &PendingExitTrigger,
        quantity: &PendingExitQuantity,
    ) -> bool {
        !entry.is_empty()
            && self.pyramiding_limit > 1
            && self.close_entries_rule != pine_ir::StrategyCloseEntriesRule::Any
            && trigger.fixed_legs() != (None, None)
            && matches!(
                quantity,
                PendingExitQuantity::Full | PendingExitQuantity::FullLot { .. }
            )
            && self.current_exit_oca_name().is_none()
            && self.pending_exit_oca(id, entry).is_none()
            && !self
                .order_book
                .exits()
                .iter()
                .any(|other| other.from_entry == entry && other.id != id)
    }

    pub(super) fn needs_independent_exits(&self, id: &str, entry: &str) -> bool {
        self.trade_ledger
            .exit_lots
            .iter()
            .any(|lot| lot.id != entry)
            || self
                .order_book
                .entries()
                .find_by_id(entry)
                .is_some_and(|e| e.kind != PendingEntryKind::Market)
            || self
                .order_book
                .exits()
                .find_by_identity(id, entry)
                .is_some_and(|exit| matches!(exit.quantity, PendingExitQuantity::FullLot { .. }))
    }

    pub(super) fn place_full_lot_exits(&mut self, template: &PendingExit) {
        self.order_book
            .remove_exit_by_identity_and_key(&template.id, &template.from_entry, None);
        for lot in &self.trade_ledger.exit_lots {
            if lot.id != template.from_entry {
                continue;
            }
            let slice = ExitSlice {
                key: lot.key,
                qty: lot.quantity,
            };
            let old = self.order_book.exits().find_by_identity_and_key(
                &template.id,
                &template.from_entry,
                Some(lot.key),
            );
            if let Some(old) = old
                && old.trigger == template.trigger
                && old.reserved_quantity == slice.qty
                && old.metadata == template.metadata
            {
                continue;
            }
            let mut exit = template.clone();
            exit.target_trade_key = Some(lot.key);
            exit.reserved_quantity = slice.qty;
            // Each changed leg returns to the back of its own price queue.
            // A metadata-only renewal leaves both priorities intact.
            let seq = self.order_book.next_order_sequence();
            let mut stop_sequence = seq;
            let mut limit_sequence = seq;
            if let Some(old) = old
                && let PendingExitQuantity::FullLot {
                    stop_sequence: stop,
                    limit_sequence: limit,
                    ..
                } = old.quantity
            {
                let (new_stop, new_limit) = exit.trigger.fixed_legs();
                let (prev_stop, prev_limit) = old.trigger.fixed_legs();
                if new_stop == prev_stop {
                    stop_sequence = stop;
                }
                if new_limit == prev_limit {
                    limit_sequence = limit;
                }
                if old.trigger != exit.trigger {
                    self.order_book.allocate_key();
                }
            }
            exit.quantity = PendingExitQuantity::FullLot {
                slice,
                stop_sequence,
                limit_sequence,
            };
            self.order_book.replace_or_append_exit(exit);
        }
    }

    pub(super) fn attach_full_lot_exit(&mut self, entry: &str, price: f64) {
        let Some(exit) = self
            .order_book
            .exits()
            .iter()
            .find(|e| e.from_entry == entry)
        else {
            return;
        };
        if !self.use_full_lot_exits(&exit.id, entry, &exit.trigger, &exit.quantity) {
            return;
        }
        let Some(direction) = self.active_close_direction() else {
            return;
        };
        // An already triggered stop covers the original lots only. A
        // marketable limit also applies to the new entry on this tick.
        if exit.target_trade_key.is_some()
            && exit
                .trigger
                .fixed_legs()
                .0
                .is_some_and(|stop| super::candidates::exit_stop_marketable(direction, price, stop))
        {
            return;
        }
        self.place_full_lot_exits(&exit.clone());
    }
}
