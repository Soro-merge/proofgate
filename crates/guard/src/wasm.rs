//! Compiled-wasm interface inspection and compatibility diffing (E5).
//!
//! Honest scope: this module decodes the `contractspecv0` custom section (the
//! contract's exported functions, public UDTs and events) and the
//! `contractmetav0` / `contractenvmetav0` build metadata from a compiled
//! Soroban wasm. It deliberately does **not** claim storage-layout recovery:
//! the internal storage-key enum (`DataKey`) is not exported in the spec and
//! its discriminants and value types are erased in wasm. Only public UDTs
//! reachable from exported functions can be decoded and compared; anything not
//! reachable from the exported ABI stays invisible. Data-section strings are
//! reported only as *candidate* storage-key names. See
//! `docs/research/wasm-storage-layout.md` for the full findings.
//!
//! Storage-key diff (public UDTs): public UDT changes get storage-aware
//! classification because a public `#[contracttype]` enum/union reachable from
//! the exported ABI can also be used as a storage key (whatever it is named,
//! e.g. `VotesStorageKey`, not just `DataKey`):
//! - Non-error public enums (`enums`): reorder, removal, rename or discriminant
//!   value change (anything not append-only) raises a high `storage-key-drift`
//!   finding; stored entries keyed by the enum may no longer decode. An
//!   append-only extension at the end stays compatible as low
//!   `wasm-type-extended` (existing discriminants unchanged).
//! - Public unions (data-carrying enums): any case name/order/type-shape change
//!   raises a high `storage-key-type-changed` finding; if the union is used as a
//!   storage key, stored values may no longer decode.
//! - Error enums (`error_enums`, `#[contracterror]`): changes keep high
//!   `wasm-type-changed` (append-only stays low `wasm-type-extended`), but the
//!   wording refers to error codes returned by the contract, never to stored
//!   values or storage discriminants.
//! - Structs: field changes keep high `wasm-type-changed` with their existing
//!   wording.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::report::{sha256_hex, Severity, TOOL_VERSION};

pub const INSPECT_SCHEMA: &str = "guard-wasm-inspect/1";
pub const DIFF_SCHEMA: &str = "guard-wasm-diff/1";

