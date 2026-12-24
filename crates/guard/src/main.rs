#![deny(missing_docs)]

//! `guard` - scan, attest, verify and policy-gate Soroban contract upgrades.
//!
//! Exit codes: 0 = pass/verified, 1 = findings or mismatch, 2 = usage or IO error.

mod chain;
mod policy;
mod report;
mod sarif;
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
    about = "Soroban upgrade safety: scan -> policy -> attest -> verify"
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
        /// text, json or sarif (default text).
        #[arg(long, default_value = "text")]
        format: String,
        /// Write the SARIF 2.1.0 document to this file.
        #[arg(long)]
        sarif_out: Option<PathBuf>,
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
    /// Evaluate a policy-as-code config against a baseline/candidate pair.
    Policy {
        #[command(subcommand)]
        command: PolicyCommands,
    },
}

#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
enum PolicyCommands {
    /// Run `guard scan` (and optional wasm diff) under a `proofgate-policy/1` config.
    Check {
        /// Path to the policy JSON config.
        #[arg(long)]
        config: PathBuf,
        /// Candidate source directory.
        #[arg(long)]
        candidate: PathBuf,
        /// Baseline source directory (optional).
        #[arg(long)]
        baseline: Option<PathBuf>,
        /// Baseline compiled wasm (must be paired with --candidate-wasm).
        #[arg(long)]
        baseline_wasm: Option<PathBuf>,
        /// Candidate compiled wasm (must be paired with --baseline-wasm).
        #[arg(long)]
        candidate_wasm: Option<PathBuf>,
        /// text, json, sarif or markdown (default text).
        #[arg(long, default_value = "text")]
        format: String,
        /// Write the JSON policy report to this file (independent of --format).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Write the policy SARIF 2.1.0 document to this file.
        #[arg(long)]
        sarif_out: Option<PathBuf>,
        /// Write the Markdown step summary to this file.
        #[arg(long)]
        summary_out: Option<PathBuf>,
        /// Evaluation date for waiver expiry, YYYY-MM-DD (default current UTC date).
        #[arg(long)]
        today: Option<String>,
    },
    /// Write a starter `proofgate-policy/1` config file.
    Init {
        /// Where to write the starter config.
        #[arg(long, default_value = "proofgate.json")]
        out: PathBuf,
        /// Overwrite an existing file.
        #[arg(long)]
        force: bool,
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
            sarif_out,
        } => {
            if !matches!(format.as_str(), "text" | "json" | "sarif") {
                anyhow::bail!("unknown --format `{format}`: expected one of text, json, sarif");
            }
            let report = scan::scan(baseline.as_deref(), &candidate)?;
            let sarif_doc = if format == "sarif" || sarif_out.is_some() {
                Some(sarif::render(&report)?)
            } else {
                None
            };
            match format.as_str() {
                "json" => println!("{}", serde_json::to_string_pretty(&report)?),
                "sarif" => println!("{}", sarif_doc.as_deref().unwrap_or_default()),
                _ => print_text(&report),
            }
            if let Some(path) = out {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, serde_json::to_string_pretty(&report)?)?;
                eprintln!("report written to {}", path.display());
            }
            if let Some(path) = sarif_out {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut doc = sarif_doc.unwrap_or_default();
                if !doc.ends_with('\n') {
                    doc.push('\n');
                }
                std::fs::write(&path, doc)?;
                eprintln!("sarif written to {}", path.display());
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
                if !matches!(format.as_str(), "text" | "json") {
                    anyhow::bail!("unknown --format `{format}`: expected text or json");
                }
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
                if !matches!(format.as_str(), "text" | "json") {
                    anyhow::bail!("unknown --format `{format}`: expected text or json");
                }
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
        Commands::Policy { command } => match command {
            PolicyCommands::Check {
                config,
                candidate,
                baseline,
                baseline_wasm,
                candidate_wasm,
                format,
                out,
                sarif_out,
                summary_out,
                today,
            } => {
                if !matches!(format.as_str(), "text" | "json" | "sarif" | "markdown") {
                    anyhow::bail!(
                        "unknown --format `{format}`: expected one of text, json, sarif, markdown"
                    );
                }
                let report = policy::evaluate(
                    &config,
                    baseline.as_deref(),
                    &candidate,
                    baseline_wasm.as_deref(),
                    candidate_wasm.as_deref(),
                    today.as_deref(),
                )?;
                let sarif_doc = if format == "sarif" || sarif_out.is_some() {
                    Some(sarif::render_policy(&report)?)
                } else {
                    None
                };
                let summary = if format == "markdown" || summary_out.is_some() {
                    Some(policy::render_markdown(&report))
                } else {
                    None
                };
                match format.as_str() {
                    "json" => println!("{}", serde_json::to_string_pretty(&report)?),
                    "sarif" => println!("{}", sarif_doc.as_deref().unwrap_or_default()),
                    "markdown" => print!("{}", summary.as_deref().unwrap_or_default()),
                    _ => print!("{}", policy::render_text(&report)),
                }
                if let Some(path) = out {
                    if let Some(parent) = path.parent() {
                        if !parent.as_os_str().is_empty() {
                            std::fs::create_dir_all(parent)?;
                        }
                    }
                    std::fs::write(&path, serde_json::to_string_pretty(&report)?)?;
                    eprintln!("policy report written to {}", path.display());
                }
                if let Some(path) = sarif_out {
                    if let Some(parent) = path.parent() {
                        if !parent.as_os_str().is_empty() {
                            std::fs::create_dir_all(parent)?;
                        }
                    }
                    let mut doc = sarif_doc.unwrap_or_default();
                    if !doc.ends_with('\n') {
                        doc.push('\n');
                    }
                    std::fs::write(&path, doc)?;
                    eprintln!("policy sarif written to {}", path.display());
                }
                if let Some(path) = summary_out {
                    if let Some(parent) = path.parent() {
                        if !parent.as_os_str().is_empty() {
                            std::fs::create_dir_all(parent)?;
                        }
                    }
                    let mut md = summary.unwrap_or_default();
                    if !md.ends_with('\n') {
                        md.push('\n');
                    }
                    std::fs::write(&path, md)?;
                    eprintln!("policy summary written to {}", path.display());
                }
                Ok(if report.verdict == "fail" { 1 } else { 0 })
            }
            PolicyCommands::Init { out, force } => {
                policy::init_config(&out, force)?;
                println!("policy config written to {}", out.display());
                Ok(0)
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
