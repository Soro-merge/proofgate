//! SARIF 2.1.0 rendering of `guard scan` and `guard policy check` reports.
//!
//! Both documents are deterministic: no timestamps, no absolute paths and
//! results in a fixed sort order. They carry no on-chain or runner state.

use anyhow::{bail, Result};
use serde::Serialize;

use crate::policy::{PolicyReport, WaivedFinding};
use crate::report::{Finding, Report, Severity, TOOL_VERSION};
use crate::wasm::InterfaceChange;

/// SARIF schema URL emitted in `$schema`.
pub const SARIF_SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
/// SARIF format version emitted in `version`.
pub const SARIF_VERSION: &str = "2.1.0";
/// Schema identifier emitted in policy SARIF `runs[0].properties.schema_version`.
pub const POLICY_SARIF_SCHEMA: &str = "proofgate-policy-sarif/1";
/// Public rule documentation link used as every rule's `helpUri`.
pub const HELP_URI: &str =
    "https://github.com/Soro-merge/proofgate/blob/main/docs/FEATURE-GUIDE.md";
/// Tool information URL.
pub const INFORMATION_URI: &str = "https://github.com/Soro-merge/proofgate";

/// Static metadata for one scanner rule.
#[derive(Debug, Clone)]
pub struct RuleMeta {
    /// Stable rule identifier.
    pub id: &'static str,
    /// Default severity assigned by the scanner.
    pub default_severity: Severity,
    /// One-line description.
    pub short_description: &'static str,
    /// Full description of the hazard.
    pub full_description: &'static str,
}

const fn sev_high() -> Severity {
    Severity::High
}

const fn sev_medium() -> Severity {
    Severity::Medium
}

/// All ten scanner rules in the documented catalogue order. `ruleIndex` in
/// every result is the index into this table.
pub const RULES: [RuleMeta; 10] = [
    RuleMeta {
        id: "upgrade-unprotected",
        default_severity: sev_high(),
        short_description: "Upgrade path without authorisation",
        full_description: "`update_current_contract` is called inside a function body that contains no `require_auth`; anyone could replace the contract wasm.",
    },
    RuleMeta {
        id: "auth-removed",
        default_severity: sev_high(),
        short_description: "Entry point authorisation removed",
        full_description: "A public entry point required `require_auth` in the baseline and no longer does.",
    },
    RuleMeta {
        id: "auth-added",
        default_severity: sev_medium(),
        short_description: "Entry point authorisation added",
        full_description: "A public entry point did not require `require_auth` in the baseline and now does; callers that do not sign will fail.",
    },
    RuleMeta {
        id: "storage-key-drift",
        default_severity: sev_high(),
        short_description: "Storage key discriminant drift",
        full_description: "`DataKey` variants were removed, reordered or inserted mid-list, so stored discriminants no longer line up.",
    },
    RuleMeta {
        id: "storage-key-type-changed",
        default_severity: sev_high(),
        short_description: "Storage key payload type changed",
        full_description: "A `DataKey` variant present in both trees changed its payload shape or type; stored values may no longer decode.",
    },
    RuleMeta {
        id: "entrypoint-removed",
        default_severity: sev_medium(),
        short_description: "Public entry point removed",
        full_description: "A public entry point present in the baseline was removed, or its file was deleted, breaking existing callers.",
    },
    RuleMeta {
        id: "entrypoint-visibility-changed",
        default_severity: sev_medium(),
        short_description: "Entry point visibility changed",
        full_description: "A public entry point exists in the candidate but is no longer `pub`.",
    },
    RuleMeta {
        id: "entrypoint-signature-changed",
        default_severity: sev_medium(),
        short_description: "Entry point signature changed",
        full_description: "A public entry point parameter count changed between the baseline and the candidate.",
    },
    RuleMeta {
        id: "enum-variant-drift",
        default_severity: sev_medium(),
        short_description: "Enum variant drift",
        full_description: "A non-`DataKey` enum had variants removed, reordered or inserted mid-list.",
    },
    RuleMeta {
        id: "entrypoint-type-changed",
        default_severity: sev_medium(),
        short_description: "Entry point types changed",
        full_description: "A public entry point present in both trees has the same parameter count but a changed normalised parameter type list, or a changed normalised return type (whitespace ignored, `self` receivers normalised, `where` clauses and attributes normalised away; only compared when both sides are `pub`).",
    },
];

