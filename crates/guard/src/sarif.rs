//! SARIF 2.1.0 rendering of a `guard scan` report.
//!
//! The document is deterministic: no timestamps, no absolute paths and results
//! sorted by `(rule, file, line, id)`. It carries no on-chain or runner state.

use anyhow::{bail, Result};
use serde::Serialize;

use crate::report::{Finding, Report, Severity, TOOL_VERSION};

/// SARIF schema URL emitted in `$schema`.
pub const SARIF_SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
/// SARIF format version emitted in `version`.
pub const SARIF_VERSION: &str = "2.1.0";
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

/// All nine scanner rules in the documented catalogue order. `ruleIndex` in
/// every result is the index into this table.
pub const RULES: [RuleMeta; 9] = [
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
];

/// Index of a rule id in [`RULES`], or `None` when the id is unknown.
pub fn rule_index(id: &str) -> Option<usize> {
    RULES.iter().position(|r| r.id == id)
}

/// True when `id` is one of the nine documented rule ids.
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

fn cmp_finding(a: &Finding, b: &Finding) -> std::cmp::Ordering {
    (&a.rule, &a.file, a.line, &a.id).cmp(&(&b.rule, &b.file, b.line, &b.id))
}

/// Render a scan report as a deterministic SARIF 2.1.0 JSON document.
pub fn render(report: &Report) -> Result<String> {
    let mut rules = Vec::with_capacity(RULES.len());
    for meta in RULES.iter() {
        rules.push(Rule {
            id: meta.id,
            name: meta.id,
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
        });
    }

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
        assert_eq!(rules.len(), 9);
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
            9
        );
    }
}
