use super::{
    BrokerState, StrategyExitMetadata,
    ledger::TradeDirection,
    pending_exits::{
        DeferredRelativeExit, DeferredRelativeExitTrigger, ExitQuantityRequest, ExitSlice,
        PendingExit, PendingExitQuantity, PendingExitTrigger, PendingTrailingActivation,
        PendingTrailingExit, PendingTrailingSpec, PendingTrailingState,
    },
    types::{InternalOrderKey, OcaMember},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CombinedExitSpec {
    pub(crate) stop: Option<f64>,
    pub(crate) limit: Option<f64>,
    pub(crate) loss: Option<f64>,
    pub(crate) profit: Option<f64>,
    pub(crate) trail_price: Option<f64>,
    pub(crate) trail_points: Option<f64>,
    pub(crate) trail_offset: Option<f64>,
    pub(crate) mintick: f64,
    pub(crate) compare_relative: bool,
}

// The tolerance applies to the activation price measured in chart ticks.
// Preserve the order of the native grid operations. At the boundary, the
// same distance (e.g. 20.0001 ticks) rounds differently across entry prices.
fn zero_offset_activation_ticks(entry: f64, sign: f64, ticks: f64, mintick: f64) -> f64 {
    let entry_ticks = entry / mintick;
    let grid_entry = entry_ticks.round();
    if ticks < 0.0 || !entry_ticks.is_finite() || (entry_ticks - grid_entry).abs() > 1e-8 {
        return ticks;
    }
    let price = grid_entry * mintick + sign * (ticks * mintick);
    let level = price / mintick;
    if (level - level.round()).abs() <= 1e-4 {
        ticks.round()
    } else {
        ticks
    }
}

pub(super) enum CombinedExitTarget {
    Trade(u64),
    OrderLot(u64),
}

impl BrokerState {
    pub(crate) fn supports_per_entry_ticks(&self) -> bool {
        self.pyramiding_limit > 1 && self.current_exit_oca_name().is_none()
    }

    pub(crate) fn has_pending_generic_order(&self, entry: &str) -> bool {
        self.order_book
            .entries()
            .find_by_id(entry)
            .is_some_and(|order| !order.enforce_pyramiding)
    }

    pub(crate) fn place_combined_exit(
        &mut self,
        id: String,
        from_entry: String,
        spec: CombinedExitSpec,
        quantity: ExitQuantityRequest,
        bar_index: usize,
        metadata: StrategyExitMetadata,
    ) {
        if self
            .order_book
            .exits()
            .find_by_identity_and_key(&id, &from_entry, None)
            .is_some_and(|exit| exit.trigger == PendingExitTrigger::Inactive)
        {
            self.order_book
                .remove_exit_by_identity_and_key(&id, &from_entry, None);
        }
        let all = from_entry.is_empty();
        let order = !all && self.has_pending_generic_order(&from_entry);
        let per_entry = !all
            && !order
            && self.supports_per_entry_ticks()
            && spec.limit.is_none()
            && spec.stop.is_none()
            && spec.trail_offset.is_none()
            && (spec.profit.is_some() || spec.loss.is_some());
        if per_entry {
            if !self.has_exit_target(&from_entry) {
                return;
            }
            self.order_book
                .remove_exit_by_identity_and_key(&id, &from_entry, None);
        } else if self.order_book.exits().has_per_entry_exit(&id, &from_entry) {
            self.order_book.remove_exit_targets(&id, &from_entry);
        }
        let targets: Vec<_> = if (order || per_entry)
            && self.close_entries_rule == pine_ir::StrategyCloseEntriesRule::Fifo
        {
            self.trade_ledger
                .exit_lots
                .iter()
                .filter(|lot| lot.id == from_entry)
                .map(|lot| lot.key)
                .collect()
        } else {
            (0..self.trade_ledger.open_count())
                .filter_map(|i| self.trade_ledger.open_at(i))
                .filter(|trade| all || trade.id == from_entry)
                .map(|trade| trade.key)
                .collect()
        };
        // An order can add another lot under an already open ID. Arm both
        // the current lots and the as-yet unpriced fill of that order.
        let defer = all
            || per_entry
            || order
            || (targets.is_empty()
                && self
                    .order_book
                    .entries()
                    .quantity_for_id(&from_entry)
                    .is_some());
        for key in targets {
            let target = if order || per_entry {
                CombinedExitTarget::OrderLot(key)
            } else {
                CombinedExitTarget::Trade(key)
            };
            self.place_combined_exit_for_trade(
                id.clone(),
                target,
                spec,
                quantity,
                bar_index,
                metadata.clone(),
            );
        }
        if defer {
            self.order_book
                .exits_mut()
                .replace_or_append_deferred_relative(DeferredRelativeExit {
                    id,
                    from_entry,
                    trigger: if per_entry {
                        DeferredRelativeExitTrigger::PerEntry(spec)
                    } else {
                        DeferredRelativeExitTrigger::Combined(spec)
                    },
                    quantity,
                    last_update_bar_index: bar_index,
                    metadata,
                });
        }
    }

    pub(super) fn place_combined_exit_for_trade(
        &mut self,
        id: String,
        target: CombinedExitTarget,
        spec: CombinedExitSpec,
        quantity: ExitQuantityRequest,
        bar_index: usize,
        metadata: StrategyExitMetadata,
    ) {
        let key = match target {
            CombinedExitTarget::Trade(key) | CombinedExitTarget::OrderLot(key) => key,
        };
        let fifo_lot = matches!(target, CombinedExitTarget::OrderLot(_))
            && self.close_entries_rule != pine_ir::StrategyCloseEntriesRule::Any;
        // A recurring partial bracket without from_entry can resolve to a
        // single trade. Reuse its original size and consumed exit IDs, even
        // when no separate FIFO allocation is needed.
        let single_partial = quantity != ExitQuantityRequest::Full
            && matches!(self.trade_ledger.exit_lots.as_slice(), [lot] if lot.key == key);
        let (from_entry, price, basis, size, direction) = if fifo_lot || single_partial {
            let Some(lot) = self.trade_ledger.exit_lot(key) else {
                return;
            };
            if lot.filled_exit_ids.contains(&id) {
                return;
            }
            let Some(direction) = self.active_close_direction() else {
                return;
            };
            (
                lot.id.clone(),
                lot.entry_price,
                lot.original_quantity,
                lot.quantity,
                direction,
            )
        } else {
            let Some(trade) = self.trade_ledger.open_by_key(key) else {
                return;
            };
            (
                trade.id.clone(),
                trade.entry_price,
                trade.quantity,
                trade.quantity,
                trade.direction,
            )
        };
        let Some(trigger) = self.resolve_combined_exit(spec, price, direction) else {
            return;
        };
        let oca_group = self.placing_exit_oca_group();
        let reserved = self.reserved_quantity_excluding_oca_group(
            &from_entry,
            Some((&id, &from_entry)),
            oca_group.as_ref(),
            Some(key),
        );
        if reserved >= size
            && match quantity {
                ExitQuantityRequest::Full => true,
                ExitQuantityRequest::Fixed(value) | ExitQuantityRequest::Percent(value) => {
                    value.is_finite() && value > 0.0
                }
            }
        {
            self.order_book
                .remove_exit_by_identity_and_key(&id, &from_entry, Some(key));
            return;
        }
        let Some((resolved, reserved_quantity)) = self.resolve_exit_quantity_request_for_available(
            quantity,
            basis,
            (size - reserved).max(0.0),
        ) else {
            return;
        };
        // Keep the lot that owns the trigger separate from the public FIFO
        // trades that will absorb its fill.
        let quantity = if fifo_lot {
            PendingExitQuantity::PerTrade {
                request: quantity,
                sizes: vec![ExitSlice {
                    key,
                    qty: reserved_quantity,
                }],
                queue: self.trade_ledger.exit_queue(),
            }
        } else {
            resolved
        };
        if self
            .order_book
            .exits()
            .find_by_identity_and_key(&id, &from_entry, Some(key))
            .is_some_and(|exit| {
                exit.trigger.placement_equivalent(&trigger)
                    && exit.quantity == quantity
                    && exit.reserved_quantity == reserved_quantity
                    && exit.metadata == metadata
            })
        {
            return;
        }
        self.order_book.replace_or_append_exit(PendingExit {
            key: InternalOrderKey(0),
            id: id.clone(),
            from_entry: from_entry.clone(),
            target_trade_key: Some(key),
            trigger,
            quantity,
            reserved_quantity,
            multiple_reservation: true,
            last_update_bar_index: bar_index,
            metadata,
        });
        if let Some(group) = oca_group {
            self.order_book.assign_oca(
                OcaMember::Exit {
                    id,
                    from_entry,
                    target_trade_key: Some(key),
                },
                group,
            );
        }
    }

    fn resolve_combined_exit(
        &mut self,
        spec: CombinedExitSpec,
        entry_price: f64,
        direction: TradeDirection,
    ) -> Option<PendingExitTrigger> {
        let sign = if direction == TradeDirection::Long {
            1.0
        } else {
            -1.0
        };
        let mut relative = |ticks: Option<f64>, side: f64| -> Option<Option<f64>> {
            Some(match ticks {
                Some(ticks) => Some(
                    entry_price + side * sign * self.exit_tick_price_offset(ticks, spec.mintick)?,
                ),
                None => None,
            })
        };
        let stop = select_level(
            spec.stop,
            relative(spec.loss, -1.0)?,
            spec.compare_relative,
            direction == TradeDirection::Short,
        );
        let limit = select_level(
            spec.limit,
            relative(spec.profit, 1.0)?,
            spec.compare_relative,
            direction == TradeDirection::Long,
        );
        let activation_ticks = spec.trail_points.map(|ticks| {
            if spec.stop.is_some() && spec.trail_offset == Some(0.0) {
                zero_offset_activation_ticks(entry_price, sign, ticks, spec.mintick)
            } else {
                ticks
            }
        });
        let activation = select_level(
            spec.trail_price,
            relative(activation_ticks, 1.0)?,
            spec.compare_relative,
            direction == TradeDirection::Long,
        );
        // Absolute legs in a combined order use the same directional
        // price grid as standalone exits.
        let stop =
            stop.map(|price| self.snap_order_price(price, direction == TradeDirection::Short));
        let limit =
            limit.map(|price| self.snap_order_price(price, direction == TradeDirection::Long));
        let trigger = if let (Some(activation), Some(offset)) = (activation, spec.trail_offset) {
            PendingExitTrigger::Trailing(PendingTrailingExit {
                spec: PendingTrailingSpec {
                    fixed_stop: stop,
                    fixed_limit: limit,
                    activation: match (spec.trail_price, spec.trail_points) {
                        (None, Some(ticks)) => PendingTrailingActivation::Points {
                            ticks,
                            price: activation,
                        },
                        _ => PendingTrailingActivation::Price(activation),
                    },
                    offset_price_distance: self.exit_tick_price_offset(offset, spec.mintick)?,
                },
                state: PendingTrailingState::Inactive,
            })
        } else {
            match (stop, limit) {
                (Some(downside), Some(upside)) => PendingExitTrigger::Bracket { downside, upside },
                (Some(price), None) => PendingExitTrigger::Stop(price),
                (None, Some(price)) => PendingExitTrigger::Limit(price),
                _ => return None,
            }
        };
        trigger.prices_are_finite().then_some(trigger)
    }
}

fn select_level(
    absolute: Option<f64>,
    relative: Option<f64>,
    compare: bool,
    lower: bool,
) -> Option<f64> {
    match (absolute, relative) {
        (Some(a), Some(r)) if compare => Some(if lower { a.min(r) } else { a.max(r) }),
        (Some(a), _) => Some(a),
        (_, value) => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::strategy_path::{HistoricalPathKind, PathLeg};
    use crate::strategy::EntryPathTick;
    use crate::strategy::broker::types::{OcaGroupKey, OcaMember, OcaType};

    fn spec() -> CombinedExitSpec {
        CombinedExitSpec {
            stop: Some(90.0),
            limit: Some(120.0),
            loss: None,
            profit: None,
            trail_price: Some(110.0),
            trail_points: None,
            trail_offset: Some(2.0),
            mintick: 1.0,
            compare_relative: true,
        }
    }

    #[test]
    fn combined_exit_all_entry_reservation_shares_named_oca_group() {
        let mut broker = BrokerState::new(100_000.0);
        assert!(broker.entry_long("L".to_owned(), 0, 10, 100.0, 2.0));
        broker.set_next_exit_oca_name(Some("g".to_owned()));
        broker.place_exit_limit_qty("TP".to_owned(), "L".to_owned(), 110.0, 1.0, 1);
        broker.place_combined_exit(
            "SL".to_owned(),
            String::new(),
            spec(),
            ExitQuantityRequest::Full,
            1,
            StrategyExitMetadata::default(),
        );
        assert_eq!(
            broker
                .order_book
                .exits()
                .find_by_identity("SL", "L")
                .map(|pending| pending.reserved_quantity),
            Some(2.0)
        );
        assert!(fill_observed_stop(&mut broker));
        assert_eq!(broker.position_size, 0.0);
        assert!(broker.diagnostics.is_empty());
        broker.assert_ledger_aggregates();
    }

    #[test]
    fn combined_exit_all_entry_oca_includes_each_pyramided_trade() {
        let mut broker = BrokerState::new(100_000.0);
        broker.pyramiding_limit = 2;
        assert!(broker.entry_long("L".to_owned(), 0, 10, 100.0, 1.0));
        assert!(broker.entry_long("L".to_owned(), 0, 10, 100.0, 1.0));
        broker.set_next_exit_oca_name(Some("g".to_owned()));
        broker.place_combined_exit(
            "SL".to_owned(),
            String::new(),
            spec(),
            ExitQuantityRequest::Full,
            1,
            StrategyExitMetadata::default(),
        );
        let group = OcaGroupKey::new("g", OcaType::Reduce);
        for pending in broker.order_book.exits().iter() {
            let member = OcaMember::Exit {
                id: pending.id.clone(),
                from_entry: pending.from_entry.clone(),
                target_trade_key: pending.target_trade_key,
            };
            assert_eq!(broker.order_book.oca_group(&member), Some(&group));
        }
        assert!(fill_observed_stop(&mut broker));
        assert_eq!(broker.position_size, 1.0);
        assert!(broker.diagnostics.is_empty());
        broker.assert_ledger_aggregates();
    }

    fn fill_observed_stop(broker: &mut BrokerState) -> bool {
        broker
            .take_next_realtime_event(EntryPathTick {
                bar_index: 2,
                time: 20,
                leg: PathLeg::point(89.0),
                path_kind: HistoricalPathKind::OpenHighLowClose,
                mark: 89.0,
                long_blocked_at_path_start: false,
                short_blocked_at_path_start: false,
            })
            .is_some_and(|outcome| outcome.is_fill())
    }
}