/// All ten wasm interface rules in their documented catalogue order. In policy
/// SARIF these follow [`RULES`] as indexes 10-19.
pub const WASM_RULES: [RuleMeta; 10] = [
    RuleMeta {
        id: "wasm-entrypoint-removed",
        default_severity: sev_high(),
        short_description: "Wasm entry point removed",
        full_description: "A function exported by the baseline wasm is missing from the candidate; existing callers break.",
    },
    RuleMeta {
        id: "wasm-entrypoint-signature-changed",
        default_severity: sev_high(),
        short_description: "Wasm entry point signature changed",
        full_description: "A public wasm entry point kept its name but changed its inputs or outputs; existing callers may encode arguments incorrectly.",
    },
    RuleMeta {
        id: "wasm-entrypoint-added",
        default_severity: Severity::Low,
        short_description: "Wasm entry point added",
        full_description: "A new public entry point was added to the candidate wasm; existing callers are unaffected.",
    },
    RuleMeta {
        id: "wasm-type-removed",
        default_severity: sev_high(),
        short_description: "Wasm type removed",
        full_description: "A public UDT present in the baseline wasm spec is missing from the candidate.",
    },
    RuleMeta {
        id: "wasm-type-changed",
        default_severity: sev_high(),
        short_description: "Wasm type changed",
        full_description: "A public UDT present in both wasms changed its kind, fields, cases or discriminants.",
    },
    RuleMeta {
        id: "wasm-type-extended",
        default_severity: Severity::Low,
        short_description: "Wasm type extended",
        full_description: "A public enum or error enum appended new cases without changing existing discriminants.",
    },
    RuleMeta {
        id: "wasm-type-added",
        default_severity: Severity::Low,
        short_description: "Wasm type added",
        full_description: "A new public UDT was added to the candidate wasm; existing callers are unaffected.",
    },
    RuleMeta {
        id: "wasm-event-removed",
        default_severity: sev_high(),
        short_description: "Wasm event removed",
        full_description: "An event present in the baseline wasm spec is missing from the candidate.",
    },
    RuleMeta {
        id: "wasm-event-changed",
        default_severity: sev_high(),
        short_description: "Wasm event changed",
        full_description: "An event present in both wasms changed its topics, parameters or data format.",
    },
    RuleMeta {
        id: "wasm-event-added",
        default_severity: Severity::Low,
        short_description: "Wasm event added",
        full_description: "A new event was added to the candidate wasm; existing callers are unaffected.",
    },
];

/// Index of a rule id in [`RULES`], or `None` when the id is unknown.
pub fn rule_index(id: &str) -> Option<usize> {
    RULES.iter().position(|r| r.id == id)
}

/// Global policy-SARIF `ruleIndex` (10-19) of a wasm rule id, or `None`.
pub fn wasm_rule_index(id: &str) -> Option<usize> {
    WASM_RULES
        .iter()
        .position(|r| r.id == id)
        .map(|i| i + RULES.len())
}

/// True when `id` is one of the ten documented scanner rule ids.
pub fn is_known_rule(id: &str) -> bool {
    rule_index(id).is_some()
}

/// Map a scanner severity to a SARIF result level.
pub fn level_for(severity: &Severity) -> &'static str {
    match severity {
        Severity::High => "error",
        Severity::Medium => "warning",
        Severity::Low => "note",
    }
}

#[derive(Serialize)]
struct SarifDocument {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: Vec<SarifRun>,
}

#[derive(Serialize)]
struct SarifRun {
    tool: Tool,
    #[serde(rename = "automationDetails")]
    automation_details: AutomationDetails,
    results: Vec<SarifResult>,
}

#[derive(Serialize)]
struct Tool {
    driver: Driver,
}

#[derive(Serialize)]
struct Driver {
    name: &'static str,
    version: &'static str,
    #[serde(rename = "informationUri")]
    information_uri: &'static str,
    rules: Vec<Rule>,
}

#[derive(Serialize)]
struct Rule {
    id: &'static str,
    name: &'static str,
    #[serde(rename = "shortDescription")]
    short_description: Text,
    #[serde(rename = "fullDescription")]
    full_description: Text,
    #[serde(rename = "helpUri")]
    help_uri: &'static str,
    #[serde(rename = "defaultConfiguration")]
    default_configuration: RuleConfiguration,
    properties: RuleProperties,
}

#[derive(Serialize)]
struct Text {
    text: String,
}

#[derive(Serialize)]
struct RuleConfiguration {
    level: &'static str,
}

#[derive(Serialize)]
struct RuleProperties {
    tags: Vec<String>,
}

#[derive(Serialize)]
struct AutomationDetails {
    id: &'static str,
}

#[derive(Serialize)]
struct SarifResult {
    #[serde(rename = "ruleId")]
    rule_id: String,
    #[serde(rename = "ruleIndex")]
    rule_index: usize,
    level: &'static str,
    message: Text,
    locations: Vec<Location>,
    #[serde(rename = "partialFingerprints")]
    partial_fingerprints: PartialFingerprints,
    properties: ResultProperties,
}

#[derive(Serialize)]
struct Location {
    #[serde(rename = "physicalLocation")]
    physical_location: PhysicalLocation,
}

#[derive(Serialize)]
struct PhysicalLocation {
    #[serde(rename = "artifactLocation")]
    artifact_location: ArtifactLocation,
    region: Region,
}

#[derive(Serialize)]
struct ArtifactLocation {
    uri: String,
}

#[derive(Serialize)]
struct Region {
    #[serde(rename = "startLine")]
    start_line: usize,
}

#[derive(Serialize)]
struct PartialFingerprints {
    #[serde(rename = "proofgateFindingId/v1")]
    finding_id: String,
}

#[derive(Serialize)]
struct ResultProperties {
    #[serde(rename = "findingId")]
    finding_id: String,
    severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    function: Option<String>,
}

#[derive(Serialize)]
struct PolicyDocument {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: Vec<PolicyRun>,
}

#[derive(Serialize)]
struct PolicyRun {
    tool: Tool,
    #[serde(rename = "automationDetails")]
    automation_details: AutomationDetails,
    properties: PolicyRunProperties,
    results: Vec<PolicyResult>,
}

