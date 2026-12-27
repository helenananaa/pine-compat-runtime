use std::{env, process::ExitCode};

#[cfg(test)]
mod analysis_snapshots;
mod bars_csv;
mod commands;
mod conformance;
#[cfg(test)]
mod drawing_signature_contract_tests;
mod json;
mod library_sources;
#[cfg(test)]
mod object_cast_contract_tests;
#[cfg(test)]
mod runtime_snapshots;
#[cfg(test)]
mod test_support;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        return Err(usage());
    };

    match command.as_str() {
        "--version" | "-V" | "version" => {
            println!("{}", package_version_line());
            Ok(())
        }
        "analyze" => commands::analyze::run(args.collect()),
        "requirements" => commands::analyze::run_requirements(args.collect()),
        "fmt-ast" => commands::fmt_ast::run(args.collect()),
        "run" => commands::run::run(args.collect()),
        "run-incremental" => commands::run::run_incremental(args.collect()),
        "run-realtime-history" => commands::run::run_realtime_history(args.collect()),
        "run-realtime-forming" => commands::run::run_realtime_forming(args.collect()),
        "run-realtime-updates" => commands::run::run_realtime_updates(args.collect()),
        "matrix" => commands::matrix::run(args.collect()),
        _ => Err(usage()),
    }
}

pub(crate) fn package_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub(crate) fn package_version_line() -> String {
    format!("pine-compat {}", package_version())
}

pub(crate) fn usage() -> String {
    "usage: pine-compat --version\n       pine-compat analyze <script.pine> [--library-source KEY=path.pine]... [--format text|json]\n       pine-compat requirements <script.pine> [--strategy-properties <properties.json>] [--library-source KEY=path.pine]...\n       pine-compat fmt-ast <script.pine>\n       pine-compat run <script.pine> --bars <bars.csv> [--strategy-properties <properties.json>] [--magnifier-bars <magnifier.json>] [--chart-type standard|heikinashi] [--standard-ohlc <observations.json>] [--execution-times <timestamps.txt>] [--bar-calendars <calendars.json>] [--currency-rates <rates.json>] [--chart-symbol SYMBOL] [--chart-currency CURRENCY] [--chart-timeframe TIMEFRAME] [--chart-price-grid MIN_MOVE/PRICE_SCALE] [--chart-quantity-precision 0..9] [--chart-point-value VALUE] [--chart-quantity-step DECIMAL] [--chart-min-contract DECIMAL] [--library-source KEY=path.pine]... [--request-bars SYMBOL:TIMEFRAME=bars.csv]... [--input-override CALL_SITE_ID=value]... [--profile]\n       pine-compat run-incremental <script.pine> --bars <bars.csv> [same options as run]\n       pine-compat run-realtime-history <script.pine> --bars <bars.csv> [same options as run]\n       pine-compat run-realtime-forming <script.pine> --bars <bars.csv> [same options as run]\n       pine-compat run-realtime-updates <script.pine> --bars <history.csv> --updates <updates.json> [same options as run]\n       pine-compat run <script.pine> --bars <bars.csv> --render-strategy-order-alert-template <template> --strategy-alert-index <index>\n       pine-compat run <script.pine> --bars <bars.csv> --render-strategy-running-alert <template> --strategy-alert-index <index> --running-alert-script-snapshot-id <id> --running-alert-symbol <symbol> --running-alert-timeframe <timeframe>\n       pine-compat matrix [--format text|json]".to_owned()
}

#[cfg(test)]
mod main_tests;
