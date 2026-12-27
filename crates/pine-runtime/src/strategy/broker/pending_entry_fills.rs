use super::{
    BrokerState,
    candidates::{BrokerCandidate, BrokerCandidateEvent},
    fill_apply::NettingOrigin,
    pending_entries::{PendingEntry, PendingEntryDirection, PendingEntryKind},
    pending_exits::{PendingExitQuantity, PendingExitTrigger, PendingTrailingState},
    types::{EntryFill, EntryPyramidingMode, InternalOrderKey, OcaMember, OcaPeerEffects},
};
use crate::runtime::strategy_path::{HistoricalPathKind, MagnifierHostGap, PathLeg};
use std::collections::{HashMap, HashSet};

struct TriggeredReversalStop {
    trade_key: u64,
    id: String,
    qty: f64,
    metadata: super::StrategyOrderMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EntryPathTick {
    pub bar_index: usize,
    pub time: i64,
    pub leg: PathLeg,
    pub path_kind: HistoricalPathKind,
    pub mark: f64,
    pub long_blocked_at_path_start: bool,
    pub short_blocked_at_path_start: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PathEventOutcome {
    Filled { mark: f64, fill_price: f64 },
    Activated { mark: f64 },
    Ignored { mark: f64 },
}

impl PathEventOutcome {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn is_fill(self) -> bool {
        matches!(self, Self::Filled { .. })
    }

    pub(crate) fn mark(self) -> f64 {
        match self {
            Self::Filled { mark, .. } | Self::Activated { mark } | Self::Ignored { mark } => mark,
        }
    }
}

impl BrokerState {
    pub(crate) fn fill_same_bar_close_exits(&mut self, bar_index: usize, time: i64, close: f64) {
        while let Some(candidate) = self
            .collect_same_bar_close_exit_candidates(bar_index, close, self.event_generation)
            .into_iter()
            .next()
        {
            let tick = EntryPathTick {
                bar_index,
                time,
                leg: PathLeg::point(close),
                path_kind: HistoricalPathKind::OpenHighLowClose,
                mark: close,
                long_blocked_at_path_start: false,
                short_blocked_at_path_start: false,
            };
            if !self.apply_exit_path_candidate(&candidate, tick).is_fill() {
                break;
            }
        }
    }

    pub(super) fn take_next_realtime_event(
        &mut self,
        tick: EntryPathTick,
    ) -> Option<PathEventOutcome> {
        let winner = self
            .collect_observed_price_candidates(
                tick.bar_index,
                tick.mark,
                self.event_generation,
                true,
            )
            .into_iter()
            .find(|candidate| candidate.observed_generation == self.event_generation)?;
        Some(self.apply_entry_path_candidate(&winner, tick))
    }

    pub(crate) fn next_order_sequence(&self) -> u64 {
        self.order_book.next_order_sequence()
    }

    pub(crate) fn take_next_gap_event(
        &mut self,
        tick: EntryPathTick,
        gap: MagnifierHostGap,
    ) -> Option<PathEventOutcome> {
        self.take_gap_event_before(tick, gap, self.next_order_sequence())
            .map(|(event, _)| event)
    }

    pub(crate) fn take_gap_event_before(
        &mut self,
        tick: EntryPathTick,
        gap: MagnifierHostGap,
        cutoff: u64,
    ) -> Option<(PathEventOutcome, bool)> {
        let winner = self
            .collect_gap_candidates(tick.bar_index, gap, self.event_generation)
            .into_iter()
            .filter(|candidate| {
                // Binding a previously submitted bracket to a new lot
                // allocates a fresh queue slot. It can still fill at this
                // open, unlike an order placed by a fill recalculation.
                candidate.eligible_at_mark(tick.mark, cutoff)
                    || self.order_book.exits().iter().any(|exit| {
                        exit.key == candidate.stable_order_key
                            && exit.last_update_bar_index < tick.bar_index
                            && matches!(exit.quantity, PendingExitQuantity::FullLot { .. })
                    })
            })
            .find(|candidate| candidate.observed_generation == self.event_generation)?;
        // A zero-offset stop already at the previous close can fill before
        // the opening market batch. A trail newly activated or ratcheted
        // at this open has already consumed the opening observation.
        let reached_prior_stop = if self.position_size > 0.0 {
            gap.next_open <= gap.previous_close
        } else {
            gap.next_open >= gap.previous_close
        };
        let carried_trail = winner.event_kind == BrokerCandidateEvent::ExitFill
            && reached_prior_stop
            && self.order_book.exits().iter().any(|exit| {
                let PendingExitTrigger::Trailing(trail) = &exit.trigger else {
                    return false;
                };
                exit.key == winner.stable_order_key
                    && exit.last_update_bar_index < tick.bar_index
                    && trail.spec.offset_price_distance == 0.0
                    && trail.state
                        == PendingTrailingState::Active {
                            stop_price: gap.previous_close,
                        }
            });
        Some((
            self.apply_entry_path_candidate(&winner, tick),
            carried_trail,
        ))
    }

    pub(crate) fn take_next_entry_path_event(
        &mut self,
        tick: EntryPathTick,
    ) -> Option<PathEventOutcome> {
        self.take_path_event_before(tick, self.next_order_sequence(), &(0..0))
    }

    pub(crate) fn take_path_event_before(
        &mut self,
        tick: EntryPathTick,
        cutoff: u64,
        deferred_exits: &std::ops::Range<u64>,
    ) -> Option<PathEventOutcome> {
        let winner = self
            .collect_path_leg_candidates_from(tick.bar_index, tick.leg, tick.path_kind, tick.mark)
            .into_iter()
            .filter(|candidate| candidate.eligible_at_mark(tick.mark, cutoff))
            .filter(|candidate| {
                candidate.event_kind != BrokerCandidateEvent::ExitFill
                    || !deferred_exits.contains(&candidate.creation_sequence)
            })
            .find(|candidate| {
                matches!(
                    candidate.event_kind,
                    BrokerCandidateEvent::EntryOrOrderFill
                        | BrokerCandidateEvent::StopLimitActivation
                        | BrokerCandidateEvent::ExitFill
                        | BrokerCandidateEvent::TrailingActivation
                        | BrokerCandidateEvent::TrailingRatchet
                        | BrokerCandidateEvent::MarginCall
                ) && candidate.observed_generation == self.event_generation
                    && tick
                        .leg
                        .contains_unconsumed(tick.mark, candidate.crossing_price)
            })?;
        Some(self.apply_entry_path_candidate(&winner, tick))
    }

    fn apply_entry_path_candidate(
        &mut self,
        candidate: &BrokerCandidate,
        tick: EntryPathTick,
    ) -> PathEventOutcome {
        match candidate.event_kind {
            BrokerCandidateEvent::StopLimitActivation => {
                self.activate_stop_limit_by_key(candidate.stable_order_key, tick.bar_index);
                self.bump_event_generation();
                PathEventOutcome::Activated {
                    mark: candidate.crossing_price,
                }
            }
            BrokerCandidateEvent::TrailingActivation | BrokerCandidateEvent::TrailingRatchet => {
                self.apply_trailing_path_update(
                    candidate.stable_order_key,
                    candidate.crossing_price,
                );
                self.bump_event_generation();
                PathEventOutcome::Activated {
                    mark: candidate.crossing_price,
                }
            }
            BrokerCandidateEvent::ExitFill => self.apply_exit_path_candidate(candidate, tick),
            BrokerCandidateEvent::MarginCall => self.apply_margin_path_candidate(candidate, tick),
            BrokerCandidateEvent::EntryOrOrderFill => {
                let Some(pending) = self
                    .order_book
                    .entries_mut()
                    .remove_by_key(candidate.stable_order_key)
                else {
                    return PathEventOutcome::Ignored {
                        mark: candidate.crossing_price,
                    };
                };
                let blocked = pending.enforce_pyramiding
                    && match pending.direction {
                        PendingEntryDirection::Long => {
                            tick.long_blocked_at_path_start && self.position_size >= 0.0
                        }
                        PendingEntryDirection::Short => {
                            tick.short_blocked_at_path_start && self.position_size <= 0.0
                        }
                    };
                if blocked {
                    self.bump_event_generation();
                    return PathEventOutcome::Ignored {
                        mark: candidate.crossing_price,
                    };
                }
                let before = self.public_fill_event_count();
                // When both stops trigger on one observation, a winning
                // entry must not cancel the already-triggered exit.
                let stop = if pending.stop_cover > 0.0 {
                    self.triggered_reversal_stop(
                        &pending,
                        None,
                        tick.bar_index,
                        candidate.fill_price_or_mark,
                    )
                } else {
                    None
                };
                let _ = self.fill_pending_generic_or_entry(
                    pending,
                    tick.bar_index,
                    tick.time,
                    candidate.fill_price_or_mark,
                );
                if let Some(stop) = stop
                    && self.trade_ledger.open_by_key(stop.trade_key).is_none()
                {
                    self.apply_generic_market_order_netting(
                        stop.id,
                        stop.qty,
                        tick.bar_index,
                        tick.time,
                        candidate.fill_price_or_mark,
                        stop.metadata,
                        true,
                    );
                }
                self.bump_event_generation();
                if self.public_fill_event_count() > before {
                    PathEventOutcome::Filled {
                        mark: candidate.crossing_price,
                        fill_price: candidate.fill_price_or_mark,
                    }
                } else {
                    PathEventOutcome::Ignored {
                        mark: candidate.crossing_price,
                    }
                }
            }
            _ => PathEventOutcome::Ignored {
                mark: candidate.crossing_price,
            },
        }
    }

    // The placement mark may already satisfy a newly submitted trail.
    // Arm it at that mark without consuming a fill on the same observation.
    pub(crate) fn arm_new_trails_at_close(&mut self, bar_index: usize, close: f64) {
        let direction = if self.position_size > 0.0 {
            super::ledger::TradeDirection::Long
        } else if self.position_size < 0.0 {
            super::ledger::TradeDirection::Short
        } else {
            return;
        };
        for pending in self.order_book.exits_mut().iter_mut() {
            if pending.last_update_bar_index == bar_index
                && let PendingExitTrigger::Trailing(trail) = &mut pending.trigger
                && trail.state == PendingTrailingState::Inactive
                && let super::pending_exits::PendingTrailingUpdate::Persist(next) =
                    trail.evaluate_update_for(direction, close, close)
            {
                *trail = next;
            }
        }
    }

    fn apply_trailing_path_update(&mut self, key: InternalOrderKey, mark: f64) {
        let offset = {
            let Some(pending) = self
                .order_book
                .exits()
                .iter()
                .find(|pending| pending.key == key)
            else {
                return;
            };
            let PendingExitTrigger::Trailing(trailing) = &pending.trigger else {
                return;
            };
            trailing.spec.offset_price_distance
        };
        let stop_price = if self.position_size < 0.0 {
            mark + offset
        } else {
            mark - offset
        };
        let Some(pending) = self.order_book.exits_mut().find_mut_by_key(key) else {
            return;
        };
        let PendingExitTrigger::Trailing(trailing) = &mut pending.trigger else {
            return;
        };
        trailing.state = PendingTrailingState::Active { stop_price };
    }

    fn apply_exit_path_candidate(
        &mut self,
        candidate: &BrokerCandidate,
        tick: EntryPathTick,
    ) -> PathEventOutcome {
        let eligible = self
            .order_book
            .exits()
            .iter()
            .find(|pending| pending.key == candidate.stable_order_key)
            .is_some_and(|pending| self.pending_exit_has_position(pending));
        if !eligible {
            return PathEventOutcome::Ignored {
                mark: candidate.crossing_price,
            };
        }
        let Some(mut pending) = self
            .order_book
            .exits_mut()
            .remove_by_key(candidate.stable_order_key)
        else {
            return PathEventOutcome::Ignored {
                mark: candidate.crossing_price,
            };
        };
        let prior = self.position_size;
        let filled_qty = pending.reserved_quantity.min(self.position_size.abs());
        let before = self.public_fill_event_count();
        self.fill_pending_exit(
            &mut pending,
            tick.bar_index,
            tick.time,
            candidate.fill_price_or_mark,
        );
        let grouped = self.order_book.apply_oca_after_exit_fill(
            &pending.id,
            &pending.from_entry,
            pending.target_trade_key,
            filled_qty,
        );
        let ids = self.order_book.entries_mut().release_stop_cover(
            prior,
            (prior - self.position_size).abs().min(filled_qty),
            self.quantity_rules,
        );
        for id in &ids {
            self.redistribute_exit_quantity(id);
        }
        if self.position_size == 0.0 {
            // Stop cover only identifies orders whose size changed. Other
            // working entries can also own exits across a return to flat.
            self.order_book.retain_exits_for_pending_entries(None, &[]);
        } else if self.close_entries_rule == pine_ir::StrategyCloseEntriesRule::Any
            && !self.has_open_position_for_entry(&pending.from_entry)
        {
            self.order_book
                .exits_mut()
                .clear_for_entry(&pending.from_entry);
        } else if !grouped && self.pyramiding_limit > 1 && pending.park_for_later_entries() {
            self.order_book.replace_or_append_exit(pending);
        }
        self.debug_assert_ledger_aggregates();
        self.bump_event_generation();
        if self.public_fill_event_count() > before {
            PathEventOutcome::Filled {
                mark: candidate.crossing_price,
                fill_price: candidate.fill_price_or_mark,
            }
        } else {
            PathEventOutcome::Ignored {
                mark: candidate.crossing_price,
            }
        }
    }

    fn apply_margin_path_candidate(
        &mut self,
        candidate: &BrokerCandidate,
        tick: EntryPathTick,
    ) -> PathEventOutcome {
        let before = self.public_fill_event_count();
        let mark = candidate.fill_price_or_mark;
        if self.position_size > 0.0 {
            self.evaluate_margin_call_long(tick.bar_index, tick.time, mark);
        } else if self.position_size < 0.0 {
            self.evaluate_margin_call_short(tick.bar_index, tick.time, mark);
        }
        self.debug_assert_ledger_aggregates();
        self.bump_event_generation();
        if self.public_fill_event_count() > before {
            PathEventOutcome::Filled {
                mark: candidate.crossing_price,
                fill_price: mark,
            }
        } else {
            PathEventOutcome::Ignored {
                mark: candidate.crossing_price,
            }
        }
    }

    fn activate_stop_limit_by_key(&mut self, key: InternalOrderKey, bar_index: usize) {
        let Some(pending) = self.order_book.entries_mut().find_mut_by_key(key) else {
            return;
        };
        let PendingEntryKind::StopLimit {
            activated_bar_index,
            ..
        } = &mut pending.kind
        else {
            return;
        };
        if activated_bar_index.is_none() {
            *activated_bar_index = Some(bar_index);
        }
    }

    pub(crate) fn fill_pending_market_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        fill_price: f64,
    ) {
        self.fill_market_batch(bar_index, time, fill_price, false);
    }

    pub(crate) fn has_same_bar_market_reversal(&self, bar_index: usize) -> bool {
        self.order_book.entries().iter().any(|p| {
            p.enforce_pyramiding
                && p.kind == PendingEntryKind::Market
                && p.created_bar_index == bar_index
                && match p.direction {
                    PendingEntryDirection::Long => self.position_size < 0.0,
                    PendingEntryDirection::Short => self.position_size > 0.0,
                }
        })
    }

    pub(crate) fn fill_same_bar_market_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        fill_price: f64,
    ) {
        self.fill_market_batch(bar_index, time, fill_price, true);
    }

