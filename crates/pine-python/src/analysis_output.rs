//! Python dictionaries for static analysis: diagnostics, compatibility and inputs.
use pine_sema::{Analysis, PUBLIC_ANALYSIS_SCHEMA_VERSION};
use pine_syntax::{Diagnostic, SourceFile, Span};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList};

use crate::diagnostics::severity_name;
use crate::input_metadata::inputs_to_py;

pub(crate) fn analysis_to_py(
    py: Python<'_>,
    source: &SourceFile,
    analysis: &Analysis,
) -> PyResult<Py<PyAny>> {
    let output = PyDict::new(py);
    output.set_item("schemaVersion", PUBLIC_ANALYSIS_SCHEMA_VERSION)?;
    output.set_item("languageVersion", analysis.compatibility.language_version)?;
    output.set_item(
        "languageVersionOrigin",
        analysis.compatibility.language_version_origin.name(),
    )?;
    output.set_item(
        "dialect",
        analysis.compatibility.dialect.map(|dialect| dialect.name()),
    )?;
    output.set_item("scriptMode", analysis.compatibility.script_mode.name())?;
    output.set_item(
        "diagnostics",
        diagnostics_to_py(py, source, &analysis.diagnostics)?,
    )?;
    output.set_item("compatibility", compatibility_to_py(py, source, analysis)?)?;
    output.set_item("executable", analysis.hir.is_some())?;
    output.set_item("inputs", inputs_to_py(py, analysis)?)?;
    Ok(output.into_any().unbind())
}

fn compatibility_to_py(
    py: Python<'_>,
    source: &SourceFile,
    analysis: &Analysis,
) -> PyResult<Py<PyAny>> {
    let output = PyDict::new(py);
    let supported = PyList::empty(py);
    for feature in &analysis.compatibility.supported {
        let item = PyDict::new(py);
        item.set_item("feature", &feature.feature)?;
        item.set_item("span", span_to_py(py, source, feature.span)?)?;
        supported.append(item)?;
    }

    let unsupported = PyList::empty(py);
    for feature in &analysis.compatibility.unsupported {
        let item = PyDict::new(py);
        item.set_item("feature", &feature.feature)?;
        item.set_item("reason", &feature.reason)?;
        item.set_item("span", span_to_py(py, source, feature.span)?)?;
        unsupported.append(item)?;
    }

    output.set_item("supported", supported)?;
    output.set_item("unsupported", unsupported)?;

    let legacy_translations = PyList::empty(py);
    for translation in &analysis.compatibility.legacy_translations {
        let item = PyDict::new(py);
        item.set_item("sourceFeature", &translation.source_feature)?;
        item.set_item("canonicalFeature", &translation.canonical_feature)?;
        item.set_item("kind", translation.kind.name())?;
        item.set_item("span", span_to_py(py, source, translation.span)?)?;
        legacy_translations.append(item)?;
    }
    output.set_item("legacyTranslations", legacy_translations)?;

    let legacy_emulations = PyList::empty(py);
    for emulation in &analysis.compatibility.legacy_emulations {
        let item = PyDict::new(py);
        item.set_item("feature", &emulation.feature)?;
        item.set_item("behavior", &emulation.behavior)?;
        item.set_item("span", span_to_py(py, source, emulation.span)?)?;
        legacy_emulations.append(item)?;
    }
    output.set_item("legacyEmulations", legacy_emulations)?;
    Ok(output.into_any().unbind())
}

fn diagnostics_to_py(
    py: Python<'_>,
    source: &SourceFile,
    diagnostics: &[Diagnostic],
) -> PyResult<Py<PyAny>> {
    let output = PyList::empty(py);
    for diagnostic in diagnostics {
        let item = PyDict::new(py);
        item.set_item("code", &diagnostic.code)?;
        item.set_item("severity", severity_name(diagnostic.severity))?;
        item.set_item("message", &diagnostic.message)?;
        let location = diagnostic.line_col(source);
        let span = PyDict::new(py);
        span.set_item("start", diagnostic.span.start)?;
        span.set_item("end", diagnostic.span.end)?;
        span.set_item("line", location.line)?;
        span.set_item("column", location.column)?;
        if let Some(origin) = &diagnostic.source {
            span.set_item("sourceId", origin.source_id)?;
            span.set_item("sourceName", &origin.source_name)?;
            if let Some(key) = &origin.library_key {
                span.set_item("libraryKey", key)?;
            }
        }
        item.set_item("span", span)?;
        output.append(item)?;
    }
    Ok(output.into_any().unbind())
}

fn span_to_py(py: Python<'_>, source: &SourceFile, span: Span) -> PyResult<Py<PyAny>> {
    let line_col = source.line_col(span.start);
    let output = PyDict::new(py);
    output.set_item("start", span.start)?;
    output.set_item("end", span.end)?;
    output.set_item("line", line_col.line)?;
    output.set_item("column", line_col.column)?;
    Ok(output.into_any().unbind())
}