#[derive(Serialize)]
struct PolicyRunProperties {
    schema_version: &'static str,
    policy_schema_version: String,
    policy_verdict: String,
    policy_digest: String,
    fail_on: String,
    wasm_fail_on: String,
    evaluated_on: String,
    effective_count: usize,
    waived_count: usize,
    ignored_count: usize,
    wasm_change_count: usize,
}

#[derive(Serialize)]
struct PolicyResult {
    #[serde(rename = "ruleId")]
    rule_id: String,
    #[serde(rename = "ruleIndex")]
    rule_index: usize,
    level: &'static str,
    message: Text,
    locations: Vec<PolicyLocation>,
    #[serde(rename = "partialFingerprints")]
    partial_fingerprints: PolicyPartialFingerprints,
    properties: PolicyResultProperties,
    #[serde(skip_serializing_if = "Option::is_none")]
    suppressions: Option<Vec<Suppression>>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum PolicyResultProperties {
    Finding(PolicyFindingProperties),
    Wasm(PolicyWasmProperties),
}

#[derive(Serialize)]
struct PolicyFindingProperties {
    #[serde(rename = "findingId")]
    finding_id: String,
    severity: Severity,
    policy: &'static str,
    #[serde(rename = "waiverIndex", skip_serializing_if = "Option::is_none")]
    waiver_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires: Option<Option<String>>,
}

#[derive(Serialize)]
struct PolicyWasmProperties {
    #[serde(rename = "wasmChangeId")]
    wasm_change_id: String,
    severity: Severity,
    policy: &'static str,
}

#[derive(Serialize)]
struct PolicyLocation {
    #[serde(rename = "physicalLocation", skip_serializing_if = "Option::is_none")]
    physical_location: Option<PhysicalLocation>,
    #[serde(rename = "logicalLocations", skip_serializing_if = "Option::is_none")]
    logical_locations: Option<Vec<LogicalLocation>>,
}

#[derive(Serialize)]
struct LogicalLocation {
    #[serde(rename = "fullyQualifiedName")]
    fully_qualified_name: String,
}

#[derive(Serialize)]
struct PolicyPartialFingerprints {
    #[serde(
        rename = "proofgateFindingId/v1",
        skip_serializing_if = "Option::is_none"
    )]
    finding_id: Option<String>,
    #[serde(
        rename = "proofgateWasmChangeId/v1",
        skip_serializing_if = "Option::is_none"
    )]
    wasm_change_id: Option<String>,
}

#[derive(Serialize)]
struct Suppression {
    kind: &'static str,
    status: &'static str,
    justification: String,
}

fn cmp_finding(a: &Finding, b: &Finding) -> std::cmp::Ordering {
    (&a.rule, &a.file, a.line, &a.id).cmp(&(&b.rule, &b.file, b.line, &b.id))
}

fn cmp_wasm_change(a: &InterfaceChange, b: &InterfaceChange) -> std::cmp::Ordering {
    (&a.rule, &a.subject, &a.message).cmp(&(&b.rule, &b.subject, &b.message))
}

fn rule_entries(metas: &[RuleMeta], human_name: bool) -> Vec<Rule> {
    metas
        .iter()
        .map(|meta| Rule {
            id: meta.id,
            name: if human_name {
                meta.short_description
            } else {
                meta.id
            },
            short_description: Text {
                text: meta.short_description.to_string(),
            },
            full_description: Text {
                text: meta.full_description.to_string(),
            },
            help_uri: HELP_URI,
            default_configuration: RuleConfiguration {
                level: level_for(&meta.default_severity),
            },
            properties: RuleProperties {
                tags: vec!["security".to_string(), "soroban-upgrade".to_string()],
            },
        })
        .collect()
}

/// Render a scan report as a deterministic SARIF 2.1.0 JSON document.
pub fn render(report: &Report) -> Result<String> {
    let rules = rule_entries(&RULES, false);

    let mut findings: Vec<&Finding> = report.findings.iter().collect();
    findings.sort_by(|a, b| cmp_finding(a, b));

    let mut results = Vec::with_capacity(findings.len());
    for f in findings {
        let Some(index) = rule_index(&f.rule) else {
            bail!("unknown rule id `{}` in finding `{}`", f.rule, f.id);
        };
        results.push(SarifResult {
            rule_id: f.rule.clone(),
            rule_index: index,
            level: level_for(&f.severity),
            message: Text {
                text: f.message.clone(),
            },
            locations: vec![Location {
                physical_location: PhysicalLocation {
                    artifact_location: ArtifactLocation {
                        uri: f.file.clone(),
                    },
                    region: Region { start_line: f.line },
                },
            }],
            partial_fingerprints: PartialFingerprints {
                finding_id: f.id.clone(),
            },
            properties: ResultProperties {
                finding_id: f.id.clone(),
                severity: f.severity.clone(),
                function: f.function.clone(),
            },
        });
    }

    let doc = SarifDocument {
        schema: SARIF_SCHEMA,
        version: SARIF_VERSION,
        runs: vec![SarifRun {
            tool: Tool {
                driver: Driver {
                    name: "Proofgate guard",
                    version: TOOL_VERSION,
                    information_uri: INFORMATION_URI,
                    rules,
                },
            },
            automation_details: AutomationDetails { id: "guard-scan/" },
            results,
        }],
    };
    Ok(serde_json::to_string_pretty(&doc)?)
}