    fn fill_market_batch(&mut self, bar_index: usize, time: i64, fill_price: f64, same_bar: bool) {
        let first_key = self.trade_ledger.next_trade_key();
        let mut triggered = Vec::new();
        loop {
            let book = self.order_book.entries_mut();
            let pending = if same_bar {
                book.take_first_same_bar_market(bar_index)
            } else {
                book.take_first_eligible_market_long(bar_index)
            };
            let Some(pending) = pending else { break };
            // Simultaneous fills are scoped to this observation, never just
            // the bar timestamp. A later recalculation starts another batch.
            if self.trade_ledger.next_trade_key() > first_key {
                self.market_match = Some(super::closed_trades::MarketMatch {
                    first_key,
                    id: pending.id.clone(),
                    metadata: pending.metadata.clone(),
                });
            }
            let stop =
                self.triggered_reversal_stop(&pending, Some(first_key), bar_index, fill_price);
            self.fill_one_pending_market_entry(pending, bar_index, time, fill_price, same_bar);
            if let Some(order) = stop
                && self.trade_ledger.open_by_key(order.trade_key).is_none()
            {
                triggered.push(order);
            }
            self.market_match = None;
        }

        // A stop already crossed at this opening observation survives
        // the reversal. Net it after market entries on the same tick.
        for TriggeredReversalStop {
            id, qty, metadata, ..
        } in triggered
        {
            self.market_match = Some(super::closed_trades::MarketMatch {
                first_key,
                id: id.clone(),
                metadata: metadata.clone(),
            });
            self.apply_generic_market_order_netting(
                id, qty, bar_index, time, fill_price, metadata, true,
            );
            self.market_match = None;
        }
    }

