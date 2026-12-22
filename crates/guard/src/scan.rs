//! Source-level analysis: baseline-vs-candidate diffing for Soroban contracts.
//!
//! Scope is deliberately honest: these checks read Rust *source*, not wasm.
//! They catch breaking entry-point changes, removed authorisation, unprotected
//! upgrade paths and storage/enum variant drift. They do not attempt to recover
//! storage layouts from compiled wasm (the deployed-spec problem is separate).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::report::{
    digest_report, Finding, Report, Severity, Summary, REPORT_SCHEMA, TOOL_VERSION,
};

#[derive(Debug, Clone)]
pub struct FnInfo {
    pub name: String,
    pub is_pub: bool,
    pub params: usize,
    pub has_require_auth: bool,
    pub has_update_current_contract: bool,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct EnumInfo {
    pub name: String,
    pub variants: Vec<String>,
    /// Normalised payload shape for each variant, aligned with `variants`.
    pub variant_shapes: Vec<String>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub rel: String,
    pub functions: Vec<FnInfo>,
    pub enums: Vec<EnumInfo>,
}

/// Strip comments and string bodies so brace counting and keyword searches do
/// not fire inside comments or string literals.
pub fn sanitise(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        let next = if i + 1 < bytes.len() {
            bytes[i + 1] as char
        } else {
            '\0'
        };
        if c == '/' && next == '/' {
            while i < bytes.len() && bytes[i] as char != '\n' {
                i += 1;
            }
        } else if c == '/' && next == '*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] as char == '*' && bytes[i + 1] as char == '/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else if c == '"' {
            out.push('"');
            out.push('"');
            i += 1;
            while i < bytes.len() {
                let d = bytes[i] as char;
                if d == '\\' {
                    i += 2;
                    continue;
                }
                if d == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Return the body of a braced block starting at the first `{` after `start`.
/// Errors on unbalanced input instead of guessing.
fn braced_body(text: &str, start: usize) -> Result<(String, usize)> {
    let bytes = text.as_bytes();
    let mut i = start;
    while i < bytes.len() && bytes[i] as char != '{' {
        i += 1;
    }
    if i >= bytes.len() {
        bail!("no opening brace found");
    }
    let open = i;
    let mut depth = 0usize;
    while i < bytes.len() {
        match bytes[i] as char {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1).context("unbalanced closing brace")?;
                if depth == 0 {
                    return Ok((text[open + 1..i].to_string(), i));
                }
            }
            _ => {}
        }
        i += 1;
    }
    bail!("unclosed brace")
}

/// Return a function body, or `None` for a semicolon-terminated declaration.
/// Semicolons inside parentheses or brackets (such as array types) are part of
/// the signature, not the end of a declaration.
fn function_body(text: &str, start: usize) -> Result<(Option<String>, usize)> {
    let bytes = text.as_bytes();
    let mut i = start;
    let mut parens = 0usize;
    let mut brackets = 0usize;
    while i < bytes.len() {
        match bytes[i] as char {
            '(' => parens += 1,
            ')' => parens = parens.saturating_sub(1),
            '[' => brackets += 1,
            ']' => brackets = brackets.saturating_sub(1),
            '{' if parens == 0 && brackets == 0 => {
                let (body, end) = braced_body(text, i)?;
                return Ok((Some(body), end));
            }
            ';' if parens == 0 && brackets == 0 => return Ok((None, i)),
            _ => {}
        }
        i += 1;
    }
    bail!("no opening brace found")
}

fn line_of(text: &str, pos: usize) -> usize {
    text[..pos].matches('\n').count() + 1
}

pub fn extract_functions(text: &str) -> Result<Vec<FnInfo>> {
    let mut fns = Vec::new();
    let mut search = 0;
    while let Some(rel) = text[search..].find("fn ") {
        let pos = search + rel;
        let after = &text[pos + 3..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            search = pos + 3;
            continue;
        }
        let prefix = &text[..pos];
        let is_pub = prefix
            .rsplit_once(|c: char| !c.is_alphanumeric() && c != '_' && c != '#')
            .map(|(head, _)| head)
            .unwrap_or(prefix)
            .trim_end()
            .ends_with("pub");
        let (body, end) =
            function_body(text, pos).with_context(|| format!("while reading function `{name}`"))?;
        let Some(body) = body else {
            search = end + 1;
            continue;
        };
        let params = text[pos..end]
            .find('(')
            .map(|p| {
                let args = &text[pos + p + 1..];
                let close = args.find(')').unwrap_or(args.len());
                let inner = &args[..close];
                if inner.trim().is_empty() {
                    0
                } else {
                    inner.split(',').count()
                }
            })
            .unwrap_or(0);
        fns.push(FnInfo {
            name,
            is_pub,
            params,
            has_require_auth: body.contains("require_auth"),
            has_update_current_contract: body.contains("update_current_contract"),
            line: line_of(text, pos),
        });
        search = end.max(pos + 3);
    }
    Ok(fns)
}

/// Split an enum body on commas that are not nested inside `<...>`, `(...)`,
/// `{...}` or `[...]`.
fn split_variants(body: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let (mut angle, mut paren, mut brace, mut bracket) = (0usize, 0usize, 0usize, 0usize);
    for ch in body.chars() {
        match ch {
            '<' => {
                angle += 1;
                current.push(ch);
            }
            '>' => {
                angle = angle.saturating_sub(1);
                current.push(ch);
            }
            '(' => {
                paren += 1;
                current.push(ch);
            }
            ')' => {
                paren = paren.saturating_sub(1);
                current.push(ch);
            }
            '{' => {
                brace += 1;
                current.push(ch);
            }
            '}' => {
                brace = brace.saturating_sub(1);
                current.push(ch);
            }
            '[' => {
                bracket += 1;
                current.push(ch);
            }
            ']' => {
                bracket = bracket.saturating_sub(1);
                current.push(ch);
            }
            ',' if angle == 0 && paren == 0 && brace == 0 && bracket == 0 => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if parts.is_empty() || !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}

/// Remove Rust attributes (`#[...]`, `#![...]`) from an enum variant segment.
fn strip_attributes(segment: &str) -> String {
    let chars: Vec<char> = segment.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '#' {
            let mut j = i + 1;
            if j < chars.len() && chars[j] == '!' {
                j += 1;
            }
            if j < chars.len() && chars[j] == '[' {
                let mut depth = 0usize;
                let mut k = j;
                while k < chars.len() {
                    match chars[k] {
                        '[' => depth += 1,
                        ']' => {
                            depth -= 1;
                            if depth == 0 {
                                k += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    k += 1;
                }
                i = k;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Normalised shape of a variant: attributes stripped, trimmed, all whitespace
/// removed and any trailing comma dropped.
fn variant_shape(segment: &str) -> String {
    let stripped = strip_attributes(segment);
    let trimmed = stripped.trim();
    let no_trailing_comma = trimmed.strip_suffix(',').unwrap_or(trimmed);
    no_trailing_comma
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

fn variant_name(segment: &str) -> Option<String> {
    let stripped = strip_attributes(segment);
    let cleaned = stripped.trim();
    if cleaned.is_empty() {
        return None;
    }
    let first = cleaned
        .split(|c: char| c.is_whitespace() || c == '=' || c == '(' || c == '{' || c == '<')
        .next()?;
    let ident: String = first
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() {
        None
    } else {
        Some(ident)
    }
}

pub fn extract_enums(text: &str) -> Result<Vec<EnumInfo>> {
    let mut enums = Vec::new();
    let mut search = 0;
    while let Some(rel) = text[search..].find("enum ") {
        let pos = search + rel;
        let after = &text[pos + 5..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            search = pos + 5;
            continue;
        }
        let (body, end) =
            braced_body(text, pos).with_context(|| format!("while reading enum `{name}`"))?;
        let mut variants = Vec::new();
        let mut variant_shapes = Vec::new();
        for segment in split_variants(&body) {
            let shape = variant_shape(&segment);
            if shape.is_empty() {
                continue;
            }
            if let Some(ident) = variant_name(&segment) {
                variants.push(ident);
                variant_shapes.push(shape);
            }
        }
        enums.push(EnumInfo {
            name,
            variants,
            variant_shapes,
            line: line_of(text, pos),
        });
        search = end.max(pos + 5);
    }
    Ok(enums)
}

fn read_sources(root: &Path) -> Result<Vec<SourceFile>> {
    let mut files = Vec::new();
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
            let path = entry?.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || name == "target" {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if name.ends_with(".rs") {
                let raw = fs::read_to_string(&path)
                    .with_context(|| format!("reading {}", path.display()))?;
                let text = sanitise(&raw);
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let functions =
                    extract_functions(&text).with_context(|| format!("parsing {rel}"))?;
                let enums = extract_enums(&text).with_context(|| format!("parsing {rel}"))?;
                files.push(SourceFile {
                    rel,
                    functions,
                    enums,
                });
            }
        }
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(files)
}

fn finding(
    rule: &str,
    n: usize,
    severity: Severity,
    file: &str,
    line: usize,
    function: Option<&str>,
    message: String,
) -> Finding {
    Finding {
        id: format!("{rule}-{n}"),
        rule: rule.to_string(),
        severity,
        file: file.to_string(),
        line,
        function: function.map(|f| f.to_string()),
        message,
    }
}

/// Scan a candidate tree, optionally diffed against a baseline tree.
pub fn scan(baseline: Option<&Path>, candidate: &Path) -> Result<Report> {
    if !candidate.is_dir() {
        bail!("candidate path is not a directory: {}", candidate.display());
    }
    let cand = read_sources(candidate)?;
    if cand.is_empty() {
        bail!("no .rs files found under {}", candidate.display());
    }
    let base = match baseline {
        Some(b) => {
            if !b.is_dir() {
                bail!("baseline path is not a directory: {}", b.display());
            }
            Some(read_sources(b)?)
        }
        None => None,
    };

    let mut findings: Vec<Finding> = Vec::new();
    let mut counters = std::collections::HashMap::<String, usize>::new();
    let mut next = |rule: &str| {
        let c = counters.entry(rule.to_string()).or_insert(0);
        *c += 1;
        *c
    };

    for file in &cand {
        for f in &file.functions {
            if f.has_update_current_contract && !f.has_require_auth {
                let n = next("upgrade-unprotected");
                findings.push(finding(
                    "upgrade-unprotected",
                    n,
                    Severity::High,
                    &file.rel,
                    f.line,
                    Some(&f.name),
                    format!(
                        "`{}` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract",
                        f.name
                    ),
                ));
            }
        }
    }

    if let Some(base) = base {
        for bf in &base {
            let cf = cand.iter().find(|c| c.rel == bf.rel);
            let Some(cf) = cf else {
                for f in bf
                    .functions
                    .iter()
                    .filter(|f| f.is_pub && f.name != "__constructor")
                {
                    let n = next("entrypoint-removed");
                    findings.push(finding(
                        "entrypoint-removed",
                        n,
                        Severity::Medium,
                        &bf.rel,
                        f.line,
                        Some(&f.name),
                        format!("public entry point `{}` exists in the baseline but its file is gone in the candidate", f.name),
                    ));
                }
                continue;
            };
            for f in bf
                .functions
                .iter()
                .filter(|f| f.is_pub && f.name != "__constructor")
            {
                match cf.functions.iter().find(|g| g.name == f.name) {
                    None => {
                        let n = next("entrypoint-removed");
                        findings.push(finding(
                            "entrypoint-removed",
                            n,
                            Severity::Medium,
                            &cf.rel,
                            f.line,
                            Some(&f.name),
                            format!(
                                "public entry point `{}` was removed; every existing caller breaks",
                                f.name
                            ),
                        ));
                    }
                    Some(g) => {
                        if f.has_require_auth && !g.has_require_auth {
                            let n = next("auth-removed");
                            findings.push(finding(
                                "auth-removed",
                                n,
                                Severity::High,
                                &cf.rel,
                                g.line,
                                Some(&g.name),
                                format!("`{}` required authorisation in the baseline and no longer does", g.name),
                            ));
                        }
                        if !f.has_require_auth && g.has_require_auth {
                            let n = next("auth-added");
                            findings.push(finding(
                                "auth-added",
                                n,
                                Severity::Medium,
                                &cf.rel,
                                g.line,
                                Some(&g.name),
                                format!(
                                    "`{}` did not require authorisation in the baseline and now does; callers that do not sign will fail",
                                    g.name
                                ),
                            ));
                        }
                        if !g.is_pub {
                            let n = next("entrypoint-visibility-changed");
                            findings.push(finding(
                                "entrypoint-visibility-changed",
                                n,
                                Severity::Medium,
                                &cf.rel,
                                g.line,
                                Some(&g.name),
                                format!(
                                    "`{}` was a public entry point in the baseline and is no longer `pub`; callers can no longer invoke it",
                                    g.name
                                ),
                            ));
                        }
                        if f.params != g.params {
                            let n = next("entrypoint-signature-changed");
                            findings.push(finding(
                                "entrypoint-signature-changed",
                                n,
                                Severity::Medium,
                                &cf.rel,
                                g.line,
                                Some(&g.name),
                                format!("`{}` takes {} parameters in the baseline and {} in the candidate", g.name, f.params, g.params),
                            ));
                        }
                    }
                }
            }
            for be in &bf.enums {
                if let Some(ce) = cf.enums.iter().find(|e| e.name == be.name) {
                    // Appending variants at the END is backward compatible:
                    // existing discriminants keep their values. Only removals,
                    // reorders and mid-list insertions are drift.
                    let appended_only = ce.variants.len() >= be.variants.len()
                        && ce.variants[..be.variants.len()] == be.variants[..];
                    if !appended_only {
                        let storage = be.name == "DataKey";
                        let rule = if storage {
                            "storage-key-drift"
                        } else {
                            "enum-variant-drift"
                        };
                        let n = next(rule);
                        findings.push(finding(
                            rule,
                            n,
                            if storage { Severity::High } else { Severity::Medium },
                            &cf.rel,
                            ce.line,
                            None,
                            format!(
                                "enum `{}` changed from [{}] to [{}]; stored discriminants no longer line up",
                                be.name,
                                be.variants.join(", "),
                                ce.variants.join(", ")
                            ),
                        ));
                    }
                    if be.name == "DataKey"
                        && be.variants.len() == be.variant_shapes.len()
                        && ce.variants.len() == ce.variant_shapes.len()
                    {
                        for (bi, bname) in be.variants.iter().enumerate() {
                            let Some(ci) = ce.variants.iter().position(|n| n == bname) else {
                                continue;
                            };
                            let bshape = &be.variant_shapes[bi];
                            let cshape = &ce.variant_shapes[ci];
                            if bshape != cshape {
                                let n = next("storage-key-type-changed");
                                findings.push(finding(
                                    "storage-key-type-changed",
                                    n,
                                    Severity::High,
                                    &cf.rel,
                                    ce.line,
                                    None,
                                    format!(
                                        "`DataKey::{}` changed payload shape from `{}` to `{}`; stored values under this key may no longer decode",
                                        bname, bshape, cshape
                                    ),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    let mut summary = Summary {
        files_scanned: cand.len() as u32,
        ..Default::default()
    };
    for f in &findings {
        match f.severity {
            Severity::High => summary.high += 1,
            Severity::Medium => summary.medium += 1,
            Severity::Low => summary.low += 1,
        }
    }
    let verdict = if summary.high > 0 { "fail" } else { "pass" }.to_string();
    let report_digest = digest_report(&findings, &summary, &verdict);
    Ok(Report {
        schema_version: REPORT_SCHEMA.to_string(),
        tool_version: TOOL_VERSION.to_string(),
        findings,
        summary,
        verdict,
        report_digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"
pub struct C;
impl C {
    pub fn upgrade(env: Env, hash: BytesN<32>) {
        admin.require_auth();
        env.deployer().update_current_contract(hash);
    }
    pub fn pay(env: Env, to: Address, amount: i128) {
        to.require_auth();
    }
}
enum DataKey { Admin, Registry, Delay }
"#;

    #[test]
    fn unprotected_upgrade_is_flagged() {
        let src = sanitise(
            "impl C { pub fn upgrade(e: Env, h: B) { e.deployer().update_current_contract(h); } }",
        );
        let fns = extract_functions(&src).unwrap();
        assert!(fns[0].has_update_current_contract);
        assert!(!fns[0].has_require_auth);
    }

    #[test]
    fn comments_and_strings_do_not_create_false_positives() {
        let src = sanitise(
            "impl C { pub fn upgrade(e: Env, h: B) { /* update_current_contract */ let s = \"require_auth\"; admin.require_auth(); e.deployer().update_current_contract(h); } }",
        );
        let fns = extract_functions(&src).unwrap();
        assert!(fns[0].has_require_auth, "real require_auth must be seen");
        let fns2 = extract_functions(&sanitise("// update_current_contract\nstruct X;")).unwrap();
        assert!(fns2.is_empty());
    }

    #[test]
    fn trait_method_declarations_do_not_require_an_opening_brace() {
        // E1 regression reproduction: this semicolon-terminated declaration is valid Rust.
        let src = sanitise("pub trait Upgradeable { fn upgrade(); }");
        extract_functions(&src).expect("a trait method declaration is not a parse error");
    }

    #[test]
    fn trait_declarations_skip_only_bodyless_methods() {
        let src = sanitise(
            r#"
            pub trait Upgradeable {
                fn upgrade(e: &Env, new_wasm_hash: BytesN<32>, operator: Address);
                fn migrate(&self, proof: [u8; 32]);
                fn status(&self) -> bool {
                    self.require_auth();
                    true
                }
            }
            impl Contract {
                pub fn execute(&self, payload: [u8; 32]) {
                    self.require_auth();
                    self.update_current_contract(payload);
                }
            }
            "#,
        );
        let fns = extract_functions(&src).unwrap();
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["status", "execute"]);
        assert!(fns.iter().all(|f| f.has_require_auth));
        assert!(fns[1].has_update_current_contract);
    }

    #[test]
    fn doc_comment_examples_do_not_create_or_hide_functions() {
        let src = sanitise(
            r#"
            /// ```rust
            /// fn line_rust_example() {}
            /// ```
            /// ```text
            /// fn line_text_example();
            /// ```
            pub trait Documented {
                /**
                 * ```rust
                 * fn block_rust_example() {}
                 * ```
                 * ```sh
                 * fn block_shell_example() {}
                 * ```
                 */
                fn declared();
                fn implemented() {
                    admin.require_auth();
                }
            }
            "#,
        );
        let fns = extract_functions(&src).unwrap();
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["implemented"]);
        assert!(fns[0].has_require_auth);
    }

    #[test]
    fn nested_attributes_and_multiline_declarations_preserve_following_bodies() {
        let src = sanitise(
            r#"
            pub trait Upgradeable {
                #[cfg_attr(
                    feature = "docs",
                    doc = "fn attribute_example();"
                )]
                #[allow(dead_code)]
                fn upgrade(
                    e: &Env,
                    new_wasm_hash: BytesN<32>,
                    operator: Address,
                ) -> Result<(), [u8; 32]>;

                #[cfg_attr(feature = "auth", inline)]
                fn guarded(&self) {
                    self.require_auth();
                }
            }
            "#,
        );
        let fns = extract_functions(&src).unwrap();
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["guarded"]);
        assert!(fns[0].has_require_auth);
    }

    #[test]
    fn enums_preserve_variant_order() {
        let src = sanitise(BASE);
        let enums = extract_enums(&src).unwrap();
        let dk = enums.iter().find(|e| e.name == "DataKey").unwrap();
        assert_eq!(dk.variants, vec!["Admin", "Registry", "Delay"]);
    }

    #[test]
    fn unbalanced_braces_are_a_controlled_error_not_a_panic() {
        let err = extract_functions(&sanitise("pub fn broken() {")).unwrap_err();
        assert!(format!("{err:#}").contains("unclosed brace"));
    }

    #[test]
    fn constructor_changes_are_not_upgrade_breakages() {
        let base = tempfile::tempdir().unwrap();
        let cand = tempfile::tempdir().unwrap();
        for d in [&base, &cand] {
            std::fs::create_dir(d.path().join("src")).unwrap();
        }
        std::fs::write(
            base.path().join("src/lib.rs"),
            "impl C { pub fn __constructor(env: Env, admin: Address) { admin.require_auth(); } pub fn upgrade(env: Env, hash: BytesN<32>) { admin.require_auth(); env.deployer().update_current_contract(hash); } }",
        )
        .unwrap();
        // v2 removes the constructor: constructors are not called on upgrade,
        // so this must not be reported as an entry-point removal.
        std::fs::write(cand.path().join("src/lib.rs"), BASE).unwrap();
        let report = scan(Some(base.path()), cand.path()).unwrap();
        assert!(
            !report
                .findings
                .iter()
                .any(|f| f.function.as_deref() == Some("__constructor")),
            "constructors must be ignored for upgrade compatibility"
        );
    }

    #[test]
    fn appended_variants_are_compatible_but_reorders_are_drift() {
        let base = tempfile::tempdir().unwrap();
        let cand = tempfile::tempdir().unwrap();
        for d in [&base, &cand] {
            std::fs::create_dir(d.path().join("src")).unwrap();
        }
        std::fs::write(base.path().join("src/lib.rs"), BASE).unwrap();
        std::fs::write(
            cand.path().join("src/lib.rs"),
            BASE.replace(
                "enum DataKey { Admin, Registry, Delay }",
                "enum DataKey { Admin, Registry, Delay, Oracle }",
            ),
        )
        .unwrap();
        let appended = scan(Some(base.path()), cand.path()).unwrap();
        assert!(
            !appended
                .findings
                .iter()
                .any(|f| f.rule == "storage-key-drift"),
            "appending at the end must not be flagged"
        );

        std::fs::write(
            cand.path().join("src/lib.rs"),
            BASE.replace(
                "enum DataKey { Admin, Registry, Delay }",
                "enum DataKey { Registry, Admin, Delay }",
            ),
        )
        .unwrap();
        let reordered = scan(Some(base.path()), cand.path()).unwrap();
        assert!(reordered
            .findings
            .iter()
            .any(|f| f.rule == "storage-key-drift"));
    }

    #[test]
    fn baseline_is_required_for_diff_checks() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/lib.rs"), BASE).unwrap();
        let report = scan(None, dir.path()).unwrap();
        assert!(
            report.findings.is_empty(),
            "no diff checks without a baseline"
        );
        assert_eq!(report.verdict, "pass");
    }

    #[test]
    fn vulnerable_pair_produces_high_findings_and_stable_digest() {
        let base = tempfile::tempdir().unwrap();
        let cand = tempfile::tempdir().unwrap();
        for d in [&base, &cand] {
            std::fs::create_dir(d.path().join("src")).unwrap();
        }
        std::fs::write(base.path().join("src/lib.rs"), BASE).unwrap();
        std::fs::write(
            cand.path().join("src/lib.rs"),
            BASE.replace("admin.require_auth();", "")
                .replace("to.require_auth();", "")
                .replace(
                    "enum DataKey { Admin, Registry, Delay }",
                    "enum DataKey { Registry, Admin, Delay }",
                ),
        )
        .unwrap();
        let r1 = scan(Some(base.path()), cand.path()).unwrap();
        let r2 = scan(Some(base.path()), cand.path()).unwrap();
        assert!(
            r1.summary.high >= 2,
            "expected upgrade-unprotected + auth-removed + storage drift"
        );
        assert_eq!(r1.verdict, "fail");
        assert_eq!(
            r1.report_digest, r2.report_digest,
            "digest must be deterministic"
        );
    }

    fn pair_scan(base_src: &str, cand_src: &str) -> Report {
        let base = tempfile::tempdir().unwrap();
        let cand = tempfile::tempdir().unwrap();
        for d in [&base, &cand] {
            std::fs::create_dir(d.path().join("src")).unwrap();
        }
        std::fs::write(base.path().join("src/lib.rs"), base_src).unwrap();
        std::fs::write(cand.path().join("src/lib.rs"), cand_src).unwrap();
        scan(Some(base.path()), cand.path()).unwrap()
    }

    #[test]
    fn enum_payload_commas_are_not_split_and_shapes_are_normalised() {
        let src = sanitise(
            r#"
            enum DataKey {
                #[allow(dead_code)]
                Pair(BytesN<32>, u64),
                Map { owner: Address, amount: u64 },
                Plain,
            }
            "#,
        );
        let enums = extract_enums(&src).unwrap();
        let dk = &enums[0];
        assert_eq!(dk.variants, vec!["Pair", "Map", "Plain"]);
        assert_eq!(dk.variant_shapes[0], "Pair(BytesN<32>,u64)");
        assert_eq!(dk.variant_shapes[1], "Map{owner:Address,amount:u64}");
        assert_eq!(dk.variant_shapes[2], "Plain");
    }

    #[test]
    fn storage_key_type_changed_flags_unit_to_tuple_and_type_changes() {
        // unit -> tuple
        let r = pair_scan(
            "enum DataKey { Foo, Bar }",
            "enum DataKey { Foo(u64), Bar }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "storage-key-type-changed");
        assert!(matches!(r.findings[0].severity, Severity::High));
        assert_eq!(r.findings[0].line, 1);
        assert!(r.findings[0].message.contains("Foo"));

        // tuple type change (with a nested comma payload)
        let r = pair_scan(
            "enum DataKey { Foo(BytesN<32>, u64), Bar }",
            "enum DataKey { Foo(BytesN<32>, u32), Bar }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "storage-key-type-changed");

        // tuple -> struct
        let r = pair_scan(
            "enum DataKey { Foo(u64), Bar }",
            "enum DataKey { Foo { amount: u64 }, Bar }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "storage-key-type-changed");
    }

    #[test]
    fn storage_key_type_changed_ignores_formatting_appends_and_other_enums() {
        // whitespace-only / attribute differences keep the same shape
        let r = pair_scan(
            "enum DataKey { #[allow(dead_code)] Foo(u64), Bar }",
            "enum DataKey {\n    Foo( u64 ),\n    Bar,\n}",
        );
        assert!(
            !r.findings
                .iter()
                .any(|f| f.rule == "storage-key-type-changed"),
            "whitespace-only changes must not be flagged"
        );
        assert!(
            r.findings.is_empty(),
            "expected no findings, got {:?}",
            r.findings
        );

        // appended variant with same shapes
        let r = pair_scan(
            "enum DataKey { Foo(u64), Bar }",
            "enum DataKey { Foo(u64), Bar, Extra }",
        );
        assert!(r.findings.is_empty());

        // non-DataKey enums are not checked for payload type changes
        let r = pair_scan(
            "enum Status { Open, Closed }",
            "enum Status { Open(u64), Closed }",
        );
        assert!(!r
            .findings
            .iter()
            .any(|f| f.rule == "storage-key-type-changed"));
    }

    #[test]
    fn auth_added_flags_new_require_auth_only() {
        let r = pair_scan(
            "impl C { pub fn pause(env: Env) { let _ = env; } }",
            "impl C { pub fn pause(env: Env) { admin.require_auth(); } }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "auth-added");
        assert!(matches!(r.findings[0].severity, Severity::Medium));
        assert_eq!(r.findings[0].function.as_deref(), Some("pause"));
        assert!(r.findings[0]
            .message
            .contains("did not require authorisation in the baseline and now does"));

        // already required auth in baseline: no finding
        let r = pair_scan(
            "impl C { pub fn pause(env: Env) { admin.require_auth(); } }",
            "impl C { pub fn pause(env: Env) { admin.require_auth(); } }",
        );
        assert!(r.findings.is_empty());

        // removed auth is auth-removed, not auth-added
        let r = pair_scan(
            "impl C { pub fn pause(env: Env) { admin.require_auth(); } }",
            "impl C { pub fn pause(env: Env) { let _ = env; } }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "auth-removed");
    }

    #[test]
    fn entrypoint_visibility_changed_flags_public_to_private() {
        let r = pair_scan(
            "impl C { pub fn balance(env: Env) -> i128 { let _ = env; 0 } }",
            "impl C { fn balance(env: Env) -> i128 { let _ = env; 0 } }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "entrypoint-visibility-changed");
        assert!(matches!(r.findings[0].severity, Severity::Medium));
        assert_eq!(r.findings[0].function.as_deref(), Some("balance"));

        // still public: no finding
        let r = pair_scan(
            "impl C { pub fn balance(env: Env) -> i128 { let _ = env; 0 } }",
            "impl C { pub fn balance(env: Env) -> i128 { let _ = env; 0 } }",
        );
        assert!(r.findings.is_empty());

        // new private helper with no baseline counterpart: no finding
        let r = pair_scan(
            "impl C { pub fn balance(env: Env) -> i128 { let _ = env; 0 } }",
            "impl C { pub fn balance(env: Env) -> i128 { let _ = env; 0 } fn helper() {} }",
        );
        assert!(r.findings.is_empty());
    }
}