fn finding_result(
    finding: &Finding,
    level: &'static str,
    properties: PolicyFindingProperties,
) -> Result<PolicyResult> {
    let Some(index) = rule_index(&finding.rule) else {
        bail!(
            "unknown rule id `{}` in finding `{}`",
            finding.rule,
            finding.id
        );
    };
    Ok(PolicyResult {
        rule_id: finding.rule.clone(),
        rule_index: index,
        level,
        message: Text {
            text: finding.message.clone(),
        },
        locations: vec![PolicyLocation {
            physical_location: Some(PhysicalLocation {
                artifact_location: ArtifactLocation {
                    uri: finding.file.clone(),
                },
                region: Region {
                    start_line: finding.line,
                },
            }),
            logical_locations: None,
        }],
        partial_fingerprints: PolicyPartialFingerprints {
            finding_id: Some(finding.id.clone()),
            wasm_change_id: None,
        },
        properties: PolicyResultProperties::Finding(properties),
        suppressions: None,
    })
}

/// Render a policy report as a deterministic policy SARIF 2.1.0 JSON document.
///
/// The driver carries all 20 rules (10 scan rules at indexes 0-9 then 10 wasm
/// rules at indexes 10-19). Effective findings come first, then waived findings
/// with `suppressions`, then wasm changes when the wasm gate ran. Ignored
/// findings are omitted from `results` (only counted in run properties).
pub fn render_policy(report: &PolicyReport) -> Result<String> {
    let mut all_rules = rule_entries(&RULES, true);
    all_rules.extend(rule_entries(&WASM_RULES, true));

    let mut results = Vec::new();

    let mut effective: Vec<&Finding> = report.scan.findings.iter().collect();
    effective.sort_by(|a, b| cmp_finding(a, b));
    for finding in effective {
        results.push(finding_result(
            finding,
            level_for(&finding.severity),
            PolicyFindingProperties {
                finding_id: finding.id.clone(),
                severity: finding.severity.clone(),
                policy: "effective",
                waiver_index: None,
                expires: None,
            },
        )?);
    }

    let mut waived: Vec<&WaivedFinding> = report.scan.waived.iter().collect();
    waived.sort_by(|a, b| cmp_finding(&a.finding, &b.finding));
    for waiver in waived {
        let mut result = finding_result(
            &waiver.finding,
            level_for(&waiver.finding.severity),
            PolicyFindingProperties {
                finding_id: waiver.finding.id.clone(),
                severity: waiver.finding.severity.clone(),
                policy: "waived",
                waiver_index: Some(waiver.waiver_index),
                expires: Some(waiver.expires.clone()),
            },
        )?;
        result.suppressions = Some(vec![Suppression {
            kind: "external",
            status: "accepted",
            justification: waiver.reason.clone(),
        }]);
        results.push(result);
    }

    if let Some(wasm) = &report.wasm {
        let mut changes: Vec<&InterfaceChange> = wasm.changes.iter().collect();
        changes.sort_by(|a, b| cmp_wasm_change(a, b));
        for change in changes {
            let Some(index) = wasm_rule_index(&change.rule) else {
                bail!(
                    "unknown wasm rule id `{}` in change `{}`",
                    change.rule,
                    change.id
                );
            };
            results.push(PolicyResult {
                rule_id: change.rule.clone(),
                rule_index: index,
                level: level_for(&change.severity),
                message: Text {
                    text: format!("`{}`: {}", change.subject, change.message),
                },
                locations: vec![PolicyLocation {
                    physical_location: None,
                    logical_locations: Some(vec![LogicalLocation {
                        fully_qualified_name: change.subject.clone(),
                    }]),
                }],
                partial_fingerprints: PolicyPartialFingerprints {
                    finding_id: None,
                    wasm_change_id: Some(change.id.clone()),
                },
                properties: PolicyResultProperties::Wasm(PolicyWasmProperties {
                    wasm_change_id: change.id.clone(),
                    severity: change.severity.clone(),
                    policy: "wasm",
                }),
                suppressions: None,
            });
        }
    }

    let properties = PolicyRunProperties {
        schema_version: POLICY_SARIF_SCHEMA,
        policy_schema_version: report.policy_schema_version.clone(),
        policy_verdict: report.verdict.clone(),
        policy_digest: report.policy_digest.clone(),
        fail_on: report.fail_on.clone(),
        wasm_fail_on: report.wasm_fail_on.clone(),
        evaluated_on: report.evaluated_on.clone(),
        effective_count: report.scan.findings.len(),
        waived_count: report.scan.waived.len(),
        ignored_count: report.scan.ignored.len(),
        wasm_change_count: report.wasm.as_ref().map(|w| w.changes.len()).unwrap_or(0),
    };

    let doc = PolicyDocument {
        schema: SARIF_SCHEMA,
        version: SARIF_VERSION,
        runs: vec![PolicyRun {
            tool: Tool {
                driver: Driver {
                    name: "Proofgate guard",
                    version: TOOL_VERSION,
                    information_uri: INFORMATION_URI,
                    rules: all_rules,
                },
            },
            automation_details: AutomationDetails {
                id: "guard-policy/",
            },
            properties,
            results,
        }],
    };
    Ok(serde_json::to_string_pretty(&doc)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Report, Summary};

    fn report_with(findings: Vec<Finding>) -> Report {
        let mut summary = Summary {
            files_scanned: 1,
            ..Default::default()
        };
        for f in &findings {
            match f.severity {
                Severity::High => summary.high += 1,
                Severity::Medium => summary.medium += 1,
                Severity::Low => summary.low += 1,
            }
        }
        Report {
            schema_version: crate::report::REPORT_SCHEMA.to_string(),
            tool_version: TOOL_VERSION.to_string(),
            findings,
            summary,
            verdict: "fail".to_string(),
            report_digest: "d".to_string(),
        }
    }

    fn finding(
        id: &str,
        rule: &str,
        severity: Severity,
        file: &str,
        line: usize,
        function: Option<&str>,
    ) -> Finding {
        Finding {
            id: id.to_string(),
            rule: rule.to_string(),
            severity,
            file: file.to_string(),
            line,
            function: function.map(|s| s.to_string()),
            message: format!("message {id}"),
        }
    }

    #[test]
    fn renders_valid_sarif_structure_with_all_rules() {
        let r = report_with(vec![
            finding(
                "upgrade-unprotected-1",
                "upgrade-unprotected",
                Severity::High,
                "src/lib.rs",
                25,
                Some("upgrade"),
            ),
            finding(
                "enum-variant-drift-1",
                "enum-variant-drift",
                Severity::Medium,
                "src/types.rs",
                4,
                None,
            ),
        ]);
        let doc: serde_json::Value = serde_json::from_str(&render(&r).unwrap()).unwrap();
        assert_eq!(doc["$schema"], SARIF_SCHEMA);
        assert_eq!(doc["version"], "2.1.0");
        let run = &doc["runs"][0];
        assert_eq!(run["tool"]["driver"]["name"], "Proofgate guard");
        assert_eq!(run["tool"]["driver"]["version"], TOOL_VERSION);
        assert_eq!(run["tool"]["driver"]["informationUri"], INFORMATION_URI);
        assert_eq!(run["automationDetails"]["id"], "guard-scan/");
        let rules = run["tool"]["driver"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 10);
        let expected = [
            "upgrade-unprotected",
            "auth-removed",
            "auth-added",
            "storage-key-drift",
            "storage-key-type-changed",
            "entrypoint-removed",
            "entrypoint-visibility-changed",
            "entrypoint-signature-changed",
            "enum-variant-drift",
            "entrypoint-type-changed",
        ];
        for (i, id) in expected.iter().enumerate() {
            assert_eq!(rules[i]["id"], *id);
            assert_eq!(rules[i]["name"], *id);
            assert_eq!(rules[i]["helpUri"], HELP_URI);
            assert!(rules[i]["shortDescription"]["text"].is_string());
            assert!(rules[i]["fullDescription"]["text"].is_string());
            assert!(rules[i]["defaultConfiguration"]["level"].is_string());
            assert!(rules[i]["properties"]["tags"].is_array());
            assert_eq!(rule_index(id), Some(i));
        }
        assert!(!is_known_rule("no-such-rule"));
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 2);
        // Sorted by rule then file: enum-variant-drift precedes upgrade-unprotected.
        assert_eq!(results[0]["ruleId"], "enum-variant-drift");
        assert_eq!(results[0]["ruleIndex"], 8);
        assert_eq!(results[0]["level"], "warning");
        assert!(results[0]["properties"].get("function").is_none());
        assert_eq!(results[1]["ruleId"], "upgrade-unprotected");
        assert_eq!(results[1]["ruleIndex"], 0);
        assert_eq!(results[1]["level"], "error");
        assert_eq!(
            results[1]["properties"]["findingId"],
            "upgrade-unprotected-1"
        );
        assert_eq!(results[1]["properties"]["severity"], "high");
        assert_eq!(results[1]["properties"]["function"], "upgrade");
        assert_eq!(
            results[1]["partialFingerprints"]["proofgateFindingId/v1"],
            "upgrade-unprotected-1"
        );
        assert_eq!(
            results[1]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
            "src/lib.rs"
        );
        assert_eq!(
            results[1]["locations"][0]["physicalLocation"]["region"]["startLine"],
            25
        );
    }

    #[test]
    fn severity_maps_to_sarif_level() {
        assert_eq!(level_for(&Severity::High), "error");
        assert_eq!(level_for(&Severity::Medium), "warning");
        assert_eq!(level_for(&Severity::Low), "note");
    }

    #[test]
    fn results_are_sorted_and_deterministic_without_machine_data() {
        let r = report_with(vec![
            finding(
                "z-1",
                "entrypoint-removed",
                Severity::Medium,
                "src/b.rs",
                9,
                Some("b"),
            ),
            finding(
                "a-1",
                "auth-removed",
                Severity::High,
                "src/b.rs",
                9,
                Some("b"),
            ),
            finding("a-2", "auth-removed", Severity::High, "src/a.rs", 20, None),
            finding("a-3", "auth-removed", Severity::High, "src/a.rs", 3, None),
        ]);
        let first = render(&r).unwrap();
        let second = render(&r).unwrap();
        assert_eq!(first, second, "SARIF output must be deterministic");
        assert!(!first.contains(":\\"), "no Windows absolute paths");
        assert!(!first.contains("/home/"), "no Unix home paths");
        let doc: serde_json::Value = serde_json::from_str(&first).unwrap();
        let results = doc["runs"][0]["results"].as_array().unwrap();
        let ids: Vec<&str> = results
            .iter()
            .map(|x| x["properties"]["findingId"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["a-3", "a-2", "a-1", "z-1"]);
    }

    #[test]
    fn empty_report_renders_zero_results() {
        let r = report_with(vec![]);
        let doc: serde_json::Value = serde_json::from_str(&render(&r).unwrap()).unwrap();
        assert_eq!(doc["runs"][0]["results"].as_array().unwrap().len(), 0);
        assert_eq!(
            doc["runs"][0]["tool"]["driver"]["rules"]
                .as_array()
                .unwrap()
                .len(),
            10
        );
    }

    fn repo_path(rel: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel)
    }

    fn strict_vulnerable() -> PolicyReport {
        crate::policy::evaluate(
            &repo_path("examples/policy/strict.json"),
            Some(&repo_path("fixtures/vulnerable/baseline")),
            &repo_path("fixtures/vulnerable/candidate"),
            None,
            None,
            Some("2026-12-23"),
        )
        .unwrap()
    }

    #[test]
    fn rule_catalogue_has_ten_scan_rules_and_ten_wasm_rules() {
        assert_eq!(RULES.len(), 10);
        assert_eq!(rule_index("entrypoint-type-changed"), Some(9));
        assert_eq!(RULES[9].default_severity, Severity::Medium);
        assert_eq!(RULES[9].short_description, "Entry point types changed");
        assert!(is_known_rule("entrypoint-type-changed"));
        let expected = [
            ("wasm-entrypoint-removed", Severity::High),
            ("wasm-entrypoint-signature-changed", Severity::High),
            ("wasm-entrypoint-added", Severity::Low),
            ("wasm-type-removed", Severity::High),
            ("wasm-type-changed", Severity::High),
            ("wasm-type-extended", Severity::Low),
            ("wasm-type-added", Severity::Low),
            ("wasm-event-removed", Severity::High),
            ("wasm-event-changed", Severity::High),
            ("wasm-event-added", Severity::Low),
        ];
        assert_eq!(WASM_RULES.len(), expected.len());
        for (i, (id, severity)) in expected.iter().enumerate() {
            assert_eq!(WASM_RULES[i].id, *id);
            assert_eq!(WASM_RULES[i].default_severity, *severity);
            assert!(!WASM_RULES[i].short_description.is_empty());
            assert!(!WASM_RULES[i].full_description.is_empty());
            assert_eq!(wasm_rule_index(id), Some(10 + i));
            assert!(!is_known_rule(id), "wasm rules are not policy config rules");
        }
        assert_eq!(wasm_rule_index("no-such-rule"), None);
    }

    #[test]
    fn policy_sarif_strict_vulnerable_structure() {
        let report = strict_vulnerable();
        assert_eq!(report.verdict, "fail");
        assert!(report.wasm.is_none());
        let first = render_policy(&report).unwrap();
        let second = render_policy(&report).unwrap();
        assert_eq!(first, second, "policy SARIF must be deterministic");
        assert!(!first.contains(":\\"), "no Windows absolute paths");
        assert!(!first.contains("/home/"), "no Unix home paths");
        assert!(!first.contains("/Users/"), "no macOS home paths");
        assert!(!first.contains("\\\\Users\\\\"), "no Windows user paths");
        assert!(!first.contains("C:"), "no drive letters");
        assert!(!first.contains("timestamp"));
        assert!(!first.contains("generatedAt"));

        let doc: serde_json::Value = serde_json::from_str(&first).unwrap();
        assert_eq!(doc["$schema"], SARIF_SCHEMA);
        assert_eq!(doc["version"], "2.1.0");
        let runs = doc["runs"].as_array().unwrap();
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert_eq!(run["automationDetails"]["id"], "guard-policy/");
        assert_eq!(run["tool"]["driver"]["name"], "Proofgate guard");
        assert_eq!(run["tool"]["driver"]["version"], TOOL_VERSION);
        assert_eq!(run["tool"]["driver"]["informationUri"], INFORMATION_URI);

        let rules = run["tool"]["driver"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 20);
        let expected_ids = [
            "upgrade-unprotected",
            "auth-removed",
            "auth-added",
            "storage-key-drift",
            "storage-key-type-changed",
            "entrypoint-removed",
            "entrypoint-visibility-changed",
            "entrypoint-signature-changed",
            "enum-variant-drift",
            "entrypoint-type-changed",
            "wasm-entrypoint-removed",
            "wasm-entrypoint-signature-changed",
            "wasm-entrypoint-added",
            "wasm-type-removed",
            "wasm-type-changed",
            "wasm-type-extended",
            "wasm-type-added",
            "wasm-event-removed",
            "wasm-event-changed",
            "wasm-event-added",
        ];
        for (i, id) in expected_ids.iter().enumerate() {
            assert_eq!(rules[i]["id"], *id, "rule {i}");
            let name = rules[i]["name"].as_str().unwrap();
            assert!(!name.is_empty(), "rule {i} name");
            assert_eq!(rules[i]["helpUri"], HELP_URI);
            assert!(rules[i]["shortDescription"]["text"].is_string());
            assert!(rules[i]["fullDescription"]["text"].is_string());
            let level = rules[i]["defaultConfiguration"]["level"].as_str().unwrap();
            assert!(
                matches!(level, "error" | "warning" | "note"),
                "rule {i} level {level}"
            );
            assert_eq!(
                rules[i]["properties"]["tags"],
                serde_json::json!(["security", "soroban-upgrade"])
            );
        }
        assert_eq!(rules[9]["name"], "Entry point types changed");
        assert_eq!(rules[9]["defaultConfiguration"]["level"], "warning");
        assert_eq!(rules[10]["defaultConfiguration"]["level"], "error");
        assert_eq!(rules[12]["defaultConfiguration"]["level"], "note");

        let props = &run["properties"];
        let mut keys: Vec<&str> = props
            .as_object()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "effective_count",
                "evaluated_on",
                "fail_on",
                "ignored_count",
                "policy_digest",
                "policy_schema_version",
                "policy_verdict",
                "schema_version",
                "waived_count",
                "wasm_change_count",
                "wasm_fail_on",
            ]
        );
        assert_eq!(props["schema_version"], "proofgate-policy-sarif/1");
        assert_eq!(props["policy_schema_version"], report.policy_schema_version);
        assert_eq!(props["policy_verdict"], "fail");
        assert_eq!(props["policy_digest"], report.policy_digest);
        assert_eq!(props["fail_on"], "medium");
        assert_eq!(props["wasm_fail_on"], "high");
        assert_eq!(props["evaluated_on"], "2026-12-23");
        assert_eq!(props["effective_count"], 6);
        assert_eq!(props["waived_count"], 0);
        assert_eq!(props["ignored_count"], 0);
        assert_eq!(props["wasm_change_count"], 0);

        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 6);
        let mut high = 0;
        let mut medium = 0;
        let mut previous: Option<(String, String, u64, String)> = None;
        for result in results {
            let rule_id = result["ruleId"].as_str().unwrap();
            let index = result["ruleIndex"].as_u64().unwrap();
            assert!(index <= 9);
            assert_eq!(rule_index(rule_id), Some(index as usize));
            let severity = result["properties"]["severity"].as_str().unwrap();
            let expected_level = match severity {
                "high" => {
                    high += 1;
                    "error"
                }
                "medium" => {
                    medium += 1;
                    "warning"
                }
                "low" => "note",
                other => panic!("unexpected severity {other}"),
            };
            assert_eq!(result["level"], expected_level);
            assert_eq!(result["properties"]["policy"], "effective");
            assert!(result["properties"].get("waiverIndex").is_none());
            assert!(result["properties"].get("expires").is_none());
            assert!(result["properties"].get("wasmChangeId").is_none());
            assert!(result.get("suppressions").is_none());
            let finding_id = result["properties"]["findingId"].as_str().unwrap();
            assert_eq!(
                result["partialFingerprints"]["proofgateFindingId/v1"],
                finding_id
            );
            assert!(result["partialFingerprints"]
                .get("proofgateWasmChangeId/v1")
                .is_none());
            let location = &result["locations"][0]["physicalLocation"];
            assert_eq!(
                result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
                location["artifactLocation"]["uri"]
            );
            let uri = location["artifactLocation"]["uri"].as_str().unwrap();
            assert!(!uri.starts_with('/') && !uri.contains(':'));
            let line = location["region"]["startLine"].as_u64().unwrap();
            assert!(line >= 1);
            let message = result["message"]["text"].as_str().unwrap();
            assert!(!message.is_empty());
            let key = (
                rule_id.to_string(),
                uri.to_string(),
                line,
                finding_id.to_string(),
            );
            if let Some(prev) = &previous {
                assert!(prev <= &key, "effective results must be sorted");
            }
            previous = Some(key);
        }
        assert_eq!((high, medium), (4, 2));
    }

    #[test]
    fn policy_sarif_waiver_demo_marks_suppressions() {
        let report = crate::policy::evaluate(
            &repo_path("examples/policy/waiver-demo.json"),
            Some(&repo_path("fixtures/vulnerable/baseline")),
            &repo_path("fixtures/vulnerable/candidate"),
            None,
            None,
            Some("2026-12-23"),
        )
        .unwrap();
        assert_eq!(report.verdict, "fail");
        assert_eq!(report.scan.findings.len(), 5);
        assert_eq!(report.scan.waived.len(), 1);
        let raw = render_policy(&report).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let run = &doc["runs"][0];
        assert_eq!(run["properties"]["effective_count"], 5);
        assert_eq!(run["properties"]["waived_count"], 1);
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 6);
        let suppressed: Vec<&serde_json::Value> = results
            .iter()
            .filter(|r| r.get("suppressions").is_some())
            .collect();
        assert_eq!(suppressed.len(), 1);
        let waived = suppressed[0];
        assert_eq!(waived["ruleId"], "upgrade-unprotected");
        assert_eq!(waived["ruleIndex"], 0);
        assert_eq!(waived["level"], "error");
        assert_eq!(waived["properties"]["policy"], "waived");
        assert_eq!(waived["properties"]["severity"], "high");
        assert_eq!(waived["properties"]["waiverIndex"], 0);
        assert_eq!(waived["properties"]["expires"], "2027-12-31");
        let suppressions = waived["suppressions"].as_array().unwrap();
        assert_eq!(suppressions.len(), 1);
        assert_eq!(suppressions[0]["kind"], "external");
        assert_eq!(suppressions[0]["status"], "accepted");
        assert_eq!(
            suppressions[0]["justification"],
            "Demo waiver: shows an explicit, auditable suppression; the other five hazards still fail the gate"
        );
        for result in results {
            if result.get("suppressions").is_none() {
                assert_eq!(result["properties"]["policy"], "effective");
                assert!(result["properties"].get("waiverIndex").is_none());
                assert!(result["properties"].get("expires").is_none());
            }
        }

        // A waiver without an expiry emits `expires: null`, never omits it.
        let mut no_expiry = report.clone();
        no_expiry.scan.waived[0].expires = None;
        let raw_null = render_policy(&no_expiry).unwrap();
        let doc_null: serde_json::Value = serde_json::from_str(&raw_null).unwrap();
        let waived_null = doc_null["runs"][0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r.get("suppressions").is_some())
            .unwrap();
        assert!(waived_null["properties"]
            .as_object()
            .unwrap()
            .contains_key("expires"));
        assert!(waived_null["properties"]["expires"].is_null());
    }

    #[test]
    fn policy_sarif_expired_waiver_has_no_suppressions() {
        let report = crate::policy::evaluate(
            &repo_path("examples/policy/waiver-demo.json"),
            Some(&repo_path("fixtures/vulnerable/baseline")),
            &repo_path("fixtures/vulnerable/candidate"),
            None,
            None,
            Some("2028-01-01"),
        )
        .unwrap();
        assert_eq!(report.verdict, "fail");
        assert_eq!(report.scan.waived.len(), 0);
        assert_eq!(report.expired_waivers.len(), 1);
        let raw = render_policy(&report).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let run = &doc["runs"][0];
        assert_eq!(run["properties"]["effective_count"], 6);
        assert_eq!(run["properties"]["waived_count"], 0);
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 6);
        for result in results {
            assert!(result.get("suppressions").is_none());
            assert_eq!(result["properties"]["policy"], "effective");
        }
    }

    #[test]
    fn policy_sarif_includes_wasm_changes_with_logical_locations() {
        let report = crate::policy::evaluate(
            &repo_path("examples/policy/strict.json"),
            Some(&repo_path("fixtures/remediated/baseline")),
            &repo_path("fixtures/remediated/candidate"),
            Some(&repo_path("contracts/prebuilt/registry-timelock.wasm")),
            Some(&repo_path("contracts/prebuilt/registry.wasm")),
            Some("2026-12-23"),
        )
        .unwrap();
        assert_eq!(report.verdict, "fail");
        assert!(report.scan.findings.is_empty());
        let changes = report.wasm.as_ref().unwrap().changes.len();
        assert_eq!(changes, 7);
        let raw = render_policy(&report).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let run = &doc["runs"][0];
        assert_eq!(run["properties"]["effective_count"], 0);
        assert_eq!(run["properties"]["wasm_change_count"], 7);
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 7);
        let mut previous: Option<(String, String, String)> = None;
        for result in results {
            let rule_id = result["ruleId"].as_str().unwrap();
            let index = result["ruleIndex"].as_u64().unwrap();
            assert!((10..=19).contains(&index), "wasm ruleIndex {index}");
            assert_eq!(wasm_rule_index(rule_id), Some(index as usize));
            assert_eq!(result["level"], "error");
            assert_eq!(result["properties"]["policy"], "wasm");
            assert_eq!(result["properties"]["severity"], "high");
            assert!(result["properties"].get("findingId").is_none());
            assert!(result["properties"].get("waiverIndex").is_none());
            assert!(result.get("suppressions").is_none());
            assert!(result["locations"][0].get("physicalLocation").is_none());
            let subject = result["locations"][0]["logicalLocations"][0]["fullyQualifiedName"]
                .as_str()
                .unwrap();
            assert!(!subject.is_empty());
            let change_id = result["properties"]["wasmChangeId"].as_str().unwrap();
            assert_eq!(
                result["partialFingerprints"]["proofgateWasmChangeId/v1"],
                change_id
            );
            assert!(result["partialFingerprints"]
                .get("proofgateFindingId/v1")
                .is_none());
            let message = result["message"]["text"].as_str().unwrap();
            assert!(
                message.starts_with(&format!("`{subject}`: ")),
                "wasm message must start with subject: {message}"
            );
            let key = (
                rule_id.to_string(),
                subject.to_string(),
                message.to_string(),
            );
            if let Some(prev) = &previous {
                assert!(prev <= &key, "wasm results must be sorted");
            }
            previous = Some(key);
        }
    }

    #[test]
    fn policy_sarif_omits_ignored_findings() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("policy.json");
        std::fs::write(
            &config,
            r#"{"schema_version":"proofgate-policy/1","fail_on":"medium","rules":{"upgrade-unprotected":"off"}}"#,
        )
        .unwrap();
        let report = crate::policy::evaluate(
            &config,
            Some(&repo_path("fixtures/vulnerable/baseline")),
            &repo_path("fixtures/vulnerable/candidate"),
            None,
            None,
            Some("2026-12-23"),
        )
        .unwrap();
        assert_eq!(report.scan.findings.len(), 5);
        assert_eq!(report.scan.ignored.len(), 1);
        let ignored_id = report.scan.ignored[0].finding.id.clone();
        let raw = render_policy(&report).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let run = &doc["runs"][0];
        assert_eq!(run["properties"]["effective_count"], 5);
        assert_eq!(run["properties"]["ignored_count"], 1);
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 5);
        assert!(!results.iter().any(|r| {
            r["properties"]["findingId"] == ignored_id || r["properties"]["policy"] == "ignored"
        }));
    }
}