/// Constant, honest statement of what this analysis can and cannot establish.
pub const LIMITATIONS: &[&str] = &[
    "Decodes only the contractspecv0, contractmetav0 and contractenvmetav0 custom sections; code-section semantics are not analysed.",
    "Storage layout is NOT recovered: the internal storage-key enum is absent from the spec and its discriminants and value types are erased in wasm.",
    "data_strings and storage_key_candidates are heuristics: pooled string literals over-split compound CamelCase names and may include non-key identifiers; absence is not evidence of absence.",
    "Doc strings, lib names and build metadata are reported as-is and never affect compatibility verdicts.",
    "Only the exported public interface is compared; runtime behaviour, authorisation and storage-value compatibility are not verified here.",
    "wasm diff storage-key rules (storage-key-drift, storage-key-type-changed) apply only to public UDTs reachable from exported functions; an internal storage-key enum (DataKey) that is not exported is neither recovered nor compared.",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub doc: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunctionSpec {
    pub name: String,
    pub doc: String,
    pub inputs: Vec<FieldSpec>,
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructSpec {
    pub name: String,
    pub doc: String,
    pub fields: Vec<FieldSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumCaseSpec {
    pub name: String,
    pub value: u32,
    pub doc: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumSpec {
    pub name: String,
    pub doc: String,
    pub cases: Vec<EnumCaseSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnionCaseSpec {
    pub name: String,
    pub doc: String,
    /// Empty for a void case.
    pub types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnionSpec {
    pub name: String,
    pub doc: String,
    pub cases: Vec<UnionCaseSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventParamSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    /// "data" or "topic".
    pub location: String,
    pub doc: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventSpec {
    pub name: String,
    pub doc: String,
    pub prefix_topics: Vec<String>,
    pub params: Vec<EventParamSpec>,
    pub data_format: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvMeta {
    pub protocol: u32,
    pub pre_release: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WasmInterface {
    pub schema_version: String,
    pub tool_version: String,
    pub wasm_sha256: String,
    pub wasm_size: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env_meta: Option<EnvMeta>,
    pub metadata: BTreeMap<String, String>,
    pub functions: Vec<FunctionSpec>,
    pub structs: Vec<StructSpec>,
    pub unions: Vec<UnionSpec>,
    pub enums: Vec<EnumSpec>,
    pub error_enums: Vec<EnumSpec>,
    pub events: Vec<EventSpec>,
    pub data_strings: Vec<String>,
    pub storage_key_candidates: Vec<String>,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterfaceChange {
    pub id: String,
    pub rule: String,
    pub severity: Severity,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WasmDiff {
    pub schema_version: String,
    pub tool_version: String,
    pub baseline_sha256: String,
    pub candidate_sha256: String,
    pub changes: Vec<InterfaceChange>,
    /// "fail" when any change is high severity, else "pass".
    pub verdict: String,
}

// ---------------------------------------------------------------------------
// wasm container parsing
// ---------------------------------------------------------------------------

struct Section<'a> {
    id: u8,
    payload: &'a [u8],
}

fn read_leb(bytes: &[u8], pos: &mut usize) -> Result<u32> {
    let mut result: u32 = 0;
    let mut shift = 0u32;
    loop {
        let byte = *bytes
            .get(*pos)
            .ok_or_else(|| anyhow!("unexpected end of wasm while reading a length"))?;
        *pos += 1;
        if shift >= 32 {
            bail!("wasm length prefix is too long");
        }
        result |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
    }
}

fn parse_sections(data: &[u8]) -> Result<Vec<Section<'_>>> {
    if data.len() < 8 || &data[..4] != b"\0asm" {
        bail!("not a wasm binary (missing \\0asm magic)");
    }
    if data[4..8] != [1, 0, 0, 0] {
        bail!("unsupported wasm binary version (only version 1 is supported)");
    }
    let mut sections = Vec::new();
    let mut i = 8usize;
    while i < data.len() {
        let id = data[i];
        i += 1;
        let size = read_leb(data, &mut i)? as usize;
        let end = i
            .checked_add(size)
            .filter(|end| *end <= data.len())
            .ok_or_else(|| anyhow!("wasm section {id} extends past the end of the file"))?;
        sections.push(Section {
            id,
            payload: &data[i..end],
        });
        i = end;
    }
    Ok(sections)
}

fn custom_section_name(payload: &[u8]) -> Result<(String, usize)> {
    let mut pos = 0;
    let len = read_leb(payload, &mut pos)? as usize;
    let end = pos
        .checked_add(len)
        .filter(|end| *end <= payload.len())
        .ok_or_else(|| anyhow!("custom section name extends past the section end"))?;
    let name = String::from_utf8_lossy(&payload[pos..end]).into_owned();
    Ok((name, end))
}

// ---------------------------------------------------------------------------
// XDR spec decoding
// ---------------------------------------------------------------------------

fn read_u32_be(body: &[u8], pos: &mut usize) -> Result<u32> {
    let end = pos
        .checked_add(4)
        .filter(|end| *end <= body.len())
        .ok_or_else(|| anyhow!("unexpected end of contractspecv0 at offset {}", *pos))?;
    let value = u32::from_be_bytes([body[*pos], body[*pos + 1], body[*pos + 2], body[*pos + 3]]);
    *pos = end;
    Ok(value)
}

fn read_xdr_string(body: &[u8], pos: &mut usize) -> Result<String> {
    let len = read_u32_be(body, pos)? as usize;
    let start = *pos;
    let end = start
        .checked_add(len)
        .filter(|end| *end <= body.len())
        .ok_or_else(|| anyhow!("XDR string of length {len} extends past the section end"))?;
    let text = String::from_utf8_lossy(&body[start..end]).into_owned();
    let pad = (4 - (len % 4)) % 4;
    let next = end
        .checked_add(pad)
        .filter(|next| *next <= body.len())
        .ok_or_else(|| anyhow!("XDR string padding extends past the section end"))?;
    *pos = next;
    Ok(text)
}

/// Decode one `SCSpecTypeDef` into a canonical human-readable type string.
fn decode_type(body: &[u8], pos: &mut usize) -> Result<String> {
    let discriminant = read_u32_be(body, pos)?;
    let text = match discriminant {
        0 => "Val".to_string(),
        1 => "Bool".to_string(),
        2 => "Void".to_string(),
        3 => "Error".to_string(),
        4 => "U32".to_string(),
        5 => "I32".to_string(),
        6 => "U64".to_string(),
        7 => "I64".to_string(),
        8 => "Timepoint".to_string(),
        9 => "Duration".to_string(),
        10 => "U128".to_string(),
        11 => "I128".to_string(),
        12 => "U256".to_string(),
        13 => "I256".to_string(),
        14 => "Bytes".to_string(),
        16 => "String".to_string(),
        17 => "Symbol".to_string(),
        19 => "Address".to_string(),
        20 => "MuxedAddress".to_string(),
        1000 => format!("Option<{}>", decode_type(body, pos)?),
        1001 => {
            let ok = decode_type(body, pos)?;
            let err = decode_type(body, pos)?;
            format!("Result<{ok},{err}>")
        }
        1002 => format!("Vec<{}>", decode_type(body, pos)?),
        1004 => {
            let key = decode_type(body, pos)?;
            let value = decode_type(body, pos)?;
            format!("Map<{key},{value}>")
        }
        1005 => {
            let count = read_u32_be(body, pos)?;
            let mut parts = Vec::new();
            for _ in 0..count {
                parts.push(decode_type(body, pos)?);
            }
            format!("Tuple<{}>", parts.join(","))
        }
        1006 => format!("BytesN<{}>", read_u32_be(body, pos)?),
        2000 => format!("Udt({})", read_xdr_string(body, pos)?),
        other => bail!(
            "unknown SCSpecType discriminant {other} at spec offset {}",
            *pos - 4
        ),
    };
    Ok(text)
}

#[derive(Default)]
struct DecodedSpec {
    functions: Vec<FunctionSpec>,
    structs: Vec<StructSpec>,
    unions: Vec<UnionSpec>,
    enums: Vec<EnumSpec>,
    error_enums: Vec<EnumSpec>,
    events: Vec<EventSpec>,
}

fn decode_enum(body: &[u8], pos: &mut usize, doc: String, name: String) -> Result<EnumSpec> {
    let count = read_u32_be(body, pos)?;
    let mut cases = Vec::new();
    for _ in 0..count {
        let case_doc = read_xdr_string(body, pos)?;
        let case_name = read_xdr_string(body, pos)?;
        let value = read_u32_be(body, pos)?;
        cases.push(EnumCaseSpec {
            name: case_name,
            value,
            doc: case_doc,
        });
    }
    Ok(EnumSpec { name, doc, cases })
}

fn decode_spec(body: &[u8]) -> Result<DecodedSpec> {
    let mut out = DecodedSpec::default();
    let mut pos = 0usize;
    while pos < body.len() {
        let kind_offset = pos;
        let kind = read_u32_be(body, &mut pos)?;
        match kind {
            0 => {
                let doc = read_xdr_string(body, &mut pos)?;
                let name = read_xdr_string(body, &mut pos)?;
                let input_count = read_u32_be(body, &mut pos)?;
                let mut inputs = Vec::new();
                for _ in 0..input_count {
                    let arg_doc = read_xdr_string(body, &mut pos)?;
                    let arg_name = read_xdr_string(body, &mut pos)?;
                    let ty = decode_type(body, &mut pos)?;
                    inputs.push(FieldSpec {
                        name: arg_name,
                        ty,
                        doc: arg_doc,
                    });
                }
                let output_count = read_u32_be(body, &mut pos)?;
                let mut outputs = Vec::new();
                for _ in 0..output_count {
                    outputs.push(decode_type(body, &mut pos)?);
                }
                out.functions.push(FunctionSpec {
                    name,
                    doc,
                    inputs,
                    outputs,
                });
            }
            1 => {
                let doc = read_xdr_string(body, &mut pos)?;
                let _lib = read_xdr_string(body, &mut pos)?;
                let name = read_xdr_string(body, &mut pos)?;
                let field_count = read_u32_be(body, &mut pos)?;
                let mut fields = Vec::new();
                for _ in 0..field_count {
                    let field_doc = read_xdr_string(body, &mut pos)?;
                    let field_name = read_xdr_string(body, &mut pos)?;
                    let ty = decode_type(body, &mut pos)?;
                    fields.push(FieldSpec {
                        name: field_name,
                        ty,
                        doc: field_doc,
                    });
                }
                out.structs.push(StructSpec { name, doc, fields });
            }
            2 => {
                let doc = read_xdr_string(body, &mut pos)?;
                let _lib = read_xdr_string(body, &mut pos)?;
                let name = read_xdr_string(body, &mut pos)?;
                let case_count = read_u32_be(body, &mut pos)?;
                let mut cases = Vec::new();
                for _ in 0..case_count {
                    let case_kind = read_u32_be(body, &mut pos)?;
                    match case_kind {
                        0 => {
                            let case_doc = read_xdr_string(body, &mut pos)?;
                            let case_name = read_xdr_string(body, &mut pos)?;
                            cases.push(UnionCaseSpec {
                                name: case_name,
                                doc: case_doc,
                                types: Vec::new(),
                            });
                        }
                        1 => {
                            let case_doc = read_xdr_string(body, &mut pos)?;
                            let case_name = read_xdr_string(body, &mut pos)?;
                            let type_count = read_u32_be(body, &mut pos)?;
                            let mut types = Vec::new();
                            for _ in 0..type_count {
                                types.push(decode_type(body, &mut pos)?);
                            }
                            cases.push(UnionCaseSpec {
                                name: case_name,
                                doc: case_doc,
                                types,
                            });
                        }
                        other => bail!(
                            "unknown SCSpecUDTUnionCaseV0Kind discriminant {other} at spec offset {}",
                            pos - 4
                        ),
                    }
                }
                out.unions.push(UnionSpec { name, doc, cases });
            }
            3 => {
                let doc = read_xdr_string(body, &mut pos)?;
                let _lib = read_xdr_string(body, &mut pos)?;
                let name = read_xdr_string(body, &mut pos)?;
                let decoded = decode_enum(body, &mut pos, doc, name)?;
                out.enums.push(decoded);
            }
            4 => {
                let doc = read_xdr_string(body, &mut pos)?;
                let _lib = read_xdr_string(body, &mut pos)?;
                let name = read_xdr_string(body, &mut pos)?;
                let decoded = decode_enum(body, &mut pos, doc, name)?;
                out.error_enums.push(decoded);
            }
            5 => {
                let doc = read_xdr_string(body, &mut pos)?;
                let _lib = read_xdr_string(body, &mut pos)?;
                let name = read_xdr_string(body, &mut pos)?;
                let prefix_count = read_u32_be(body, &mut pos)?;
                let mut prefix_topics = Vec::new();
                for _ in 0..prefix_count {
                    prefix_topics.push(read_xdr_string(body, &mut pos)?);
                }
                let param_count = read_u32_be(body, &mut pos)?;
                let mut params = Vec::new();
                for _ in 0..param_count {
                    let param_doc = read_xdr_string(body, &mut pos)?;
                    let param_name = read_xdr_string(body, &mut pos)?;
                    let ty = decode_type(body, &mut pos)?;
                    let location = read_u32_be(body, &mut pos)?;
                    params.push(EventParamSpec {
                        name: param_name,
                        ty,
                        location: if location == 1 { "topic" } else { "data" }.to_string(),
                        doc: param_doc,
                    });
                }
                let data_format = read_u32_be(body, &mut pos)?;
                out.events.push(EventSpec {
                    name,
                    doc,
                    prefix_topics,
                    params,
                    data_format,
                });
            }
            other => {
                bail!("unknown SCSpecEntryKind discriminant {other} at spec offset {kind_offset}")
            }
        }
    }
    Ok(out)
}

fn decode_meta(body: &[u8]) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut pos = 0usize;
    while pos < body.len() {
        let kind = read_u32_be(body, &mut pos)?;
        if kind != 0 {
            bail!("unsupported SCMetaEntry kind {kind} in contractmetav0");
        }
        let key = read_xdr_string(body, &mut pos)?;
        let value = read_xdr_string(body, &mut pos)?;
        out.insert(key, value);
    }
    Ok(out)
}

fn decode_env_meta(body: &[u8]) -> Result<EnvMeta> {
    let mut pos = 0usize;
    let kind = read_u32_be(body, &mut pos)?;
    if kind != 0 {
        bail!("unsupported SCEnvMetaEntry kind {kind} in contractenvmetav0");
    }
    let protocol = read_u32_be(body, &mut pos)?;
    let pre_release = read_u32_be(body, &mut pos)?;
    Ok(EnvMeta {
        protocol,
        pre_release,
    })
}

// ---------------------------------------------------------------------------
// heuristic data-section symbol candidates
// ---------------------------------------------------------------------------

fn extract_data_strings(payload: &[u8]) -> Vec<String> {
    let mut out = BTreeSet::new();
    let mut current = String::new();
    for &byte in payload {
        let ch = byte as char;
        if ch.is_ascii_alphabetic() || ch == '_' {
            current.push(ch);
        } else if ch.is_ascii_digit() {
            // Leading digits (for example a preceding 0x31 length byte that
            // renders as '1') are not part of a symbol; digits inside a name
            // (Attester1) are kept.
            if !current.is_empty() {
                current.push(ch);
            }
        } else if current.len() >= 3 {
            out.insert(std::mem::take(&mut current));
        } else {
            current.clear();
        }
    }
    if current.len() >= 3 {
        out.insert(current);
    }
    out.into_iter().collect()
}

/// Split pooled identifier text at camelCase / letter-digit boundaries.
///
/// This is a heuristic: compound names such as `DelayLedgers` split into
/// `Delay` + `Ledgers` because the pool carries no boundaries.
pub fn split_candidates(raw: &str) -> Vec<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    for (index, &ch) in chars.iter().enumerate() {
        if index > 0 {
            let previous = chars[index - 1];
            let boundary = ch.is_ascii_uppercase()
                && (previous.is_ascii_lowercase() || previous.is_ascii_digit());
            if boundary && !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        }
        current.push(ch);
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens.retain(|token| token.len() >= 2);
    tokens
}

// ---------------------------------------------------------------------------
// inspect / diff
// ---------------------------------------------------------------------------

fn inspect_bytes(data: &[u8]) -> Result<WasmInterface> {
    let sections = parse_sections(data)?;
    let mut spec_body: Option<&[u8]> = None;
    let mut env_meta: Option<EnvMeta> = None;
    let mut metadata = BTreeMap::new();
    let mut data_strings = BTreeSet::new();

    for section in &sections {
        if section.id == 11 {
            for raw in extract_data_strings(section.payload) {
                data_strings.insert(raw);
            }
            continue;
        }
        if section.id != 0 {
            continue;
        }
        let (name, body_start) = custom_section_name(section.payload)?;
        let body = &section.payload[body_start..];
        match name.as_str() {
            "contractspecv0" => spec_body = Some(body),
            "contractmetav0" => {
                for (key, value) in decode_meta(body)? {
                    metadata.insert(key, value);
                }
            }
            "contractenvmetav0" => {
                env_meta = Some(decode_env_meta(body).context("decoding contractenvmetav0")?);
            }
            _ => {}
        }
    }

    let spec_body = spec_body.ok_or_else(|| {
        anyhow!(
            "no contractspecv0 custom section found; this wasm was built without a contract spec or the spec was stripped"
        )
    })?;
    let mut spec = decode_spec(spec_body).context("decoding contractspecv0")?;
    spec.functions.sort_by(|a, b| a.name.cmp(&b.name));
    spec.structs.sort_by(|a, b| a.name.cmp(&b.name));
    spec.unions.sort_by(|a, b| a.name.cmp(&b.name));
    spec.enums.sort_by(|a, b| a.name.cmp(&b.name));
    spec.error_enums.sort_by(|a, b| a.name.cmp(&b.name));

    let data_strings: Vec<String> = data_strings.into_iter().collect();
    let candidate_set: BTreeSet<String> = data_strings
        .iter()
        .flat_map(|raw| split_candidates(raw))
        .collect();

    Ok(WasmInterface {
        schema_version: INSPECT_SCHEMA.to_string(),
        tool_version: TOOL_VERSION.to_string(),
        wasm_sha256: sha256_hex(data),
        wasm_size: data.len(),
        env_meta,
        metadata,
        functions: spec.functions,
        structs: spec.structs,
        unions: spec.unions,
        enums: spec.enums,
        error_enums: spec.error_enums,
        events: spec.events,
        data_strings,
        storage_key_candidates: candidate_set.into_iter().collect(),
        limitations: LIMITATIONS.iter().map(|s| s.to_string()).collect(),
    })
}

fn render_fields(fields: &[FieldSpec]) -> String {
    let parts: Vec<String> = fields
        .iter()
        .map(|field| format!("{}: {}", field.name, field.ty))
        .collect();
    format!("[{}]", parts.join(", "))
}

fn render_enum_cases(cases: &[EnumCaseSpec]) -> String {
    let parts: Vec<String> = cases
        .iter()
        .map(|case| format!("{}={}", case.name, case.value))
        .collect();
    format!("[{}]", parts.join(", "))
}

fn render_union_cases(cases: &[UnionCaseSpec]) -> String {
    let parts: Vec<String> = cases
        .iter()
        .map(|case| {
            if case.types.is_empty() {
                case.name.clone()
            } else {
                format!("{}({})", case.name, case.types.join(","))
            }
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

fn render_event_params(params: &[EventParamSpec]) -> String {
    let parts: Vec<String> = params
        .iter()
        .map(|param| format!("{}: {}@{}", param.name, param.ty, param.location))
        .collect();
    format!("[{}]", parts.join(", "))
}

fn non_doc_fields(fields: &[FieldSpec]) -> Vec<(&str, &str)> {
    fields
        .iter()
        .map(|field| (field.name.as_str(), field.ty.as_str()))
        .collect()
}

struct ChangeLog {
    changes: Vec<InterfaceChange>,
    counters: BTreeMap<String, usize>,
}

impl ChangeLog {
    fn new() -> Self {
        Self {
            changes: Vec::new(),
            counters: BTreeMap::new(),
        }
    }

    fn push(&mut self, rule: &str, severity: Severity, subject: &str, message: String) {
        let counter = self.counters.entry(rule.to_string()).or_insert(0);
        *counter += 1;
        self.changes.push(InterfaceChange {
            id: format!("{rule}-{counter}"),
            rule: rule.to_string(),
            severity,
            subject: subject.to_string(),
            message,
        });
    }
}

fn diff_functions(baseline: &[FunctionSpec], candidate: &[FunctionSpec], log: &mut ChangeLog) {
    for base_fn in baseline {
        if base_fn.name == "__constructor" {
            continue;
        }
        let Some(cand_fn) = candidate.iter().find(|f| f.name == base_fn.name) else {
            log.push(
                "wasm-entrypoint-removed",
                Severity::High,
                &base_fn.name,
                format!(
                    "`{}` is in the baseline spec but missing from the candidate; existing callers break",
                    base_fn.name
                ),
            );
            continue;
        };
        let base_inputs = non_doc_fields(&base_fn.inputs);
        let cand_inputs = non_doc_fields(&cand_fn.inputs);
        if base_inputs != cand_inputs || base_fn.outputs != cand_fn.outputs {
            let mut parts = Vec::new();
            if base_inputs != cand_inputs {
                parts.push(format!(
                    "inputs changed from {} to {}",
                    render_fields(&base_fn.inputs),
                    render_fields(&cand_fn.inputs)
                ));
            }
            if base_fn.outputs != cand_fn.outputs {
                parts.push(format!(
                    "outputs changed from [{}] to [{}]",
                    base_fn.outputs.join(", "),
                    cand_fn.outputs.join(", ")
                ));
            }
            log.push(
                "wasm-entrypoint-signature-changed",
                Severity::High,
                &base_fn.name,
                format!("`{}` {}", base_fn.name, parts.join("; ")),
            );
        }
    }
    for cand_fn in candidate {
        if cand_fn.name == "__constructor" {
            continue;
        }
        if !baseline.iter().any(|f| f.name == cand_fn.name) {
            log.push(
                "wasm-entrypoint-added",
                Severity::Low,
                &cand_fn.name,
                format!("`{}` is new in the candidate", cand_fn.name),
            );
        }
    }
}

fn diff_types(base: &WasmInterface, cand: &WasmInterface, log: &mut ChangeLog) {
    for base_struct in &base.structs {
        let subject = &base_struct.name;
        match cand.structs.iter().find(|s| s.name == base_struct.name) {
            None => {
                if cand.has_type(subject) {
                    log.push(
                        "wasm-type-changed",
                        Severity::High,
                        subject,
                        format!("`{subject}` changed kind from struct to another UDT kind"),
                    );
                } else {
                    log.push(
                        "wasm-type-removed",
                        Severity::High,
                        subject,
                        format!("public struct `{subject}` is in the baseline spec but missing from the candidate"),
                    );
                }
            }
            Some(cand_struct) => {
                if non_doc_fields(&base_struct.fields) != non_doc_fields(&cand_struct.fields) {
                    log.push(
                        "wasm-type-changed",
                        Severity::High,
                        subject,
                        format!(
                            "struct `{subject}` fields changed from {} to {}",
                            render_fields(&base_struct.fields),
                            render_fields(&cand_struct.fields)
                        ),
                    );
                }
            }
        }
    }
    for base_union in &base.unions {
        let subject = &base_union.name;
        let key = |cases: &[UnionCaseSpec]| -> Vec<(String, Vec<String>)> {
            cases
                .iter()
                .map(|case| (case.name.clone(), case.types.clone()))
                .collect()
        };
        match cand.unions.iter().find(|u| u.name == base_union.name) {
            None => {
                if cand.has_type(subject) {
                    log.push(
                        "wasm-type-changed",
                        Severity::High,
                        subject,
                        format!("`{subject}` changed kind from union to another UDT kind"),
                    );
                } else {
                    log.push(
                        "wasm-type-removed",
                        Severity::High,
                        subject,
                        format!("public union `{subject}` is in the baseline spec but missing from the candidate"),
                    );
                }
            }
            Some(cand_union) => {
                if key(&base_union.cases) != key(&cand_union.cases) {
                    log.push(
                        "storage-key-type-changed",
                        Severity::High,
                        subject,
                        format!(
                            "public UDT union `{subject}` is reachable from the exported ABI; its cases changed from {} to {}; if this union is used as a storage key, stored values may no longer decode",
                            render_union_cases(&base_union.cases),
                            render_union_cases(&cand_union.cases)
                        ),
                    );
                }
            }
        }
    }
    // Non-error public enums are storage-key candidates: any non-append change
    // (reorder, removal, rename, discriminant value change, kind change) is a
    // high storage-key-drift; append-only extension stays compatible low.
    for base_enum in &base.enums {
        let subject = &base_enum.name;
        let key = |cases: &[EnumCaseSpec]| -> Vec<(String, u32)> {
            cases
                .iter()
                .map(|case| (case.name.clone(), case.value))
                .collect()
        };
        match cand.enums.iter().find(|e| e.name == base_enum.name) {
            None => {
                if cand.has_type(subject) {
                    log.push(
                        "storage-key-drift",
                        Severity::High,
                        subject,
                        format!(
                            "public UDT enum `{subject}` is a storage-key candidate; it changed kind from enum to another UDT kind and stored entries keyed by this enum may no longer decode"
                        ),
                    );
                } else {
                    log.push(
                        "wasm-type-removed",
                        Severity::High,
                        subject,
                        format!("public enum `{subject}` is in the baseline spec but missing from the candidate"),
                    );
                }
            }
            Some(cand_enum) => {
                let base_cases = key(&base_enum.cases);
                let cand_cases = key(&cand_enum.cases);
                if base_cases == cand_cases {
                    continue;
                }
                let appended_only = cand_cases.len() > base_cases.len()
                    && cand_cases[..base_cases.len()] == base_cases[..];
                if appended_only {
                    log.push(
                        "wasm-type-extended",
                        Severity::Low,
                        subject,
                        format!(
                            "public enum `{subject}` (storage-key candidate) appended cases {} at the end (existing discriminants unchanged)",
                            render_enum_cases(&cand_enum.cases[base_cases.len()..])
                        ),
                    );
                } else {
                    log.push(
                        "storage-key-drift",
                        Severity::High,
                        subject,
                        format!(
                            "public UDT enum `{subject}` is a storage-key candidate; cases changed from {} to {}; stored entries keyed by this enum may no longer decode",
                            render_enum_cases(&base_enum.cases),
                            render_enum_cases(&cand_enum.cases)
                        ),
                    );
                }
            }
        }
    }
    // Error enums are #[contracterror] codes returned by the contract, not
    // stored discriminants; their wording must never mention storage/stored.
    for base_enum in &base.error_enums {
        let subject = &base_enum.name;
        let key = |cases: &[EnumCaseSpec]| -> Vec<(String, u32)> {
            cases
                .iter()
                .map(|case| (case.name.clone(), case.value))
                .collect()
        };
        match cand.error_enums.iter().find(|e| e.name == base_enum.name) {
            None => {
                if cand.has_type(subject) {
                    log.push(
                        "wasm-type-changed",
                        Severity::High,
                        subject,
                        format!("`{subject}` changed kind from error enum to another UDT kind"),
                    );
                } else {
                    log.push(
                        "wasm-type-removed",
                        Severity::High,
                        subject,
                        format!("public error enum `{subject}` is in the baseline spec but missing from the candidate"),
                    );
                }
            }
            Some(cand_enum) => {
                let base_cases = key(&base_enum.cases);
                let cand_cases = key(&cand_enum.cases);
                if base_cases == cand_cases {
                    continue;
                }
                let appended_only = cand_cases.len() > base_cases.len()
                    && cand_cases[..base_cases.len()] == base_cases[..];
                if appended_only {
                    log.push(
                        "wasm-type-extended",
                        Severity::Low,
                        subject,
                        format!(
                            "error enum `{subject}` appended error codes {} at the end; existing error codes unchanged",
                            render_enum_cases(&cand_enum.cases[base_cases.len()..])
                        ),
                    );
                } else {
                    log.push(
                        "wasm-type-changed",
                        Severity::High,
                        subject,
                        format!(
                            "error enum `{subject}` error codes returned by the contract changed from {} to {}",
                            render_enum_cases(&base_enum.cases),
                            render_enum_cases(&cand_enum.cases)
                        ),
                    );
                }
            }
        }
    }
    for cand_struct in &cand.structs {
        if !base.has_type(&cand_struct.name) {
            log.push(
                "wasm-type-added",
                Severity::Low,
                &cand_struct.name,
                format!(
                    "public struct `{}` is new in the candidate",
                    cand_struct.name
                ),
            );
        }
    }
    for cand_union in &cand.unions {
        if !base.has_type(&cand_union.name) {
            log.push(
                "wasm-type-added",
                Severity::Low,
                &cand_union.name,
                format!("public union `{}` is new in the candidate", cand_union.name),
            );
        }
    }
    for (list_cand, kind) in [(&cand.enums, "enum"), (&cand.error_enums, "error enum")] {
        for cand_enum in list_cand {
            if !base.has_type(&cand_enum.name) {
                log.push(
                    "wasm-type-added",
                    Severity::Low,
                    &cand_enum.name,
                    format!("public {kind} `{}` is new in the candidate", cand_enum.name),
                );
            }
        }
    }
}

fn event_param_key(params: &[EventParamSpec]) -> Vec<(String, String, String)> {
    params
        .iter()
        .map(|param| (param.name.clone(), param.ty.clone(), param.location.clone()))
        .collect()
}

fn diff_events(base: &[EventSpec], cand: &[EventSpec], log: &mut ChangeLog) {
    for base_event in base {
        let subject = &base_event.name;
        match cand.iter().find(|e| e.name == base_event.name) {
            None => log.push(
                "wasm-event-removed",
                Severity::High,
                subject,
                format!("event `{subject}` is in the baseline spec but missing from the candidate"),
            ),
            Some(cand_event) => {
                let same = base_event.prefix_topics == cand_event.prefix_topics
                    && event_param_key(&base_event.params) == event_param_key(&cand_event.params)
                    && base_event.data_format == cand_event.data_format;
                if !same {
                    log.push(
                        "wasm-event-changed",
                        Severity::High,
                        subject,
                        format!(
                            "event `{subject}` changed: prefix topics [{}] -> [{}], params {} -> {}, data_format {} -> {}",
                            base_event.prefix_topics.join(", "),
                            cand_event.prefix_topics.join(", "),
                            render_event_params(&base_event.params),
                            render_event_params(&cand_event.params),
                            base_event.data_format,
                            cand_event.data_format
                        ),
                    );
                }
            }
        }
    }
    for cand_event in cand {
        if !base.iter().any(|e| e.name == cand_event.name) {
            log.push(
                "wasm-event-added",
                Severity::Low,
                &cand_event.name,
                format!("event `{}` is new in the candidate", cand_event.name),
            );
        }
    }
}

impl WasmInterface {
    fn has_type(&self, name: &str) -> bool {
        self.structs.iter().any(|s| s.name == name)
            || self.unions.iter().any(|u| u.name == name)
            || self.enums.iter().any(|e| e.name == name)
            || self.error_enums.iter().any(|e| e.name == name)
    }
}

fn diff_interfaces(base: &WasmInterface, cand: &WasmInterface) -> WasmDiff {
    let mut log = ChangeLog::new();
    diff_functions(&base.functions, &cand.functions, &mut log);
    diff_types(base, cand, &mut log);
    diff_events(&base.events, &cand.events, &mut log);
    log.changes
        .sort_by(|a, b| (&a.rule, &a.subject, &a.message).cmp(&(&b.rule, &b.subject, &b.message)));
    let failing = log
        .changes
        .iter()
        .any(|change| matches!(change.severity, Severity::High));
    WasmDiff {
        schema_version: DIFF_SCHEMA.to_string(),
        tool_version: TOOL_VERSION.to_string(),
        baseline_sha256: base.wasm_sha256.clone(),
        candidate_sha256: cand.wasm_sha256.clone(),
        changes: log.changes,
        verdict: if failing { "fail" } else { "pass" }.to_string(),
    }
}

/// Inspect a compiled Soroban wasm: public interface, metadata and heuristic
/// storage-key candidates.
pub fn inspect(path: &Path) -> Result<WasmInterface> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    inspect_bytes(&data).with_context(|| format!("inspecting {}", path.display()))
}

/// Diff the exported interfaces of two compiled Soroban wasms.
///
/// The baseline is treated as already deployed; the candidate as the proposed
/// code. Any high-severity change makes the verdict `fail`.
pub fn diff(baseline: &Path, candidate: &Path) -> Result<WasmDiff> {
    let base_data =
        std::fs::read(baseline).with_context(|| format!("reading {}", baseline.display()))?;
    let cand_data =
        std::fs::read(candidate).with_context(|| format!("reading {}", candidate.display()))?;
    let base =
        inspect_bytes(&base_data).with_context(|| format!("inspecting {}", baseline.display()))?;
    let cand =
        inspect_bytes(&cand_data).with_context(|| format!("inspecting {}", candidate.display()))?;
    Ok(diff_interfaces(&base, &cand))
}

// ---------------------------------------------------------------------------
// text rendering
// ---------------------------------------------------------------------------

fn render_fn_line(function: &FunctionSpec) -> String {
    let args: Vec<String> = function
        .inputs
        .iter()
        .map(|arg| format!("{}: {}", arg.name, arg.ty))
        .collect();
    let ret = if function.outputs.is_empty() {
        String::new()
    } else {
        format!(" -> {}", function.outputs.join(", "))
    };
    format!("{}({}){}", function.name, args.join(", "), ret)
}

pub fn render_inspect_text(info: &WasmInterface) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "guard {} | wasm inspect | sha256={} | {} bytes\n",
        info.tool_version, info.wasm_sha256, info.wasm_size
    ));
    if let Some(meta) = &info.env_meta {
        out.push_str(&format!(
            "env: protocol={} pre_release={}\n",
            meta.protocol, meta.pre_release
        ));
    }
    if !info.metadata.is_empty() {
        let pairs: Vec<String> = info
            .metadata
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        out.push_str(&format!("metadata: {}\n", pairs.join(", ")));
    }
    out.push_str(&format!("functions ({}):\n", info.functions.len()));
    for function in &info.functions {
        out.push_str(&format!("  {}\n", render_fn_line(function)));
    }
    if !info.structs.is_empty() {
        out.push_str(&format!("structs ({}):\n", info.structs.len()));
        for st in &info.structs {
            out.push_str(&format!("  {} {{ {} }}\n", st.name, {
                let fields: Vec<String> = st
                    .fields
                    .iter()
                    .map(|field| format!("{}: {}", field.name, field.ty))
                    .collect();
                fields.join(", ")
            }));
        }
    }
    if !info.unions.is_empty() {
        out.push_str(&format!("unions ({}):\n", info.unions.len()));
        for union in &info.unions {
            out.push_str(&format!(
                "  {} {}\n",
                union.name,
                render_union_cases(&union.cases)
            ));
        }
    }
    if !info.enums.is_empty() {
        out.push_str(&format!("enums ({}):\n", info.enums.len()));
        for en in &info.enums {
            out.push_str(&format!("  {} {}\n", en.name, render_enum_cases(&en.cases)));
        }
    }
    if !info.error_enums.is_empty() {
        out.push_str(&format!("error_enums ({}):\n", info.error_enums.len()));
        for en in &info.error_enums {
            out.push_str(&format!("  {} {}\n", en.name, render_enum_cases(&en.cases)));
        }
    }
    if !info.events.is_empty() {
        out.push_str(&format!("events ({}):\n", info.events.len()));
        for event in &info.events {
            out.push_str(&format!(
                "  {} prefix_topics=[{}] params={} data_format={}\n",
                event.name,
                event.prefix_topics.join(", "),
                render_event_params(&event.params),
                event.data_format
            ));
        }
    }
    out.push_str(&format!(
        "storage_key_candidates (heuristic names only, not a layout): {}\n",
        info.storage_key_candidates.join(", ")
    ));
    out
}

pub fn render_diff_text(diff: &WasmDiff) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "guard {} | wasm diff | verdict={} | changes={}\n",
        diff.tool_version,
        diff.verdict,
        diff.changes.len()
    ));
    out.push_str(&format!("baseline_sha256: {}\n", diff.baseline_sha256));
    out.push_str(&format!("candidate_sha256: {}\n", diff.candidate_sha256));
    for change in &diff.changes {
        let severity = match change.severity {
            Severity::High => "high",
            Severity::Medium => "medium",
            Severity::Low => "low",
        };
        out.push_str(&format!(
            "  [{severity}] {} {} - {}\n",
            change.rule, change.subject, change.message
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_leb(out: &mut Vec<u8>, mut value: u32) {
        loop {
            let mut byte = (value & 0x7f) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            out.push(byte);
            if value == 0 {
                break;
            }
        }
    }

    fn push_u32(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_be_bytes());
    }

    fn push_str(out: &mut Vec<u8>, value: &str) {
        push_u32(out, value.len() as u32);
        out.extend_from_slice(value.as_bytes());
        let pad = (4 - (value.len() % 4)) % 4;
        out.extend(std::iter::repeat_n(0u8, pad));
    }

    fn t(code: u32) -> Vec<u8> {
        code.to_be_bytes().to_vec()
    }

    fn bytes_n(n: u32) -> Vec<u8> {
        let mut out = t(1006);
        push_u32(&mut out, n);
        out
    }

    fn custom_section(name: &str, body: &[u8]) -> Vec<u8> {
        let mut payload = Vec::new();
        push_leb(&mut payload, name.len() as u32);
        payload.extend_from_slice(name.as_bytes());
        payload.extend_from_slice(body);
        let mut out = vec![0u8];
        push_leb(&mut out, payload.len() as u32);
        out.extend_from_slice(&payload);
        out
    }

    fn data_section(payload: &[u8]) -> Vec<u8> {
        let mut out = vec![11u8];
        push_leb(&mut out, payload.len() as u32);
        out.extend_from_slice(payload);
        out
    }

    fn wasm(sections: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"\0asm\x01\x00\x00\x00".to_vec();
        for section in sections {
            out.extend_from_slice(section);
        }
        out
    }

    fn meta_bytes(pairs: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (key, value) in pairs {
            push_u32(&mut out, 0);
            push_str(&mut out, key);
            push_str(&mut out, value);
        }
        out
    }

    fn fn_entry(name: &str, doc: &str, inputs: &[(&str, &[u8])], outputs: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        push_u32(&mut out, 0);
        push_str(&mut out, doc);
        push_str(&mut out, name);
        push_u32(&mut out, inputs.len() as u32);
        for (arg_name, ty) in inputs {
            push_str(&mut out, "");
            push_str(&mut out, arg_name);
            out.extend_from_slice(ty);
        }
        push_u32(&mut out, outputs.len() as u32);
        for ty in outputs {
            out.extend_from_slice(ty);
        }
        out
    }

    fn struct_entry(name: &str, fields: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        push_u32(&mut out, 1);
        push_str(&mut out, "");
        push_str(&mut out, "");
        push_str(&mut out, name);
        push_u32(&mut out, fields.len() as u32);
        for (field_name, ty) in fields {
            push_str(&mut out, "");
            push_str(&mut out, field_name);
            out.extend_from_slice(ty);
        }
        out
    }

    fn enum_entry(kind: u32, name: &str, cases: &[(&str, u32)]) -> Vec<u8> {
        let mut out = Vec::new();
        push_u32(&mut out, kind);
        push_str(&mut out, "");
        push_str(&mut out, "");
        push_str(&mut out, name);
        push_u32(&mut out, cases.len() as u32);
        for (case_name, value) in cases {
            push_str(&mut out, "");
            push_str(&mut out, case_name);
            push_u32(&mut out, *value);
        }
        out
    }

    fn union_entry(
        name: &str,
        void_case: &str,
        tuple_case: &str,
        tuple_types: &[&[u8]],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        push_u32(&mut out, 2);
        push_str(&mut out, "");
        push_str(&mut out, "");
        push_str(&mut out, name);
        push_u32(&mut out, 2);
        push_u32(&mut out, 0);
        push_str(&mut out, "");
        push_str(&mut out, void_case);
        push_u32(&mut out, 1);
        push_str(&mut out, "");
        push_str(&mut out, tuple_case);
        push_u32(&mut out, tuple_types.len() as u32);
        for ty in tuple_types {
            out.extend_from_slice(ty);
        }
        out
    }

    fn event_entry(name: &str, prefix: &[&str], params: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let mut out = Vec::new();
        push_u32(&mut out, 5);
        push_str(&mut out, "");
        push_str(&mut out, "");
        push_str(&mut out, name);
        push_u32(&mut out, prefix.len() as u32);
        for topic in prefix {
            push_str(&mut out, topic);
        }
        push_u32(&mut out, params.len() as u32);
        for (param_name, ty, location) in params {
            push_str(&mut out, "");
            push_str(&mut out, param_name);
            out.extend_from_slice(ty);
            push_u32(&mut out, *location);
        }
        push_u32(&mut out, 1);
        out
    }

    fn synthetic_wasm(spec_entries: &[Vec<u8>], data: &[u8]) -> Vec<u8> {
        let mut spec_body = Vec::new();
        for entry in spec_entries {
            spec_body.extend_from_slice(entry);
        }
        wasm(&[
            custom_section("contractmetav0", &meta_bytes(&[("rsver", "1.100.1")])),
            custom_section("contractspecv0", &spec_body),
            data_section(data),
        ])
    }

    fn prebuilt(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/prebuilt")
            .join(name)
    }

    #[test]
    fn inspect_decodes_shipped_guarded_wasm() {
        let info = inspect(&prebuilt("guarded.wasm")).unwrap();
        assert_eq!(
            info.wasm_sha256,
            "368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78"
        );
        let names: Vec<&str> = info.functions.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "__constructor",
                "admin",
                "delay_ledgers",
                "registry",
                "upgrade",
                "version"
            ]
        );
        let upgrade = info.functions.iter().find(|f| f.name == "upgrade").unwrap();
        assert_eq!(upgrade.inputs.len(), 1);
        assert_eq!(upgrade.inputs[0].name, "new_wasm_hash");
        assert_eq!(upgrade.inputs[0].ty, "BytesN<32>");
        assert!(upgrade.outputs.is_empty());
        let version = info.functions.iter().find(|f| f.name == "version").unwrap();
        assert_eq!(version.outputs, vec!["U32"]);
        assert_eq!(info.env_meta.as_ref().unwrap().protocol, 29);
        assert!(info.metadata.get("rsver").unwrap().starts_with("1.100.1"));
        assert!(info.storage_key_candidates.contains(&"Admin".to_string()));
        assert!(info
            .storage_key_candidates
            .contains(&"Registry".to_string()));
        assert!(info.limitations.iter().any(|l| l.contains("NOT recovered")));
    }

    #[test]
    fn inspect_decodes_shipped_registry_timelock_wasm() {
        let info = inspect(&prebuilt("registry-timelock.wasm")).unwrap();
        assert_eq!(
            info.wasm_sha256,
            "c34acd355945c5ebf9524b6dee6632339f6593b9f8b341c351f1e6f0cd2ab1ef"
        );
        assert_eq!(info.functions.len(), 11);
        assert_eq!(info.structs.len(), 1);
        assert_eq!(info.structs[0].name, "RotationRequest");
        let field_names: Vec<&str> = info.structs[0]
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(
            field_names,
            ["approvals", "new_a1", "new_a2", "new_a3", "proposed_ledger"]
        );
        assert_eq!(info.structs[0].fields[0].ty, "Vec<Address>");
        assert_eq!(info.structs[0].fields[4].ty, "U32");
        assert!(info.functions.iter().any(|f| f.name == "apply_rotation"));
    }

    #[test]
    fn shipped_guarded_and_candidate_differ_only_in_docs_not_interface() {
        let base = inspect(&prebuilt("guarded.wasm")).unwrap();
        let cand = inspect(&prebuilt("candidate.wasm")).unwrap();
        assert_ne!(base.wasm_sha256, cand.wasm_sha256);
        let upgrade_base = base.functions.iter().find(|f| f.name == "upgrade").unwrap();
        let upgrade_cand = cand.functions.iter().find(|f| f.name == "upgrade").unwrap();
        assert_ne!(
            upgrade_base.doc, upgrade_cand.doc,
            "the doc string really changed"
        );
        let result = diff(&prebuilt("guarded.wasm"), &prebuilt("candidate.wasm")).unwrap();
        assert_eq!(result.verdict, "pass");
        assert!(
            result.changes.is_empty(),
            "doc-only change must be compatible"
        );
    }

    #[test]
    fn registry_v1_to_v2_adds_entrypoints_and_type_compatibly_but_not_in_reverse() {
        let forward = diff(
            &prebuilt("registry.wasm"),
            &prebuilt("registry-timelock.wasm"),
        )
        .unwrap();
        assert_eq!(forward.verdict, "pass");
        assert!(forward
            .changes
            .iter()
            .all(|c| matches!(c.severity, Severity::Low)));
        assert!(forward
            .changes
            .iter()
            .any(|c| c.rule == "wasm-entrypoint-added" && c.subject == "apply_rotation"));
        assert!(forward
            .changes
            .iter()
            .any(|c| c.rule == "wasm-type-added" && c.subject == "RotationRequest"));

        let reverse = diff(
            &prebuilt("registry-timelock.wasm"),
            &prebuilt("registry.wasm"),
        )
        .unwrap();
        assert_eq!(reverse.verdict, "fail");
        assert!(reverse.changes.iter().any(|c| {
            c.rule == "wasm-entrypoint-removed"
                && c.subject == "apply_rotation"
                && c.severity == Severity::High
        }));
        assert!(reverse
            .changes
            .iter()
            .any(|c| c.rule == "wasm-type-removed" && c.subject == "RotationRequest"));
    }

    #[test]
    fn inspect_decodes_real_enum_union_error_event_wasm() {
        // Built from fixtures/wasm-spec-probe/src/lib.rs with stellar-cli 30.1.0.
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/wasm-spec-probe/probe.wasm");
        let info = inspect(&path).unwrap();
        assert_eq!(
            info.wasm_sha256,
            "c6555c011324338a3bab44a8cd0cfe68e665683f24cff04af17103b091747bfb"
        );
        let names: Vec<&str> = info.functions.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["check", "choose", "emit", "mode", "record"]);
        let check = info.functions.iter().find(|f| f.name == "check").unwrap();
        assert_eq!(check.outputs, vec!["Result<U32,Udt(Fail)>"]);

        let record = &info.structs[0];
        assert_eq!(record.name, "Record");
        let fields: Vec<(&str, &str)> = record
            .fields
            .iter()
            .map(|f| (f.name.as_str(), f.ty.as_str()))
            .collect();
        // The spec emits struct fields in canonical alphabetical order, not source order.
        assert_eq!(
            fields,
            [("amount", "I128"), ("flags", "U32"), ("owner", "Address")]
        );

        let choice = &info.unions[0];
        assert_eq!(choice.name, "Choice");
        assert_eq!(choice.cases[0].name, "None");
        assert!(choice.cases[0].types.is_empty());
        assert_eq!(choice.cases[1].types, vec!["U32"]);
        assert_eq!(choice.cases[2].types, vec!["Address", "I128"]);

        let mode = &info.enums[0];
        assert_eq!(mode.name, "Mode");
        assert_eq!(
            mode.cases
                .iter()
                .map(|c| (c.name.as_str(), c.value))
                .collect::<Vec<_>>(),
            [("Off", 0), ("On", 1)]
        );

        let fail = &info.error_enums[0];
        assert_eq!(fail.name, "Fail");
        assert_eq!(
            fail.cases
                .iter()
                .map(|c| (c.name.as_str(), c.value))
                .collect::<Vec<_>>(),
            [("Denied", 7)]
        );

        let transfer = &info.events[0];
        assert_eq!(transfer.name, "Transfer");
        assert_eq!(transfer.prefix_topics, vec!["transfer"]);
        assert_eq!(transfer.data_format, 2);
        assert_eq!(
            transfer
                .params
                .iter()
                .map(|p| (p.name.as_str(), p.ty.as_str(), p.location.as_str()))
                .collect::<Vec<_>>(),
            [("from", "Address", "topic"), ("amount", "I128", "data")]
        );

        // Heuristic candidates include the true field names but also noise
        // (the SDK's pooled "SpEcV1" marker splits into Ec / Sp / V1).
        assert!(info
            .storage_key_candidates
            .iter()
            .any(|c| c == "amountflagsowner"));
        assert!(info.storage_key_candidates.iter().any(|c| c == "Ec"));
    }

    #[test]
    fn decodes_all_spec_entry_kinds_from_synthetic_wasm() {
        let data = synthetic_wasm(
            &[
                fn_entry("read", "doc read", &[("id", &t(4))], &[&t(1)]),
                struct_entry("Config", &[("owner", &t(19)), ("limit", &bytes_n(32))]),
                union_entry("Choice", "None", "Some", &[&t(4)]),
                enum_entry(3, "Status", &[("Off", 0), ("On", 1)]),
                enum_entry(4, "Failure", &[("Denied", 7)]),
                event_entry(
                    "transfer",
                    &["transfer"],
                    &[("from", &t(19), 1), ("amount", &t(10), 0)],
                ),
            ],
            b"AdminAttester1Attester2Receipts\x00\x01",
        );
        let info = inspect_bytes(&data).unwrap();
        assert_eq!(info.functions[0].name, "read");
        assert_eq!(info.functions[0].inputs[0].ty, "U32");
        assert_eq!(info.functions[0].outputs, vec!["Bool"]);
        assert_eq!(info.structs[0].name, "Config");
        assert_eq!(info.structs[0].fields[1].ty, "BytesN<32>");
        assert_eq!(info.unions[0].name, "Choice");
        assert_eq!(info.unions[0].cases[0].types.len(), 0);
        assert_eq!(info.unions[0].cases[1].types, vec!["U32"]);
        assert_eq!(info.enums[0].name, "Status");
        assert_eq!(info.enums[0].cases[1].value, 1);
        assert_eq!(info.error_enums[0].name, "Failure");
        assert_eq!(info.error_enums[0].cases[0].value, 7);
        assert_eq!(info.events[0].name, "transfer");
        assert_eq!(info.events[0].prefix_topics, vec!["transfer"]);
        assert_eq!(info.events[0].params[0].location, "topic");
        assert_eq!(info.events[0].params[1].location, "data");
        assert!(info.storage_key_candidates.contains(&"Admin".to_string()));
        assert!(info
            .storage_key_candidates
            .contains(&"Attester1".to_string()));
        assert!(info
            .storage_key_candidates
            .contains(&"Receipts".to_string()));
    }

    fn diff_synthetic(base: &[Vec<u8>], cand: &[Vec<u8>]) -> WasmDiff {
        let base_info = inspect_bytes(&synthetic_wasm(base, b"")).unwrap();
        let cand_info = inspect_bytes(&synthetic_wasm(cand, b"")).unwrap();
        diff_interfaces(&base_info, &cand_info)
    }

    #[test]
    fn removed_and_changed_entrypoints_fail() {
        let base = vec![
            fn_entry("a", "", &[("x", &t(4))], &[&t(1)]),
            fn_entry("b", "", &[("x", &t(4))], &[]),
        ];
        let removed = diff_synthetic(&base, &[base[0].clone()]);
        assert_eq!(removed.verdict, "fail");
        assert!(removed
            .changes
            .iter()
            .any(|c| c.rule == "wasm-entrypoint-removed" && c.subject == "b"));

        let changed = diff_synthetic(
            &base,
            &[
                fn_entry("a", "", &[("x", &t(6))], &[&t(1)]),
                base[1].clone(),
            ],
        );
        assert_eq!(changed.verdict, "fail");
        assert!(changed.changes.iter().any(|c| {
            c.rule == "wasm-entrypoint-signature-changed"
                && c.subject == "a"
                && c.message.contains("U64")
        }));
    }

    #[test]
    fn constructor_changes_are_not_interface_breakages() {
        let base = vec![
            fn_entry("__constructor", "", &[("admin", &t(19))], &[]),
            fn_entry("version", "", &[], &[&t(4)]),
        ];
        let without_constructor = diff_synthetic(&base, &[base[1].clone()]);
        assert_eq!(without_constructor.verdict, "pass");
        assert!(without_constructor.changes.is_empty());

        let changed_constructor = diff_synthetic(
            &base,
            &[
                fn_entry(
                    "__constructor",
                    "",
                    &[("admin", &t(19)), ("memo", &t(16))],
                    &[],
                ),
                base[1].clone(),
            ],
        );
        assert_eq!(changed_constructor.verdict, "pass");
        assert!(changed_constructor.changes.is_empty());
    }

    #[test]
    fn enum_append_is_compatible_but_reorder_and_removal_fail() {
        let base = vec![enum_entry(3, "Mode", &[("A", 0), ("B", 1)])];
        let appended = diff_synthetic(
            &base,
            &[enum_entry(3, "Mode", &[("A", 0), ("B", 1), ("C", 2)])],
        );
        assert_eq!(appended.verdict, "pass");
        assert!(appended.changes.iter().all(|c| c.severity == Severity::Low));
        let extended = appended
            .changes
            .iter()
            .find(|c| c.rule == "wasm-type-extended")
            .expect("append-only enum extension must stay low wasm-type-extended");
        assert_eq!(extended.subject, "Mode");
        assert!(extended.message.contains("discriminants unchanged"));

        let reordered = diff_synthetic(&base, &[enum_entry(3, "Mode", &[("B", 1), ("A", 0)])]);
        assert_eq!(reordered.verdict, "fail");
        assert!(reordered.changes.iter().any(|c| {
            c.rule == "storage-key-drift"
                && c.severity == Severity::High
                && c.subject == "Mode"
                && c.message.contains("storage-key candidate")
                && c.message.contains("stored entries")
        }));

        let removed = diff_synthetic(&base, &[enum_entry(3, "Mode", &[("A", 0)])]);
        assert_eq!(removed.verdict, "fail");
        assert!(removed.changes.iter().any(|c| {
            c.rule == "storage-key-drift" && c.severity == Severity::High && c.subject == "Mode"
        }));
    }

    #[test]
    fn public_enum_storage_key_drift_names_enum_and_old_new_cases() {
        // A non-error public enum with any name (not just `DataKey`) is a
        // storage-key candidate when reachable from the exported ABI.
        let base = vec![enum_entry(
            3,
            "VotesStorageKey",
            &[("Admin", 0), ("Counter", 1), ("Total", 2)],
        )];

        let renamed = diff_synthetic(
            &base,
            &[enum_entry(
                3,
                "VotesStorageKey",
                &[("Admin", 0), ("Votes", 1), ("Total", 2)],
            )],
        );
        assert_eq!(renamed.verdict, "fail");
        let drift = renamed
            .changes
            .iter()
            .find(|c| c.rule == "storage-key-drift")
            .expect("renamed public enum must raise storage-key-drift");
        assert_eq!(drift.severity, Severity::High);
        assert_eq!(drift.subject, "VotesStorageKey");
        assert!(drift.message.contains("VotesStorageKey"));
        assert!(drift.message.contains("[Admin=0, Counter=1, Total=2]"));
        assert!(drift.message.contains("[Admin=0, Votes=1, Total=2]"));
        assert!(drift.message.contains("public UDT enum"));
        assert!(drift.message.contains("storage-key candidate"));
        assert!(drift
            .message
            .contains("stored entries keyed by this enum may no longer decode"));

        let discriminant_changed = diff_synthetic(
            &base,
            &[enum_entry(
                3,
                "VotesStorageKey",
                &[("Admin", 0), ("Counter", 5), ("Total", 2)],
            )],
        );
        assert_eq!(discriminant_changed.verdict, "fail");
        assert!(discriminant_changed.changes.iter().any(|c| {
            c.rule == "storage-key-drift"
                && c.severity == Severity::High
                && c.message.contains("Counter=1")
                && c.message.contains("Counter=5")
        }));

        // Matching discriminants are not enough when the order changed.
        let reordered = diff_synthetic(
            &base,
            &[enum_entry(
                3,
                "VotesStorageKey",
                &[("Counter", 1), ("Admin", 0), ("Total", 2)],
            )],
        );
        assert_eq!(reordered.verdict, "fail");
        assert!(reordered
            .changes
            .iter()
            .any(|c| c.rule == "storage-key-drift" && c.severity == Severity::High));

        // Renaming the enum type itself removes the baseline enum (high).
        let type_renamed = diff_synthetic(
            &base,
            &[enum_entry(
                3,
                "VotesKey",
                &[("Admin", 0), ("Counter", 1), ("Total", 2)],
            )],
        );
        assert_eq!(type_renamed.verdict, "fail");
        assert!(type_renamed.changes.iter().any(|c| {
            c.rule == "wasm-type-removed"
                && c.severity == Severity::High
                && c.subject == "VotesStorageKey"
        }));

        // Changing the enum into another UDT kind is a non-append change (high).
        let kind_changed = diff_synthetic(
            &base,
            &[union_entry("VotesStorageKey", "None", "Single", &[&t(4)])],
        );
        assert_eq!(kind_changed.verdict, "fail");
        assert!(kind_changed.changes.iter().any(|c| {
            c.rule == "storage-key-drift"
                && c.severity == Severity::High
                && c.subject == "VotesStorageKey"
                && c.message.contains("changed kind from enum")
        }));
    }

    #[test]
    fn public_union_case_shape_change_is_storage_aware_high() {
        let base = vec![union_entry("KeyPayload", "None", "Single", &[&t(4)])];
        let type_changed = diff_synthetic(
            &base,
            &[union_entry("KeyPayload", "None", "Single", &[&t(6)])],
        );
        assert_eq!(type_changed.verdict, "fail");
        let change = type_changed
            .changes
            .iter()
            .find(|c| c.rule == "storage-key-type-changed")
            .expect("union case type-shape change must raise storage-key-type-changed");
        assert_eq!(change.severity, Severity::High);
        assert_eq!(change.subject, "KeyPayload");
        assert!(change.message.contains("public UDT union"));
        assert!(change.message.contains("KeyPayload"));
        assert!(change.message.contains("exported ABI"));
        assert!(change.message.contains("storage key"));
        assert!(change
            .message
            .contains("stored values may no longer decode"));
        assert!(change.message.contains("Single(U32)"));
        assert!(change.message.contains("Single(U64)"));

        let renamed_case = diff_synthetic(
            &base,
            &[union_entry("KeyPayload", "None", "Only", &[&t(4)])],
        );
        assert_eq!(renamed_case.verdict, "fail");
        assert!(renamed_case.changes.iter().any(|c| {
            c.rule == "storage-key-type-changed"
                && c.severity == Severity::High
                && c.message.contains("Single(U32)")
                && c.message.contains("Only(U32)")
        }));

        // Removing the public union stays a high wasm-type-removed finding.
        let removed = diff_synthetic(&base, &[]);
        assert_eq!(removed.verdict, "fail");
        assert!(removed
            .changes
            .iter()
            .any(|c| c.rule == "wasm-type-removed" && c.severity == Severity::High));
    }

    #[test]
    fn error_enum_changes_use_error_code_wording_not_storage() {
        let base = vec![enum_entry(4, "Failure", &[("Denied", 7), ("NotReady", 8)])];
        let assert_no_storage_wording = |message: &str| {
            let lowered = message.to_lowercase();
            assert!(
                !lowered.contains("stored"),
                "error wording must not say stored: {message}"
            );
            assert!(
                !lowered.contains("storage"),
                "error wording must not say storage: {message}"
            );
            assert!(
                !lowered.contains("discriminant"),
                "error wording must not say discriminant: {message}"
            );
        };

        let changed = diff_synthetic(
            &base,
            &[enum_entry(4, "Failure", &[("Denied", 7), ("Pending", 8)])],
        );
        assert_eq!(changed.verdict, "fail");
        let change = changed
            .changes
            .iter()
            .find(|c| c.rule == "wasm-type-changed")
            .expect("error enum change must keep high wasm-type-changed");
        assert_eq!(change.severity, Severity::High);
        assert_eq!(change.subject, "Failure");
        assert!(change.message.contains("error enum `Failure`"));
        assert!(change
            .message
            .contains("error codes returned by the contract changed"));
        assert!(change.message.contains("[Denied=7, NotReady=8]"));
        assert!(change.message.contains("[Denied=7, Pending=8]"));
        assert_no_storage_wording(&change.message);

        let reordered = diff_synthetic(
            &base,
            &[enum_entry(4, "Failure", &[("NotReady", 8), ("Denied", 7)])],
        );
        assert_eq!(reordered.verdict, "fail");
        let change = reordered
            .changes
            .iter()
            .find(|c| c.rule == "wasm-type-changed")
            .expect("error enum reorder must keep high wasm-type-changed");
        assert_eq!(change.severity, Severity::High);
        assert!(change
            .message
            .contains("error codes returned by the contract changed"));
        assert_no_storage_wording(&change.message);

        let appended = diff_synthetic(
            &base,
            &[enum_entry(
                4,
                "Failure",
                &[("Denied", 7), ("NotReady", 8), ("Expired", 9)],
            )],
        );
        assert_eq!(appended.verdict, "pass");
        let extended = appended
            .changes
            .iter()
            .find(|c| c.rule == "wasm-type-extended")
            .expect("error enum append stays low wasm-type-extended");
        assert_eq!(extended.severity, Severity::Low);
        assert!(extended.message.contains("appended error codes"));
        assert!(extended.message.contains("Expired=9"));
        assert_no_storage_wording(&extended.message);
    }

    #[test]
    fn struct_and_event_changes_fail_while_additions_pass() {
        let base = vec![
            struct_entry("Config", &[("owner", &t(19))]),
            event_entry("ping", &["ping"], &[("who", &t(19), 1)]),
        ];
        let added = diff_synthetic(
            &base,
            &[
                struct_entry("Config", &[("owner", &t(19))]),
                struct_entry("Extra", &[("flag", &t(1))]),
                event_entry("ping", &["ping"], &[("who", &t(19), 1)]),
                event_entry("pong", &["pong"], &[]),
            ],
        );
        assert_eq!(added.verdict, "pass");
        assert!(added
            .changes
            .iter()
            .any(|c| c.rule == "wasm-type-added" && c.subject == "Extra"));
        assert!(added
            .changes
            .iter()
            .any(|c| c.rule == "wasm-event-added" && c.subject == "pong"));

        let struct_changed = diff_synthetic(
            &base,
            &[
                struct_entry("Config", &[("owner", &t(19)), ("limit", &t(4))]),
                base[1].clone(),
            ],
        );
        assert_eq!(struct_changed.verdict, "fail");
        assert!(struct_changed
            .changes
            .iter()
            .any(|c| c.rule == "wasm-type-changed" && c.subject == "Config"));

        let event_changed = diff_synthetic(
            &base,
            &[
                base[0].clone(),
                event_entry("ping", &["ping"], &[("who", &t(19), 0)]),
            ],
        );
        assert_eq!(event_changed.verdict, "fail");
        assert!(event_changed
            .changes
            .iter()
            .any(|c| c.rule == "wasm-event-changed" && c.subject == "ping"));

        let event_removed = diff_synthetic(
            &base,
            &[
                base[0].clone(),
                event_entry("ping", &["ping"], &[("who", &t(19), 1)]),
            ]
            .into_iter()
            .take(1)
            .collect::<Vec<_>>(),
        );
        assert_eq!(event_removed.verdict, "fail");
        assert!(event_removed
            .changes
            .iter()
            .any(|c| c.rule == "wasm-event-removed" && c.subject == "ping"));
    }

    #[test]
    fn malformed_and_stripped_wasms_are_controlled_errors() {
        let err = inspect_bytes(b"not wasm").unwrap_err();
        assert!(format!("{err:#}").contains("missing \\0asm magic"));

        let mut truncated = b"\0asm\x01\x00\x00\x00".to_vec();
        truncated.extend_from_slice(&[0u8, 10, 0, 0]);
        let err = inspect_bytes(&truncated).unwrap_err();
        assert!(format!("{err:#}").contains("extends past the end of the file"));

        let no_spec = wasm(&[custom_section("contractmetav0", &meta_bytes(&[("a", "b")]))]);
        let err = inspect_bytes(&no_spec).unwrap_err();
        assert!(format!("{err:#}").contains("contractspecv0"));

        let mut bad_spec = Vec::new();
        push_u32(&mut bad_spec, 99);
        let err = inspect_bytes(&wasm(&[custom_section("contractspecv0", &bad_spec)])).unwrap_err();
        assert!(format!("{err:#}").contains("unknown SCSpecEntryKind discriminant 99"));
    }

    #[test]
    fn candidate_splitting_is_documented_as_heuristic() {
        let tokens = split_candidates("upgrade_allowedAdminRegistryDelayLedgersMinQuorum");
        assert!(tokens.contains(&"Admin".to_string()));
        assert!(tokens.contains(&"Registry".to_string()));
        assert!(tokens.contains(&"Delay".to_string()));
        assert!(tokens.contains(&"Ledgers".to_string()));
        assert!(tokens.contains(&"Quorum".to_string()));
        assert!(
            !tokens.contains(&"DelayLedgers".to_string()),
            "pooling over-splits compound names"
        );
    }
}
