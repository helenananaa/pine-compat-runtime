use super::StrategyExitMetadata;
use super::ledger::TradeDirection;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum PendingExitTrigger {
    // A price evaluated to na. Keep the reservation without a fill candidate.
    Inactive,
    Stop(f64),
    Limit(f64),
    Bracket { downside: f64, upside: f64 },
    Trailing(PendingTrailingExit),
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub(super) enum DeferredRelativeExitTrigger {
    Combined(super::combined_exits::CombinedExitSpec),
    // A named partial tick exit remains armed for later matching fills.
    PerEntry(super::combined_exits::CombinedExitSpec),
    ProfitTicks {
        ticks: f64,
        mintick: f64,
    },
    LossTicks {
        ticks: f64,
        mintick: f64,
    },
    TrailPoints {
        activation_ticks: f64,
        offset_ticks: f64,
        mintick: f64,
    },
    Bracket {
        downside: DeferredBracketLeg,
        upside: DeferredBracketLeg,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub(super) enum DeferredBracketLeg {
    Absolute(f64),
    RelativeProfit { ticks: f64, mintick: f64 },
    RelativeLoss { ticks: f64, mintick: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ExitSlice {
    pub(super) key: u64,
    pub(super) qty: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum PendingExitQuantity {
    Full,
    // A named full exit attached to one source lot. The two sides of a
    // bracket can be amended independently without losing queue priority.
    FullLot {
        slice: ExitSlice,
        stop_sequence: u64,
        limit_sequence: u64,
    },
    Fixed(f64),
    PerTrade {
        request: ExitQuantityRequest,
        sizes: Vec<ExitSlice>,
        queue: super::ledger::ExitQueue,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ExitQuantityRequest {
    Full,
    Fixed(f64),
    Percent(f64),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TrailPriceExitSpec {
    pub(crate) activation_price: f64,
    pub(crate) offset_ticks: f64,
    pub(crate) mintick: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TrailPointsExitSpec {
    pub(crate) activation_ticks: f64,
    pub(crate) offset_ticks: f64,
    pub(crate) mintick: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PendingTrailingExit {
    pub(super) spec: PendingTrailingSpec,
    pub(super) state: PendingTrailingState,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PendingTrailingSpec {
    pub(super) fixed_stop: Option<f64>,
    pub(super) fixed_limit: Option<f64>,
    pub(super) activation: PendingTrailingActivation,
    pub(super) offset_price_distance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum PendingTrailingActivation {
    Price(f64),
    Points { ticks: f64, price: f64 },
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PendingTrailingState {
    Inactive,
    Active { stop_price: f64 },
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub(super) enum PendingTrailingUpdate {
    NoChange,
    Persist(PendingTrailingExit),
    Candidate(PendingExitTouch),
}

impl PendingTrailingActivation {
    pub(super) fn price(&self) -> f64 {
        match self {
            Self::Price(price) | Self::Points { price, .. } => *price,
        }
    }
}

impl PendingTrailingExit {
    #[cfg(test)]
    pub(super) fn evaluate_update(&self, high: f64, low: f64) -> PendingTrailingUpdate {
        self.evaluate_update_for(TradeDirection::Long, high, low)
    }

    #[allow(dead_code)]
    pub(super) fn evaluate_update_for(
        &self,
        direction: TradeDirection,
        high: f64,
        low: f64,
    ) -> PendingTrailingUpdate {
        match (direction, self.state) {
            (TradeDirection::Long, PendingTrailingState::Inactive) => {
                if high >= self.spec.activation.price() {
                    return PendingTrailingUpdate::Persist(Self {
                        spec: self.spec.clone(),
                        state: PendingTrailingState::Active {
                            stop_price: high - self.spec.offset_price_distance,
                        },
                    });
                }
                PendingTrailingUpdate::NoChange
            }
            (TradeDirection::Long, PendingTrailingState::Active { stop_price }) => {
                if low <= stop_price {
                    return PendingTrailingUpdate::Candidate(PendingExitTouch {
                        exit_price: stop_price,
                        side: PendingExitSide::Stop,
                    });
                }

                let next_stop = high - self.spec.offset_price_distance;
                if next_stop > stop_price {
                    PendingTrailingUpdate::Persist(Self {
                        spec: self.spec.clone(),
                        state: PendingTrailingState::Active {
                            stop_price: next_stop,
                        },
                    })
                } else {
                    PendingTrailingUpdate::NoChange
                }
            }
            (TradeDirection::Short, PendingTrailingState::Inactive) => {
                if low <= self.spec.activation.price() {
                    return PendingTrailingUpdate::Persist(Self {
                        spec: self.spec.clone(),
                        state: PendingTrailingState::Active {
                            stop_price: low + self.spec.offset_price_distance,
                        },
                    });
                }
                PendingTrailingUpdate::NoChange
            }
            (TradeDirection::Short, PendingTrailingState::Active { stop_price }) => {
                if high >= stop_price {
                    return PendingTrailingUpdate::Candidate(PendingExitTouch {
                        exit_price: stop_price,
                        side: PendingExitSide::Stop,
                    });
                }

                let next_stop = low + self.spec.offset_price_distance;
                if next_stop < stop_price {
                    PendingTrailingUpdate::Persist(Self {
                        spec: self.spec.clone(),
                        state: PendingTrailingState::Active {
                            stop_price: next_stop,
                        },
                    })
                } else {
                    PendingTrailingUpdate::NoChange
                }
            }
        }
    }
}

impl PendingExitTrigger {
    pub(super) fn prices_are_finite(&self) -> bool {
        match self {
            Self::Inactive => true,
            Self::Stop(price) | Self::Limit(price) => price.is_finite(),
            Self::Bracket { downside, upside } => downside.is_finite() && upside.is_finite(),
            Self::Trailing(trailing) => {
                trailing.spec.activation.price().is_finite()
                    && trailing.spec.offset_price_distance.is_finite()
                    && trailing.spec.fixed_stop.is_none_or(f64::is_finite)
                    && trailing.spec.fixed_limit.is_none_or(f64::is_finite)
            }
        }
    }

    pub(super) fn placement_equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Trailing(left), Self::Trailing(right)) => left.spec == right.spec,
            _ => self == other,
        }
    }

    #[cfg(test)]
    pub(super) fn single_trigger_side(&self) -> Option<PendingExitSide> {
        match self {
            Self::Stop(_) => Some(PendingExitSide::Stop),
            Self::Limit(_) => Some(PendingExitSide::Limit),
            Self::Inactive | Self::Bracket { .. } | Self::Trailing(_) => None,
        }
    }

    #[cfg(test)]
    pub(super) fn reservation_family(&self) -> PendingExitReservationFamily {
        if self.single_trigger_side().is_some() {
            return PendingExitReservationFamily::SingleTrigger;
        }
        if self.is_trailing_reservation_candidate() {
            return PendingExitReservationFamily::Trailing;
        }
        match self {
            Self::Inactive => PendingExitReservationFamily::SingleTrigger,
            Self::Bracket { .. } => PendingExitReservationFamily::Bracket,
            Self::Stop(_) | Self::Limit(_) | Self::Trailing(_) => {
                unreachable!("single and trailing triggers returned above")
            }
        }
    }

    #[cfg(test)]
    pub(super) fn is_trailing_reservation_candidate(&self) -> bool {
        matches!(self, Self::Trailing(_))
    }

    #[cfg(test)]
    pub(super) fn touched_candidate(
        &self,
        high: f64,
        low: f64,
        limit_verification_offset: f64,
    ) -> Option<PendingExitTouch> {
        self.touched_candidate_for(TradeDirection::Long, high, low, limit_verification_offset)
    }

    pub(super) fn touched_candidate_for(
        &self,
        direction: TradeDirection,
        high: f64,
        low: f64,
        limit_verification_offset: f64,
    ) -> Option<PendingExitTouch> {
        match (direction, self) {
            (TradeDirection::Long, Self::Stop(price)) if low <= *price => Some(PendingExitTouch {
                exit_price: *price,
                side: PendingExitSide::Stop,
            }),
            (TradeDirection::Long, Self::Limit(price))
                if high >= *price + limit_verification_offset =>
            {
                Some(PendingExitTouch {
                    exit_price: *price,
                    side: PendingExitSide::Limit,
                })
            }
            (TradeDirection::Long, Self::Bracket { downside, upside }) => {
                if low <= *downside {
                    Some(PendingExitTouch {
                        exit_price: *downside,
                        side: PendingExitSide::Stop,
                    })
                } else if high >= *upside + limit_verification_offset {
                    Some(PendingExitTouch {
                        exit_price: *upside,
                        side: PendingExitSide::Limit,
                    })
                } else {
                    None
                }
            }
            (TradeDirection::Short, Self::Stop(price)) if high >= *price => {
                Some(PendingExitTouch {
                    exit_price: *price,
                    side: PendingExitSide::Stop,
                })
            }
            (TradeDirection::Short, Self::Limit(price))
                if low <= *price - limit_verification_offset =>
            {
                Some(PendingExitTouch {
                    exit_price: *price,
                    side: PendingExitSide::Limit,
                })
            }
            (TradeDirection::Short, Self::Bracket { downside, upside }) => {
                if high >= *downside {
                    Some(PendingExitTouch {
                        exit_price: *downside,
                        side: PendingExitSide::Stop,
                    })
                } else if low <= *upside - limit_verification_offset {
                    Some(PendingExitTouch {
                        exit_price: *upside,
                        side: PendingExitSide::Limit,
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PendingExitReservationFamily {
    SingleTrigger,
    Bracket,
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PendingExitSide {
    Stop,
    Limit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PendingExitTouch {
    pub(super) exit_price: f64,
    pub(super) side: PendingExitSide,
}

impl PendingExitQuantity {
    // Identical renewals retain the queue of the original submission.
    pub(super) fn same_request(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::PerTrade {
                    request: lhs,
                    sizes: a,
                    ..
                },
                Self::PerTrade {
                    request: rhs,
                    sizes: b,
                    ..
                },
            ) => lhs == rhs && a == b,
            _ => self == other,
        }
    }

    pub(super) fn is_valid(&self) -> bool {
        match self {
            Self::Full => true,
            Self::FullLot { slice, .. } => slice.qty > 0.,
            Self::Fixed(qty) => qty.is_finite() && *qty > 0.0,
            Self::PerTrade { sizes, .. } => sizes.iter().any(|slice| slice.qty > 0.0),
        }
    }
}

impl ExitQuantityRequest {
    pub(super) fn sizes_for_trades(
        self,
        ledger: &super::ledger::TradeLedger,
        id: &str,
        entry: &str,
        rules: crate::QuantityRules,
        sizes: &mut Vec<ExitSlice>,
    ) {
        sizes.clear();
        for trade in &ledger.exit_lots {
            if trade.filled_exit_ids.iter().any(|done| done == id)
                || (!entry.is_empty() && trade.id != entry)
            {
                continue;
            }
            let qty = match self {
                Self::Fixed(qty) => qty,
                Self::Percent(percent) => rules.exit_percent(trade.original_quantity, percent),
                Self::Full => trade.quantity,
            };
            sizes.push(ExitSlice {
                key: trade.key,
                qty: rules.reduction(qty, trade.quantity),
            });
        }
    }

    pub(super) fn has_invalid_fixed_quantity(self) -> bool {
        matches!(self, Self::Fixed(qty) if !PendingExitQuantity::Fixed(qty).is_valid())
    }
}

#[derive(Debug, Clone)]
pub(super) struct PendingExit {
    pub(super) key: super::types::InternalOrderKey,
    pub(super) id: String,
    pub(super) from_entry: String,
    pub(super) target_trade_key: Option<u64>,
    pub(super) trigger: PendingExitTrigger,
    pub(super) quantity: PendingExitQuantity,
    pub(super) reserved_quantity: f64,
    pub(super) multiple_reservation: bool,
    pub(super) last_update_bar_index: usize,
    pub(super) metadata: StrategyExitMetadata,
}

impl PartialEq for PendingExit {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.from_entry == other.from_entry
            && self.target_trade_key == other.target_trade_key
            && self.trigger == other.trigger
            && self.quantity == other.quantity
            && self.reserved_quantity == other.reserved_quantity
            && self.multiple_reservation == other.multiple_reservation
            && self.last_update_bar_index == other.last_update_bar_index
            && self.metadata == other.metadata
    }
}

impl PendingExit {
    // A keyed per-lot exit is priced and debited against its source lot,
    // even when FIFO has already consumed the corresponding public trade.
    pub(super) fn fifo_lot_key(&self) -> Option<u64> {
        match self.quantity {
            PendingExitQuantity::PerTrade { .. } | PendingExitQuantity::FullLot { .. } => {
                self.target_trade_key
            }
            _ => None,
        }
    }

    // Keep a cancellable price instruction for later entries in this
    // position. It owns no quantity until the next matching entry fills.
    pub(super) fn park_for_later_entries(&mut self) -> bool {
        // Keyed triggers expire with their lot. Their price instruction
        // (if persistent) lives in the deferred book.
        if self.target_trade_key.is_some() {
            return false;
        }
        if !matches!(
            self.trigger,
            PendingExitTrigger::Limit(_)
                | PendingExitTrigger::Stop(_)
                | PendingExitTrigger::Bracket { .. }
        ) {
            return false;
        }
        let PendingExitQuantity::PerTrade { sizes, .. } = &mut self.quantity else {
            return false;
        };
        sizes.clear();
        self.reserved_quantity = 0.0;
        true
    }

    #[allow(dead_code)]
    pub(super) fn trade_direction(&self) -> super::ledger::TradeDirection {
        super::ledger::TradeDirection::Long
    }

    #[allow(dead_code)]
    pub(super) fn creation_sequence(&self) -> u64 {
        self.key.0
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DeferredRelativeExit {
    pub(super) id: String,
    pub(super) from_entry: String,
    pub(super) trigger: DeferredRelativeExitTrigger,
    pub(super) quantity: ExitQuantityRequest,
    pub(super) last_update_bar_index: usize,
    pub(super) metadata: StrategyExitMetadata,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct PendingExitBook {
    exits: Vec<PendingExit>,
    deferred_relative_exits: Vec<DeferredRelativeExit>,
    allow_same_bar_price_fills: bool,
}

impl PendingExitBook {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn set_allow_same_bar_price_fills(&mut self, allow_same_bar_price_fills: bool) {
        self.allow_same_bar_price_fills = allow_same_bar_price_fills;
    }

    pub(super) fn price_created_eligible(
        &self,
        last_update_bar_index: usize,
        bar_index: usize,
    ) -> bool {
        last_update_bar_index < bar_index
            || (self.allow_same_bar_price_fills && last_update_bar_index == bar_index)
    }

    #[allow(dead_code)]
    pub(super) fn current(&self) -> Option<&PendingExit> {
        self.exits.first()
    }

    #[allow(dead_code)]
    pub(super) fn current_mut(&mut self) -> Option<&mut PendingExit> {
        self.exits.first_mut()
    }

    #[allow(dead_code)]
    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut PendingExit> {
        self.exits.iter_mut()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &PendingExit> {
        self.exits.iter()
    }

    #[allow(dead_code)]
    pub(super) fn count(&self) -> usize {
        self.exits.len()
    }

    #[allow(dead_code)]
    pub(super) fn deferred_relative_count(&self) -> usize {
        self.deferred_relative_exits.len()
    }

    #[allow(dead_code)]
    pub(super) fn find_by_identity(&self, id: &str, from_entry: &str) -> Option<&PendingExit> {
        self.exits
            .iter()
            .find(|pending_exit| pending_exit.id == id && pending_exit.from_entry == from_entry)
    }

    #[allow(dead_code)]
    pub(super) fn find_by_identity_and_key(
        &self,
        id: &str,
        from_entry: &str,
        target_trade_key: Option<u64>,
    ) -> Option<&PendingExit> {
        self.exits.iter().find(|pending_exit| {
            pending_exit.id == id
                && pending_exit.from_entry == from_entry
                && pending_exit.target_trade_key == target_trade_key
        })
    }

    pub(super) fn find_mut_by_identity_and_key(
        &mut self,
        id: &str,
        from_entry: &str,
        target_trade_key: Option<u64>,
    ) -> Option<&mut PendingExit> {
        self.exits.iter_mut().find(|pending_exit| {
            pending_exit.id == id
                && pending_exit.from_entry == from_entry
                && pending_exit.target_trade_key == target_trade_key
        })
    }

    pub(super) fn find_mut_by_key(
        &mut self,
        key: super::types::InternalOrderKey,
    ) -> Option<&mut PendingExit> {
        self.exits.iter_mut().find(|pending| pending.key == key)
    }

    pub(super) fn remove_by_key(
        &mut self,
        key: super::types::InternalOrderKey,
    ) -> Option<PendingExit> {
        let position = self.exits.iter().position(|pending| pending.key == key)?;
        Some(self.exits.remove(position))
    }

    pub(super) fn remove_by_identity_and_key(
        &mut self,
        id: &str,
        from_entry: &str,
        target_trade_key: Option<u64>,
    ) -> Option<PendingExit> {
        let position = self.exits.iter().position(|pending_exit| {
            pending_exit.id == id
                && pending_exit.from_entry == from_entry
                && pending_exit.target_trade_key == target_trade_key
        })?;
        Some(self.exits.remove(position))
    }

    #[allow(dead_code)]
    pub(super) fn find_deferred_relative_by_identity(
        &self,
        id: &str,
        from_entry: &str,
    ) -> Option<&DeferredRelativeExit> {
        self.deferred_relative_exits
            .iter()
            .find(|pending_exit| pending_exit.id == id && pending_exit.from_entry == from_entry)
    }

    pub(super) fn all_entry_deferred_relative_exits(&self) -> Vec<DeferredRelativeExit> {
        self.deferred_relative_exits
            .iter()
            .filter(|pending_exit| pending_exit.from_entry.is_empty())
            .cloned()
            .collect()
    }

    // Preserve placement priority and the original requested quantity.
    // A cancellation or size reduction makes room for earlier capped orders.
    pub(super) fn distribute_available(
        &mut self,
        entry: &str,
        size: f64,
        rules: crate::QuantityRules,
    ) {
        let mut available = rules.remaining(size, self.total_reserved_for_entry(entry, None));
        for exit in &mut self.exits {
            if available <= 0.0 {
                break;
            }
            if exit.from_entry != entry || exit.target_trade_key.is_some() {
                continue;
            }
            let current = exit.reserved_quantity;
            let next = match exit.quantity {
                PendingExitQuantity::Full => current + available,
                PendingExitQuantity::FullLot { slice, .. } => slice.qty.min(current + available),
                PendingExitQuantity::Fixed(qty) => rules.reduction(qty, current + available),
                PendingExitQuantity::PerTrade { ref sizes, .. } => rules.reduction(
                    sizes.iter().map(|slice| slice.qty).sum(),
                    current + available,
                ),
            };
            if next > current {
                exit.reserved_quantity = next;
                available -= next - current;
            }
        }
    }

    #[allow(dead_code)]
    pub(super) fn total_reserved_for_entry(
        &self,
        entry_id: &str,
        released_identity: Option<(&str, &str)>,
    ) -> f64 {
        self.exits
            .iter()
            .filter(|pending_exit| pending_exit.from_entry == entry_id)
            .filter(|pending_exit| {
                released_identity.is_none_or(|(id, from_entry)| {
                    pending_exit.id != id || pending_exit.from_entry != from_entry
                })
            })
            .map(|pending_exit| pending_exit.reserved_quantity)
            .filter(|reserved_quantity| reserved_quantity.is_finite() && *reserved_quantity > 0.0)
            .sum()
    }

    #[allow(dead_code)]
    pub(super) fn available_unreserved_quantity(
        &self,
        position_size: f64,
        entry_id: &str,
        released_identity: Option<(&str, &str)>,
    ) -> f64 {
        if !position_size.is_finite() || position_size <= 0.0 {
            return 0.0;
        }
        (position_size - self.total_reserved_for_entry(entry_id, released_identity)).max(0.0)
    }

    pub(super) fn replace_all(&mut self, pending_exit: PendingExit) {
        self.exits.clear();
        self.exits.push(pending_exit);
    }

    pub(super) fn replace_for_entry(&mut self, pending_exit: PendingExit) {
        self.exits
            .retain(|existing| existing.from_entry != pending_exit.from_entry);
        self.exits.push(pending_exit);
    }

    pub(super) fn replace_all_many(&mut self, pending_exits: Vec<PendingExit>) {
        self.exits = pending_exits;
    }

    pub(super) fn replace_or_append(&mut self, pending_exit: PendingExit) {
        if let Some(existing) = self.exits.iter_mut().find(|existing| {
            existing.id == pending_exit.id
                && existing.from_entry == pending_exit.from_entry
                && existing.target_trade_key == pending_exit.target_trade_key
        }) {
            *existing = pending_exit;
            return;
        }
        self.exits.push(pending_exit);
    }

    #[allow(dead_code)]
    pub(super) fn replace_or_append_deferred_relative(
        &mut self,
        pending_exit: DeferredRelativeExit,
    ) {
        if let Some(existing) = self.deferred_relative_exits.iter_mut().find(|existing| {
            existing.id == pending_exit.id && existing.from_entry == pending_exit.from_entry
        }) {
            *existing = pending_exit;
            return;
        }
        self.deferred_relative_exits.push(pending_exit);
    }

    pub(super) fn replace_all_entry_deferred_relative(
        &mut self,
        pending_exit: DeferredRelativeExit,
    ) {
        self.deferred_relative_exits
            .retain(|existing| !existing.from_entry.is_empty());
        self.deferred_relative_exits.push(pending_exit);
    }

    pub(super) fn has_per_entry_exit(&self, id: &str, entry: &str) -> bool {
        self.deferred_relative_exits.iter().any(|exit| {
            exit.id == id
                && exit.from_entry == entry
                && matches!(exit.trigger, DeferredRelativeExitTrigger::PerEntry(_))
        })
    }

    pub(super) fn take_deferred_relative_for_entry(
        &mut self,
        entry_id: &str,
    ) -> Vec<DeferredRelativeExit> {
        let mut matching = Vec::new();
        let mut retained = Vec::new();
        for pending_exit in self.deferred_relative_exits.drain(..) {
            if pending_exit.from_entry == entry_id {
                if matches!(
                    pending_exit.trigger,
                    DeferredRelativeExitTrigger::PerEntry(_)
                ) {
                    retained.push(pending_exit.clone());
                }
                matching.push(pending_exit);
            } else {
                retained.push(pending_exit);
            }
        }
        self.deferred_relative_exits = retained;
        matching
    }

    #[allow(dead_code)]
    pub(super) fn remove_identities(&mut self, identities: &[(String, String, Option<u64>)]) {
        self.exits.retain(|pending_exit| {
            !identities.iter().any(|(id, from_entry, target_trade_key)| {
                pending_exit.id == *id
                    && pending_exit.from_entry == *from_entry
                    && pending_exit.target_trade_key == *target_trade_key
            })
        });
    }

    pub(super) fn cancel_id(&mut self, id: &str) {
        self.exits.retain(|pending_exit| pending_exit.id != id);
        self.deferred_relative_exits
            .retain(|pending_exit| pending_exit.id != id);
    }

    pub(super) fn remove_exit_targets(&mut self, id: &str, from_entry: &str) {
        let keep =
            |name: &str, entry: &str| name != id || (!from_entry.is_empty() && entry != from_entry);
        self.exits.retain(|exit| keep(&exit.id, &exit.from_entry));
        self.deferred_relative_exits
            .retain(|exit| keep(&exit.id, &exit.from_entry));
    }

    pub(super) fn clear_all(&mut self) {
        self.exits.clear();
        self.deferred_relative_exits.clear();
    }

    // A forced reduction can span multiple trades or only part of one.
    // Keep the trigger and trailing state, but never reserve more than the
    // surviving target. A deferred exit has no reservation until activation.
    pub(super) fn reconcile_margin_targets(
        &mut self,
        available: impl Fn(&str, Option<u64>) -> f64,
    ) {
        self.exits.retain_mut(|exit| {
            let size = available(&exit.from_entry, exit.target_trade_key);
            exit.reserved_quantity = exit.reserved_quantity.min(size);
            size > 0.0
        });
        self.deferred_relative_exits
            .retain(|exit| available(&exit.from_entry, None) > 0.0);
    }

    pub(super) fn retain_for_pending_entries(
        &mut self,
        pending_ids: &std::collections::HashSet<String>,
    ) {
        self.exits
            .retain(|exit| pending_ids.contains(&exit.from_entry));
        self.deferred_relative_exits
            .retain(|exit| pending_ids.contains(&exit.from_entry));
    }

    pub(super) fn clear_for_entry(&mut self, entry_id: &str) {
        self.exits
            .retain(|pending_exit| pending_exit.from_entry != entry_id);
        self.deferred_relative_exits
            .retain(|pending_exit| pending_exit.from_entry != entry_id);
    }

    pub(super) fn drop_for_closed_trade_keys(&mut self, closed_keys: &[u64]) {
        if closed_keys.is_empty() {
            return;
        }
        self.exits.retain(|pending_exit| {
            pending_exit
                .target_trade_key
                .is_none_or(|key| !closed_keys.contains(&key))
        });
    }
}
