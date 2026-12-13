//! Immutable lookup tables shared by runtime checkpoints.
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use pine_ir::{HirProgram, PersistenceKind, SeriesId, SymbolId, VarSlotId};

use super::request_dependencies::{RequestDependencies, RequestDependencyIndex};
use crate::retention::SeriesRetention;

#[derive(Debug)]
pub(crate) struct RuntimeMetadata {
    pub(crate) calls: super::call_plan::CallPlan,
    pub(crate) static_request_dependencies: bool,
    pub(crate) context_windows: super::context_windows::plan::ContextPlan,
    symbols: HashMap<SymbolId, usize>,
    names: HashMap<String, usize>,
    // Exact nonzero retention eligibility, including unbounded dynamic history.
    // Zero-depth series need no current sample, commit or activation bookkeeping.
    history: HashSet<SeriesId>,
    execution_scoped: HashSet<SeriesId>,
    pub(super) strategy_history_sources: Vec<(SeriesId, String)>,
    persistent_slots: [Vec<VarSlotId>; 3],
    // Built on first use: most programs never evaluate a requested context.
    request_dependencies: OnceLock<RequestDependencyIndex>,
}

impl RuntimeMetadata {
    pub(crate) fn from_program(program: &HirProgram, retention: &SeriesRetention) -> Self {
        let mut metadata = Self {
            calls: super::call_plan::CallPlan::from_program(program),
            context_windows: super::context_windows::plan::ContextPlan::from_program(program),
            static_request_dependencies: crate::builtins::static_requests::needs_chart_history(
                program,
            ),
            symbols: HashMap::with_capacity(program.symbols.len()),
            names: HashMap::with_capacity(program.symbols.len()),
            history: program
                .series_history
                .iter()
                .filter(|requirement| retention.max_depth_for(requirement.series_id) != Some(0))
                .map(|requirement| requirement.series_id)
                .collect(),
            execution_scoped: program.execution_scoped_series.iter().copied().collect(),
            strategy_history_sources: Vec::new(),
            persistent_slots: Default::default(),
            request_dependencies: OnceLock::new(),
        };
        if program.script_mode == pine_ir::ScriptMode::Strategy
            && program.language_version.is_some_and(|v| v >= 5)
            && !metadata.history.is_empty()
        {
            let mut seen = HashSet::new();
            super::hir_walk::statements(&program.statements, &mut |expression| {
                if let pine_ir::HirExprKind::History { expr, .. } = &expression.kind
                    && let pine_ir::HirExprKind::Builtin(name) = &expr.kind
                    && name.starts_with("strategy.")
                    && name != "strategy.position_size"
                    && matches!(
                        expr.pine_type.kind,
                        pine_ir::ValueKind::Float | pine_ir::ValueKind::Int
                    )
                    && let Some(id) = expr.series_id
                    && metadata.requires_history(id)
                    && seen.insert(id)
                {
                    metadata.strategy_history_sources.push((id, name.clone()));
                }
            });
        }
        for (index, symbol) in program.symbols.iter().enumerate() {
            // Match the previous first-symbol lookup, including manually
            // constructed HIR with repeated display names or sparse IDs.
            metadata.symbols.entry(symbol.id).or_insert(index);
            metadata.names.entry(symbol.name.clone()).or_insert(index);
            if let Some(slot) = symbol.var_slot_id {
                metadata.persistent_slots[persistence_index(symbol.persistence)].push(slot);
            }
        }
        metadata
    }

    pub(crate) fn symbol_index(&self, symbol: SymbolId) -> Option<usize> {
        self.symbols.get(&symbol).copied()
    }

    pub(crate) fn named_symbol_index(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }

    pub(crate) fn requires_history(&self, series: SeriesId) -> bool {
        self.history.contains(&series)
    }

    pub(crate) fn execution_scoped(&self, series: SeriesId) -> bool {
        self.execution_scoped.contains(&series)
    }

    pub(crate) fn persistent_slots(&self, kind: PersistenceKind) -> &[VarSlotId] {
        &self.persistent_slots[persistence_index(kind)]
    }

    /// `program` is the program this metadata was built from.
    pub(crate) fn request_dependencies<'p>(
        &'p self,
        program: &'p HirProgram,
    ) -> RequestDependencies<'p> {
        let index = self
            .request_dependencies
            .get_or_init(|| RequestDependencyIndex::from_program(program));
        RequestDependencies::new(program, self, index)
    }
}

fn persistence_index(kind: PersistenceKind) -> usize {
    match kind {
        PersistenceKind::None => 0,
        PersistenceKind::Var => 1,
        PersistenceKind::Varip => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_tables_preserve_first_match_sparse_ids_and_history_requirements() {
        let source = pine_syntax::SourceFile::new(
            "metadata.pine",
            "//@version=6\nindicator(\"metadata\")\nvar saved = 1\nvarip intrabar = 2\nplot(close[bar_index % 3])\nplot(open[1])\n",
        );
        let analysis = pine_sema::analyze_source(&source);
        assert!(
            analysis.diagnostics.is_empty(),
            "{:?}",
            analysis.diagnostics
        );
        let mut program = analysis.hir.unwrap();
        let mut duplicate = program.symbols[0].clone();
        duplicate.id = SymbolId(u32::MAX);
        program.symbols.push(duplicate.clone());
        duplicate.name = "sparse".to_owned();
        program.symbols.push(duplicate);
        let retention = SeriesRetention::from_program(&program);
        let metadata = RuntimeMetadata::from_program(&program, &retention);
        for symbol in &program.symbols {
            assert_eq!(
                metadata.symbol_index(symbol.id),
                program
                    .symbols
                    .iter()
                    .position(|candidate| candidate.id == symbol.id)
            );
            assert_eq!(
                metadata.named_symbol_index(&symbol.name),
                program
                    .symbols
                    .iter()
                    .position(|candidate| candidate.name == symbol.name)
            );
        }
        assert_eq!(metadata.symbol_index(SymbolId(u32::MAX - 1)), None);
        assert_eq!(metadata.named_symbol_index("missing"), None);
        for id in 0..=program.next_series_id {
            let series = SeriesId(id);
            assert_eq!(
                metadata.requires_history(series),
                retention.max_depth_for(series) != Some(0)
            );
        }
        for kind in [
            PersistenceKind::None,
            PersistenceKind::Var,
            PersistenceKind::Varip,
        ] {
            assert_eq!(
                metadata.persistent_slots(kind),
                program
                    .symbols
                    .iter()
                    .filter(|symbol| symbol.persistence == kind)
                    .filter_map(|symbol| symbol.var_slot_id)
                    .collect::<Vec<_>>()
            );
        }
    }
}