    fn triggered_reversal_stop(
        &self,
        pending: &PendingEntry,
        market_batch: Option<u64>,
        bar_index: usize,
        mark: f64,
    ) -> Option<TriggeredReversalStop> {
        if !pending.enforce_pyramiding || self.trade_ledger.open_count() == 0 {
            return None;
        }
        // A market batch only carries a full exit on a paired entry.
        // A triggered stop order can carry a partial reservation too.
        let trade = self.trade_ledger.open_at(0)?;
        if pending.trade_direction() == trade.direction || pending.id == trade.id {
            return None;
        }
        if market_batch.is_some_and(|first_key| trade.key < first_key)
            && !self.order_book.entries().iter().any(|p| {
                p.enforce_pyramiding
                    && p.kind == PendingEntryKind::Market
                    && p.id == trade.id
                    && p.created_bar_index == pending.created_bar_index
            })
        {
            return None;
        }
        let exit = self.order_book.exits().iter().find(|x| {
            if x.from_entry != trade.id
                || x.target_trade_key.is_some_and(|key| key != trade.key)
                || x.last_update_bar_index >= bar_index
                || x.reserved_quantity <= 0.0
                || (market_batch.is_some() && x.reserved_quantity < trade.quantity)
            {
                return false;
            }
            let stop = match x.trigger {
                PendingExitTrigger::Stop(p) | PendingExitTrigger::Bracket { downside: p, .. } => p,
                _ => return false,
            };
            if self.position_size > 0.0 {
                mark <= stop
            } else {
                mark >= stop
            }
        })?;
        let metadata = super::StrategyOrderMetadata {
            comment: exit
                .metadata
                .comment_loss
                .clone()
                .or_else(|| exit.metadata.comment.clone()),
            alert_message: exit
                .metadata
                .alert_loss
                .clone()
                .or_else(|| exit.metadata.alert_message.clone()),
            disable_alert: exit.metadata.disable_alert,
        };
        Some(TriggeredReversalStop {
            trade_key: trade.key,
            id: exit.id.clone(),
            qty: -trade
                .direction
                .signed_quantity(exit.reserved_quantity.min(trade.quantity)),
            metadata,
        })
    }

