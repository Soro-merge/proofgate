#![deny(missing_docs)]

//! `guard` - scan, attest and verify Soroban contract upgrades.
//!
//! Exit codes: 0 = pass/verified, 1 = findings or mismatch, 2 = usage or IO error.

mod chain;
mod report;
mod scan;
mod wasm;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

use report::{Receipt, Report};

#[derive(Parser)]
#[command(
    name = "guard",
    version,
    about = "Soroban upgrade safety: scan -> attest -> verify"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Diff a candidate contract against a baseline and report upgrade hazards.
    Scan {
        #[arg(long)]
        candidate: PathBuf,
        #[arg(long)]
        baseline: Option<PathBuf>,
        /// Write the JSON report here instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
        /// text or json (default text).
        #[arg(long, default_value = "text")]
        format: String,
    },
    /// Build an attestation receipt for a candidate wasm, optionally broadcasting it.
    Attest {
        #[arg(long)]
        candidate: PathBuf,
        #[arg(long)]
        baseline: Option<PathBuf>,
        #[arg(long)]
        wasm: PathBuf,
        #[arg(long)]
        contract_id: String,
        #[arg(long)]
        admin_id: String,
        /// Stellar CLI identity alias used to sign the attestation.
        #[arg(long)]
        attester: String,
        #[arg(long)]
        registry: String,
        #[arg(long, default_value = "testnet")]
        network: String,
        #[arg(long, default_value = "out/receipt.json")]
        out: PathBuf,
        /// Actually publish the attestation (requires the Stellar CLI).
        #[arg(long)]
        broadcast: bool,
    },
    /// Recompute a receipt from source + wasm and compare every field.
    Verify {
        #[arg(long)]
        receipt: PathBuf,
        #[arg(long)]
        candidate: PathBuf,
        #[arg(long)]
        baseline: Option<PathBuf>,
        #[arg(long)]
        wasm: PathBuf,
    },
    /// Inspect or diff compiled contract wasms (public interface only, not storage layout).
    Wasm {
        #[command(subcommand)]
        command: WasmCommands,
    },
}

#[derive(Subcommand)]
enum WasmCommands {
    /// Decode contractspecv0/contractmetav0 from a compiled wasm and print its interface.
    Inspect {
        /// Path to the compiled .wasm file.
        wasm: PathBuf,
        /// text or json (default text).
        #[arg(long, default_value = "text")]
        format: String,
        /// Write the JSON interface record here as well.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Diff two compiled wasms' public interfaces for breaking changes.
    Diff {
        /// The already-deployed wasm (baseline).
        baseline: PathBuf,
        /// The proposed wasm (candidate).
        candidate: PathBuf,
        /// text or json (default text).
        #[arg(long, default_value = "text")]
        format: String,
        /// Write the JSON diff record here as well.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn print_text(report: &Report) {
    println!(
        "guard {} | {} file(s) | high={} medium={} low={} | verdict={}",
        report.tool_version,
        report.summary.files_scanned,
        report.summary.high,
        report.summary.medium,
        report.summary.low,
        report.verdict
    );
    for f in &report.findings {
        println!(
            "  [{}] {} {}:{} {} - {}",
            f.id,
            f.rule,
            f.file,
            f.line,
            f.function.clone().unwrap_or_default(),
            f.message
        );
    }
    println!("report_digest: {}", report.report_digest);
}

fn run() -> Result<u8> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Scan {
            candidate,
            baseline,
            out,
            format,
        } => {
            let report = scan::scan(baseline.as_deref(), &candidate)?;
            if format == "json" {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print_text(&report);
            }
            if let Some(path) = out {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, serde_json::to_string_pretty(&report)?)?;
                eprintln!("report written to {}", path.display());
            }
            Ok(if report.verdict == "fail" { 1 } else { 0 })
        }
        Commands::Attest {
            candidate,
            baseline,
            wasm,
            contract_id,
            admin_id,
            attester,
            registry,
            network,
            out,
            broadcast,
        } => {
            let report = scan::scan(baseline.as_deref(), &candidate)?;
            print_text(&report);
            let receipt = chain::build_receipt(
                &report,
                &wasm,
                &network,
                &registry,
                &contract_id,
                &admin_id,
                &attester,
            )?;
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&out, serde_json::to_string_pretty(&receipt)?)?;
            println!("receipt written to {}", out.display());
            println!("wasm_hash: {}", receipt.wasm_hash);
            println!("publish on-chain with:\n  {}", receipt.invoke_command);
            if broadcast {
                let output = chain::broadcast(&receipt, &attester)?;
                println!("broadcast result:\n{output}");
            } else {
                println!("(offline: not broadcast; re-run with --broadcast to publish)");
            }
            Ok(if report.verdict == "fail" { 1 } else { 0 })
        }
        Commands::Verify {
            receipt,
            candidate,
            baseline,
            wasm,
        } => {
            let raw = std::fs::read_to_string(&receipt)?;
            let receipt: Receipt = serde_json::from_str(&raw)?;
            let outcome = chain::verify(&receipt, baseline.as_deref(), &candidate, &wasm)?;
            for line in &outcome.lines {
                println!("{line}");
            }
            Ok(if outcome.all_match { 0 } else { 1 })
        }
        Commands::Wasm { command } => match command {
            WasmCommands::Inspect { wasm, format, out } => {
                let info = wasm::inspect(&wasm)?;
                if format == "json" {
                    println!("{}", serde_json::to_string_pretty(&info)?);
                } else {
                    print!("{}", wasm::render_inspect_text(&info));
                }
                if let Some(path) = out {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&path, serde_json::to_string_pretty(&info)?)?;
                    eprintln!("record written to {}", path.display());
                }
                Ok(0)
            }
            WasmCommands::Diff {
                baseline,
                candidate,
                format,
                out,
            } => {
                let result = wasm::diff(&baseline, &candidate)?;
                if format == "json" {
                    println!("{}", serde_json::to_string_pretty(&result)?);
                } else {
                    print!("{}", wasm::render_diff_text(&result));
                }
                if let Some(path) = out {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&path, serde_json::to_string_pretty(&result)?)?;
                    eprintln!("record written to {}", path.display());
                }
                Ok(if result.verdict == "fail" { 1 } else { 0 })
            }
        },
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("guard: error: {err:#}");
            ExitCode::from(2)
        }
    }
}
