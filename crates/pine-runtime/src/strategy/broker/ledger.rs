use super::StrategyOrderMetadata;
use std::{cmp::Reverse, collections::HashMap, sync::Arc};

// The queue belongs to the exit submission, not the FIFO ledger. The
// bucket order is an observed tie-break for simultaneous all-entry fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ExitQueue {
    next_key: u64,
    mask: u32,
}

fn entry_bucket(id: &str, mask: u32) -> u32 {
    let hash = id.encode_utf16().fold(0_u32, |h, unit| {
        h.wrapping_mul(31).wrapping_add(u32::from(unit))
    });
    (hash ^ (hash >> 16)) & mask
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum TradeDirection {
    #[default]
    Long,
    Short,
}

impl TradeDirection {
    pub(super) fn signed_quantity(self, quantity: f64) -> f64 {
        match self {
            Self::Long => quantity,
            Self::Short => -quantity,
        }
    }
}

// An exit belongs to its originating entry, even if FIFO books the
// reduction against an older trade. Keep that entry's remaining size
// and pyramiding slot separate from the public open-trade ledger.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ExitLot {
    pub(super) key: u64,
    pub(super) id: String,
    pub(super) entry_price: f64,
    pub(super) original_quantity: f64,
    pub(super) quantity: f64,
    pub(super) filled_exit_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct OpenTrade {
    pub(super) extrema: super::trade_extrema::TradeExtrema,
    pub(super) key: u64,
    pub(super) id: String,
    pub(super) direction: TradeDirection,
    pub(super) quantity: f64,
    pub(super) entry_price: f64,
    pub(super) entry_bar_index: usize,
    pub(super) entry_time: i64,
    pub(super) entry_commission: f64,
    pub(super) max_high: Option<f64>,
    pub(super) min_low: Option<f64>,
    pub(super) equity_on_entry: Option<f64>,
    pub(super) min_equity_before_entry: Option<f64>,
    pub(super) max_equity_before_entry: Option<f64>,
    pub(super) entry_metadata: StrategyOrderMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct NetPosition {
    pub(super) signed_size: f64,
    pub(super) avg_price: f64,
}

impl Default for NetPosition {
    fn default() -> Self {
        Self {
            signed_size: 0.0,
            avg_price: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct TradeAllocation {
    pub(super) extrema: super::trade_extrema::TradeExtrema,
    pub(super) trade_index: usize,
    pub(super) trade_key: u64,
    pub(super) entry_id: String,
    pub(super) direction: TradeDirection,
    pub(super) entry_price: f64,
    pub(super) entry_bar_index: usize,
    pub(super) entry_time: i64,
    pub(super) quantity: f64,
    pub(super) entry_commission: f64,
    pub(super) entry_metadata: StrategyOrderMetadata,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct TradeLedger {
    open_trades: Vec<OpenTrade>,
    pub(super) exit_lots: Vec<ExitLot>,
    net_position: NetPosition,
    next_trade_key: u64,
    entry_sequence: Arc<HashMap<String, usize>>,
}

impl TradeLedger {
    pub(super) fn open_long(&mut self, trade: OpenTrade) {
        self.open_trades.clear();
        self.exit_lots.clear();
        self.append_long(trade);
    }

    pub(super) fn open_short(&mut self, trade: OpenTrade) {
        self.open_trades.clear();
        self.exit_lots.clear();
        self.append_short(trade);
    }

    #[allow(dead_code)]
    pub(super) fn append_long(&mut self, mut trade: OpenTrade) {
        trade.direction = TradeDirection::Long;
        self.append_trade(trade);
    }

    pub(super) fn append_short(&mut self, mut trade: OpenTrade) {
        trade.direction = TradeDirection::Short;
        self.append_trade(trade);
    }

    pub(super) fn next_trade_key(&self) -> u64 {
        self.next_trade_key
    }

    fn append_trade(&mut self, mut trade: OpenTrade) {
        if !self.entry_sequence.contains_key(&trade.id) {
            let index = self.entry_sequence.len();
            Arc::make_mut(&mut self.entry_sequence).insert(trade.id.clone(), index);
        }
        trade.key = self.next_trade_key;
        self.next_trade_key = self.next_trade_key.saturating_add(1);
        self.exit_lots.push(ExitLot {
            key: trade.key,
            id: trade.id.clone(),
            entry_price: trade.entry_price,
            quantity: trade.quantity,
            original_quantity: trade.quantity,
            filled_exit_ids: Vec::new(),
        });
        self.open_trades.push(trade);
        self.rebuild_net_position();
    }

    pub(super) fn exit_lot(&self, key: u64) -> Option<&ExitLot> {
        let index = self
            .exit_lots
            .binary_search_by_key(&key, |lot| lot.key)
            .ok()?;
        self.exit_lots.get(index)
    }

    pub(super) fn exit_queue(&self) -> ExitQueue {
        let mut buckets = 16_u32;
        while self.entry_sequence.len() > (buckets as usize / 4) * 3 && buckets < (1 << 30) {
            buckets *= 2;
        }
        ExitQueue {
            next_key: self.next_trade_key,
            mask: buckets - 1,
        }
    }

    pub(super) fn order_exit_slices(
        &self,
        queue: ExitQueue,
        sizes: &mut [super::pending_exits::ExitSlice],
    ) {
        if sizes.len() < 2 {
            return;
        }
        // Equal IDs keep their original lot order. Orders attached to
        // subsequent fills enter at the tail, after the existing groups.
        sizes.sort_by_cached_key(|slice| {
            if slice.key < queue.next_key
                && let Ok(index) = self.exit_lots.binary_search_by_key(&slice.key, |t| t.key)
            {
                let id = &self.exit_lots[index].id;
                return (
                    entry_bucket(id, queue.mask),
                    Reverse(self.entry_sequence[id]),
                );
            }
            (u32::MAX, Reverse(0))
        });
    }

    fn debit_exit_lots(
        &mut self,
        allocations: &[TradeAllocation],
        rules: crate::QuantityRules,
        exit: Option<(&str, &[super::pending_exits::ExitSlice])>,
    ) {
        if allocations.is_empty() {
            return;
        }
        let mut left: f64 = allocations.iter().map(|part| part.quantity).sum();
        if let Some((id, sizes)) = exit {
            for slice in sizes {
                if left <= rules.grid_tolerance() {
                    break;
                }
                if slice.qty <= 0.0 {
                    continue;
                }
                if let Ok(index) = self
                    .exit_lots
                    .binary_search_by_key(&slice.key, |lot| lot.key)
                {
                    let lot = &mut self.exit_lots[index];
                    let qty = left.min(slice.qty).min(lot.quantity);
                    lot.quantity = rules.remaining(lot.quantity, qty);
                    left = rules.remaining(left, qty);
                    lot.filled_exit_ids.push(id.to_owned());
                }
            }
        } else {
            // Direct closes and generic orders release the affected slots.
            for part in allocations {
                if let Ok(index) = self
                    .exit_lots
                    .binary_search_by_key(&part.trade_key, |lot| lot.key)
                {
                    let lot = &mut self.exit_lots[index];
                    let qty = part.quantity.min(lot.quantity);
                    lot.quantity = rules.remaining(lot.quantity, qty);
                    left = rules.remaining(left, qty);
                }
            }
        }
        // A FIFO debit may reference a trade whose original quantity was
        // consumed earlier. Allocate any such balance in entry order.
        for lot in &mut self.exit_lots {
            if left <= rules.grid_tolerance() {
                break;
            }
            let qty = left.min(lot.quantity);
            lot.quantity = rules.remaining(lot.quantity, qty);
            left = rules.remaining(left, qty);
        }
        self.exit_lots
            .retain(|lot| lot.quantity > rules.grid_tolerance());
    }

    pub(super) fn record_single_trade_exit(&mut self, entry: &str, id: &str) {
        if let [trade] = self.exit_lots.as_mut_slice()
            && trade.id == entry
            && !trade.filled_exit_ids.iter().any(|done| done == id)
        {
            trade.filled_exit_ids.push(id.to_owned());
        }
    }

    pub(super) fn update_extremes(&mut self, high: f64, low: f64, rate: f64) {
        for open_trade in &mut self.open_trades {
            open_trade.extrema.observe(
                open_trade.entry_price,
                open_trade.direction.signed_quantity(1.0),
                open_trade.entry_commission / open_trade.quantity,
                (high, low),
                rate,
            );
            if high.is_finite() {
                open_trade.max_high = Some(
                    open_trade
                        .max_high
                        .map_or(high, |current| current.max(high)),
                );
            }
            if low.is_finite() {
                open_trade.min_low =
                    Some(open_trade.min_low.map_or(low, |current| current.min(low)));
            }
        }
    }

    #[allow(dead_code)]
    pub(super) fn allocate_exit_fifo(
        &self,
        from_entry: Option<&str>,
        requested_quantity: f64,
    ) -> Vec<TradeAllocation> {
        self.allocate_exit_fifo_for_direction(TradeDirection::Long, from_entry, requested_quantity)
    }

    pub(super) fn allocate_exit_fifo_for_direction(
        &self,
        direction: TradeDirection,
        from_entry: Option<&str>,
        requested_quantity: f64,
    ) -> Vec<TradeAllocation> {
        self.allocate_fifo(direction, from_entry, requested_quantity, 0.0)
    }

    pub(super) fn allocate_fifo(
        &self,
        direction: TradeDirection,
        from_entry: Option<&str>,
        requested_quantity: f64,
        grid_tolerance: f64,
    ) -> Vec<TradeAllocation> {
        if !requested_quantity.is_finite() || requested_quantity <= 0.0 {
            return Vec::new();
        }

        let mut remaining = requested_quantity;
        let mut allocations = Vec::new();
        for (trade_index, trade) in self.open_trades.iter().enumerate() {
            if trade.direction != direction {
                continue;
            }
            if from_entry.is_some_and(|entry_id| trade.id != entry_id) {
                continue;
            }
            if remaining <= 0.0 {
                break;
            }

            // A sum of grid-sized slices can differ from the same lots
            // debited in FIFO order by a few ULPs. Consume the exact lot
            // at that boundary without dropping unquantized residuals.
            if (remaining - trade.quantity).abs() <= grid_tolerance {
                remaining = trade.quantity;
            }
            let quantity = remaining.min(trade.quantity);
            if quantity <= 0.0 {
                continue;
            }
            allocations.push(Self::allocation_for_trade(trade_index, trade, quantity));
            remaining -= quantity;
        }
        allocations
    }

    pub(super) fn allocate_exit_for_close_rule(
        &self,
        direction: TradeDirection,
        from_entry: Option<&str>,
        requested_quantity: f64,
        rule: pine_ir::StrategyCloseEntriesRule,
        grid_tolerance: f64,
    ) -> Vec<TradeAllocation> {
        // FIFO closes the oldest trade regardless of the sizing entry ID.
        let filter = match rule {
            pine_ir::StrategyCloseEntriesRule::Any => from_entry,
            _ => None,
        };
        self.allocate_fifo(direction, filter, requested_quantity, grid_tolerance)
    }

    pub(super) fn allocate_all_for_direction(
        &self,
        direction: TradeDirection,
    ) -> Vec<TradeAllocation> {
        self.open_trades
            .iter()
            .enumerate()
            .filter(|(_, trade)| trade.direction == direction)
            .map(|(index, trade)| Self::allocation_for_trade(index, trade, trade.quantity))
            .collect()
    }

    #[allow(dead_code)]
    pub(super) fn allocate_exit_any_for_entry(
        &self,
        entry_id: &str,
        requested_quantity: f64,
    ) -> Vec<TradeAllocation> {
        self.allocate_exit_any_for_entry_direction(
            TradeDirection::Long,
            entry_id,
            requested_quantity,
        )
    }

    pub(super) fn allocate_exit_any_for_entry_direction(
        &self,
        direction: TradeDirection,
        entry_id: &str,
        requested_quantity: f64,
    ) -> Vec<TradeAllocation> {
        self.allocate_fifo(direction, Some(entry_id), requested_quantity, 0.0)
    }

    #[allow(dead_code)]
    pub(super) fn allocate_exit_for_key(
        &self,
        trade_key: u64,
        requested_quantity: f64,
    ) -> Vec<TradeAllocation> {
        if !requested_quantity.is_finite() || requested_quantity <= 0.0 {
            return Vec::new();
        }

        let Some((trade_index, trade)) = self
            .open_trades
            .iter()
            .enumerate()
            .find(|(_, trade)| trade.key == trade_key)
        else {
            return Vec::new();
        };

        let quantity = requested_quantity.min(trade.quantity);
        if quantity <= 0.0 {
            return Vec::new();
        }

        vec![Self::allocation_for_trade(trade_index, trade, quantity)]
    }

    pub(super) fn apply_allocations(
        &mut self,
        allocations: &[TradeAllocation],
        rules: crate::QuantityRules,
        exit: Option<(&str, &[super::pending_exits::ExitSlice])>,
    ) {
        self.debit_exit_lots(allocations, rules, exit);
        for allocation in allocations.iter().rev() {
            let Some(open_trade) = self.open_trades.get_mut(allocation.trade_index) else {
                continue;
            };
            if open_trade.id != allocation.entry_id
                || !allocation.quantity.is_finite()
                || allocation.quantity <= 0.0
            {
                continue;
            }

            if allocation.quantity >= open_trade.quantity {
                self.open_trades.remove(allocation.trade_index);
            } else {
                open_trade.quantity = rules.remaining(open_trade.quantity, allocation.quantity);
                open_trade.entry_commission -= allocation.entry_commission;
            }
        }
        if self.open_trades.is_empty() {
            self.exit_lots.clear();
        }
        self.rebuild_net_position();
    }

    fn allocation_for_trade(
        trade_index: usize,
        trade: &OpenTrade,
        quantity: f64,
    ) -> TradeAllocation {
        let entry_commission = trade.entry_commission * (quantity / trade.quantity);
        TradeAllocation {
            extrema: trade.extrema,
            trade_index,
            trade_key: trade.key,
            entry_id: trade.id.clone(),
            direction: trade.direction,
            entry_price: trade.entry_price,
            entry_bar_index: trade.entry_bar_index,
            entry_time: trade.entry_time,
            quantity,
            entry_commission,
            entry_metadata: trade.entry_metadata.clone(),
        }
    }

    pub(super) fn computed_net_position(&self) -> NetPosition {
        let signed_size: f64 = self
            .open_trades
            .iter()
            .map(|trade| trade.direction.signed_quantity(trade.quantity))
            .sum();
        if !signed_size.is_finite() || signed_size == 0.0 {
            return NetPosition::default();
        }

        let net_side = if signed_size > 0.0 {
            TradeDirection::Long
        } else {
            TradeDirection::Short
        };
        let mut weighted_entry_value = 0.0;
        let mut side_quantity = 0.0;
        for trade in &self.open_trades {
            if trade.direction != net_side {
                continue;
            }
            weighted_entry_value += trade.quantity * trade.entry_price;
            side_quantity += trade.quantity;
        }
        if !side_quantity.is_finite() || side_quantity <= 0.0 {
            return NetPosition::default();
        }
        NetPosition {
            signed_size,
            avg_price: weighted_entry_value / side_quantity,
        }
    }

    fn rebuild_net_position(&mut self) {
        self.net_position = self.computed_net_position();
    }

    #[cfg(test)]
    pub(super) fn open_trade(&self) -> Option<&OpenTrade> {
        self.open_trades.first()
    }

    pub(super) fn open_trades(&self) -> &[OpenTrade] {
        &self.open_trades
    }

    pub(super) fn open_at(&self, index: usize) -> Option<&OpenTrade> {
        self.open_trades.get(index)
    }

    #[allow(dead_code)]
    pub(super) fn open_by_key(&self, key: u64) -> Option<&OpenTrade> {
        self.open_trades.iter().find(|trade| trade.key == key)
    }

    #[cfg(test)]
    pub(super) fn append_open_trade_for_test(&mut self, trade: OpenTrade) {
        self.append_trade(trade);
    }

    pub(super) fn net_position(&self) -> NetPosition {
        self.net_position
    }

    pub(super) fn open_count(&self) -> usize {
        self.open_trades.len()
    }

    #[cfg(test)]
    pub(super) fn open_quantity_for_entry(&self, entry_id: &str) -> f64 {
        self.open_quantity_for_entry_direction(TradeDirection::Long, entry_id)
    }

    pub(super) fn open_quantity_for_entry_direction(
        &self,
        direction: TradeDirection,
        entry_id: &str,
    ) -> f64 {
        self.open_trades
            .iter()
            .filter(|trade| trade.direction == direction && trade.id == entry_id)
            .map(|trade| trade.quantity)
            .sum()
    }

    #[allow(dead_code)]
    pub(super) fn open_quantity_for_key(&self, key: u64) -> f64 {
        self.open_trades
            .iter()
            .filter(|trade| trade.key == key)
            .map(|trade| trade.quantity)
            .sum()
    }

    pub(super) fn first_open_entry_price_for_entry(&self, entry_id: &str) -> Option<f64> {
        self.open_trades
            .iter()
            .find(|trade| trade.id == entry_id)
            .map(|trade| trade.entry_price)
    }

    #[allow(dead_code)]
    pub(super) fn open_entry_price_for_key(&self, key: u64) -> Option<f64> {
        self.open_by_key(key).map(|trade| trade.entry_price)
    }
}