    pub(crate) fn fill_same_bar_limit_entries(&mut self, bar_index: usize, time: i64, close: f64) {
        let entries = self.order_book.entries_mut().take_same_bar_eligible_limits(
            bar_index,
            close,
            self.limit_verification_price_offset,
        );
        self.fill_taken_generic_or_entries(entries, bar_index, time, |_| Some(close));
    }

    fn fill_one_pending_market_entry(
        &mut self,
        mut pending_entry: super::pending_entries::PendingEntry,
        bar_index: usize,
        time: i64,
        fill_price: f64,
        same_bar: bool,
    ) {
        if same_bar && let Some(percent) = pending_entry.same_bar_percent_of_equity {
            let execution_price = match pending_entry.direction {
                PendingEntryDirection::Long => self.long_entry_fill_price(fill_price),
                PendingEntryDirection::Short => self.short_entry_fill_price(fill_price),
            };
            let equity = self.equity_value(fill_price);
            if !equity.is_finite()
                || !execution_price.is_finite()
                || equity <= 0.0
                || execution_price <= 0.0
            {
                return;
            }
            pending_entry.quantity = super::super::percent_of_equity_order_qty(
                equity,
                percent,
                self.contract_value(execution_price),
                self.commission,
                self.quantity_rules,
            );
        }
        if !pending_entry.enforce_pyramiding {
            let signed_quantity = match pending_entry.direction {
                PendingEntryDirection::Long => pending_entry.quantity,
                PendingEntryDirection::Short => -pending_entry.quantity,
            };
            let filled_key = pending_entry.key;
            let filled_qty = pending_entry.quantity;
            if self.apply_generic_market_order_netting(
                pending_entry.id,
                signed_quantity,
                bar_index,
                time,
                fill_price,
                pending_entry.metadata,
                true,
            ) {
                self.order_book.apply_oca_after_fill(filled_key, filled_qty);
            }
            return;
        }
        if pending_entry.direction == PendingEntryDirection::Short {
            let filled_key = pending_entry.key;
            let oca_group = self
                .order_book
                .oca_group(&OcaMember::Order(filled_key))
                .cloned();
            let filled_qty = pending_entry.quantity;
            let transaction_qty = if filled_qty == 0.0 {
                self.position_size.abs()
            } else {
                filled_qty
            };
            let entry_id = pending_entry.id;
            let filled = self.entry_short_internal(
                EntryFill {
                    id: entry_id.clone(),
                    bar_index,
                    time,
                    price: fill_price,
                    apply_slippage: true,
                    qty: filled_qty,
                    metadata: pending_entry.metadata,
                },
                EntryPyramidingMode::EnforceLimit,
            );
            if filled {
                if let Some(group) = oca_group {
                    self.order_book
                        .assign_oca(OcaMember::Order(filled_key), group);
                }
                self.order_book
                    .apply_oca_after_fill(filled_key, transaction_qty);
                self.resolve_deferred_relative_exits_for_entry(&entry_id, bar_index);
                self.expand_entry_exits(&entry_id, None);
            } else {
                self.order_book.exits_mut().clear_for_entry(&entry_id);
            }
            return;
        }

        let filled_key = pending_entry.key;
        let filled_qty = pending_entry.quantity;
        let transaction_qty = if filled_qty == 0.0 {
            self.position_size.abs()
        } else {
            filled_qty
        };
        let oca_group = self
            .order_book
            .oca_group(&OcaMember::Order(filled_key))
            .cloned();
        let entry_id = pending_entry.id;
        let filled = self.entry_long_internal(
            EntryFill {
                id: entry_id.clone(),
                bar_index,
                time,
                price: fill_price,
                apply_slippage: true,
                qty: filled_qty,
                metadata: pending_entry.metadata,
            },
            EntryPyramidingMode::EnforceLimit,
        );
        if filled {
            if let Some(group) = oca_group {
                self.order_book
                    .assign_oca(OcaMember::Order(filled_key), group);
            }
            self.order_book
                .apply_oca_after_fill(filled_key, transaction_qty);
            self.resolve_deferred_relative_exits_for_entry(&entry_id, bar_index);
            self.expand_entry_exits(&entry_id, None);
        } else {
            self.order_book.exits_mut().clear_for_entry(&entry_id);
        }
    }

    pub(crate) fn fill_pending_limit_long_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        low: f64,
    ) {
        if self.same_side_long_entry_blocked()
            && !self
                .order_book
                .entries()
                .has_limit_long_bypassing_pyramiding()
        {
            if self
                .order_book
                .entries()
                .has_price_based_long_bypassing_pyramiding()
            {
                return;
            }
            self.order_book
                .entries_mut()
                .clear_direction(PendingEntryDirection::Long);
            return;
        }
        let pending_entries = self.order_book.entries_mut().take_all_eligible_limit_long(
            bar_index,
            low,
            self.limit_verification_price_offset,
        );
        if pending_entries.is_empty() {
            return;
        }

        self.fill_taken_generic_or_entries(pending_entries, bar_index, time, |pending_entry| {
            match pending_entry.kind {
                PendingEntryKind::Limit { price } => Some(price),
                _ => None,
            }
        });
    }

    pub(crate) fn fill_pending_stop_long_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        high: f64,
    ) {
        if self.same_side_long_entry_blocked()
            && !self
                .order_book
                .entries()
                .has_stop_long_bypassing_pyramiding()
        {
            if self
                .order_book
                .entries()
                .has_price_based_long_bypassing_pyramiding()
            {
                return;
            }
            self.order_book
                .entries_mut()
                .clear_direction(PendingEntryDirection::Long);
            return;
        }
        let pending_entries = self
            .order_book
            .entries_mut()
            .take_all_eligible_stop_long(bar_index, high);
        if pending_entries.is_empty() {
            return;
        }

        self.fill_taken_generic_or_entries(pending_entries, bar_index, time, |pending_entry| {
            match pending_entry.kind {
                PendingEntryKind::Stop { price } => Some(price),
                _ => None,
            }
        });
    }

    pub(crate) fn fill_pending_stop_limit_long_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        high: f64,
        low: f64,
    ) {
        if self.same_side_long_entry_blocked()
            && !self
                .order_book
                .entries()
                .has_stop_limit_long_bypassing_pyramiding()
        {
            if self
                .order_book
                .entries()
                .has_price_based_long_bypassing_pyramiding()
            {
                return;
            }
            self.order_book
                .entries_mut()
                .clear_direction(PendingEntryDirection::Long);
            return;
        }
        self.order_book
            .entries_mut()
            .activate_stop_limit_long_entries(bar_index, high);
        let pending_entries = self
            .order_book
            .entries_mut()
            .take_all_eligible_stop_limit_long(
                bar_index,
                low,
                self.limit_verification_price_offset,
            );
        if pending_entries.is_empty() {
            return;
        }

        self.fill_taken_generic_or_entries(pending_entries, bar_index, time, |pending_entry| {
            match pending_entry.kind {
                PendingEntryKind::StopLimit { limit_price, .. } => Some(limit_price),
                _ => None,
            }
        });
    }

    pub(crate) fn fill_pending_limit_short_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        high: f64,
    ) {
        if self.same_side_short_entry_blocked()
            && !self
                .order_book
                .entries()
                .has_limit_short_bypassing_pyramiding()
        {
            if self
                .order_book
                .entries()
                .has_price_based_short_bypassing_pyramiding()
            {
                return;
            }
            self.order_book
                .entries_mut()
                .clear_direction(PendingEntryDirection::Short);
            return;
        }
        let pending_entries = self.order_book.entries_mut().take_all_eligible_limit_short(
            bar_index,
            high,
            self.limit_verification_price_offset,
        );
        if pending_entries.is_empty() {
            return;
        }

        self.fill_taken_generic_or_entries(pending_entries, bar_index, time, |pending_entry| {
            match pending_entry.kind {
                PendingEntryKind::Limit { price } => Some(price),
                _ => None,
            }
        });
    }

    fn fill_taken_generic_or_entries(
        &mut self,
        pending_entries: Vec<PendingEntry>,
        bar_index: usize,
        time: i64,
        mut fill_price: impl FnMut(&PendingEntry) -> Option<f64>,
    ) {
        let mut cancelled = HashSet::new();
        let mut reduce_by: HashMap<InternalOrderKey, f64> = HashMap::new();
        let mut remaining_qty: HashMap<InternalOrderKey, f64> = HashMap::new();
        for mut pending_entry in pending_entries {
            if cancelled.contains(&pending_entry.key) {
                continue;
            }
            if let Some(&qty) = remaining_qty.get(&pending_entry.key) {
                pending_entry.quantity = qty;
            } else if let Some(&sub) = reduce_by.get(&pending_entry.key) {
                pending_entry.quantity = (pending_entry.quantity - sub).max(0.0);
            }
            if pending_entry.quantity <= 0.0
                && (!pending_entry.enforce_pyramiding
                    || remaining_qty.contains_key(&pending_entry.key)
                    || reduce_by.contains_key(&pending_entry.key))
            {
                self.order_book.clear_oca_order(pending_entry.key);
                continue;
            }
            let Some(price) = fill_price(&pending_entry) else {
                continue;
            };
            let filled_qty = if pending_entry.enforce_pyramiding && pending_entry.quantity == 0.0 {
                self.position_size.abs()
            } else {
                pending_entry.quantity
            };
            let effects = self.fill_pending_generic_or_entry(pending_entry, bar_index, time, price);
            cancelled.extend(effects.cancelled);
            for (key, remaining) in effects.reduced {
                remaining_qty.insert(key, remaining);
                if remaining <= 0.0 {
                    cancelled.insert(key);
                }
            }
            for key in effects.reduce_taken {
                *reduce_by.entry(key).or_insert(0.0) += filled_qty;
            }
        }
    }

    fn fill_pending_generic_or_entry(
        &mut self,
        pending_entry: PendingEntry,
        bar_index: usize,
        time: i64,
        price: f64,
    ) -> OcaPeerEffects {
        let apply_slippage = matches!(
            pending_entry.kind,
            PendingEntryKind::Market | PendingEntryKind::Stop { .. }
        );
        let price = if matches!(pending_entry.kind, PendingEntryKind::StopLimit { .. }) {
            self.snap_fill_price(price)
        } else {
            price
        };
        if !pending_entry.enforce_pyramiding {
            let signed_quantity = match pending_entry.direction {
                PendingEntryDirection::Long => pending_entry.quantity,
                PendingEntryDirection::Short => -pending_entry.quantity,
            };
            let filled_key = pending_entry.key;
            let filled_qty = pending_entry.quantity;
            if self.apply_order_netting_with_exit_policy(
                pending_entry.id,
                signed_quantity,
                bar_index,
                time,
                price,
                pending_entry.metadata,
                apply_slippage,
                if pending_entry.kind == PendingEntryKind::Market {
                    NettingOrigin::MarketOrder
                } else {
                    NettingOrigin::PriceOrder
                },
            ) {
                return self.order_book.apply_oca_after_fill(filled_key, filled_qty);
            }
            return OcaPeerEffects::default();
        }

        let filled_key = pending_entry.key;
        let filled_qty = pending_entry.quantity;
        let transaction_qty = if filled_qty == 0.0 {
            self.position_size.abs()
        } else {
            filled_qty
        };
        let entry_id = pending_entry.id;
        let opposite = match pending_entry.direction {
            PendingEntryDirection::Long => self.position_size < 0.0,
            PendingEntryDirection::Short => self.position_size > 0.0,
        };
        let oca_group = self
            .order_book
            .oca_group(&OcaMember::Order(filled_key))
            .cloned();
        let pyramiding_mode = if opposite {
            EntryPyramidingMode::EnforceLimit
        } else {
            EntryPyramidingMode::SameTickPriceException
        };
        let fill = EntryFill {
            id: entry_id.clone(),
            bar_index,
            time,
            price,
            apply_slippage,
            qty: filled_qty,
            metadata: pending_entry.metadata,
        };
        let filled = if opposite && pending_entry.placed_flat && filled_qty > 0.0 {
            // A limit or stop submitted while flat contains no reversal quantity.
            // A different entry can fill first while this order is resting.
            self.apply_order_netting_with_exit_policy(
                fill.id,
                -self.position_size.signum() * filled_qty,
                bar_index,
                time,
                price,
                fill.metadata,
                apply_slippage,
                NettingOrigin::Entry,
            )
        } else {
            match pending_entry.direction {
                PendingEntryDirection::Long => self.entry_long_internal(fill, pyramiding_mode),
                PendingEntryDirection::Short => self.entry_short_internal(fill, pyramiding_mode),
            }
        };
        if filled {
            if let Some(group) = oca_group {
                self.order_book
                    .assign_oca(OcaMember::Order(filled_key), group);
            }
            let effects = self
                .order_book
                .apply_oca_after_fill(filled_key, transaction_qty);
            self.resolve_deferred_relative_exits_for_entry(&entry_id, bar_index);
            self.expand_entry_exits(
                &entry_id,
                (!matches!(pending_entry.kind, PendingEntryKind::Market))
                    .then_some((price, pending_entry.origin)),
            );
            effects
        } else {
            self.order_book.exits_mut().clear_for_entry(&entry_id);
            OcaPeerEffects::default()
        }
    }

    pub(crate) fn fill_pending_stop_short_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        low: f64,
    ) {
        if self.same_side_short_entry_blocked()
            && !self
                .order_book
                .entries()
                .has_stop_short_bypassing_pyramiding()
        {
            if self
                .order_book
                .entries()
                .has_price_based_short_bypassing_pyramiding()
            {
                return;
            }
            self.order_book
                .entries_mut()
                .clear_direction(PendingEntryDirection::Short);
            return;
        }
        let pending_entries = self
            .order_book
            .entries_mut()
            .take_all_eligible_stop_short(bar_index, low);
        if pending_entries.is_empty() {
            return;
        }

        self.fill_taken_generic_or_entries(pending_entries, bar_index, time, |pending_entry| {
            match pending_entry.kind {
                PendingEntryKind::Stop { price } => Some(price),
                _ => None,
            }
        });
    }

    pub(crate) fn fill_pending_stop_limit_short_entries(
        &mut self,
        bar_index: usize,
        time: i64,
        high: f64,
        low: f64,
    ) {
        if self.same_side_short_entry_blocked()
            && !self
                .order_book
                .entries()
                .has_stop_limit_short_bypassing_pyramiding()
        {
            if self
                .order_book
                .entries()
                .has_price_based_short_bypassing_pyramiding()
            {
                return;
            }
            self.order_book
                .entries_mut()
                .clear_direction(PendingEntryDirection::Short);
            return;
        }
        self.order_book
            .entries_mut()
            .activate_stop_limit_short_entries(bar_index, low);
        let pending_entries = self
            .order_book
            .entries_mut()
            .take_all_eligible_stop_limit_short(
                bar_index,
                high,
                self.limit_verification_price_offset,
            );
        if pending_entries.is_empty() {
            return;
        }

        self.fill_taken_generic_or_entries(pending_entries, bar_index, time, |pending_entry| {
            match pending_entry.kind {
                PendingEntryKind::StopLimit { limit_price, .. } => Some(limit_price),
                _ => None,
            }
        });
    }
}
