//! Source-level analysis: baseline-vs-candidate diffing for Soroban contracts.
//!
//! Scope is deliberately honest: these checks read Rust *source*, not wasm.
//! They catch breaking entry-point changes, removed authorisation, unprotected
//! upgrade paths and storage/enum variant drift. v3 resolves authorisation
//! through helper calls across the tree, excludes test-only code, checks
//! upgrade reachability, and detects same-arity entry-point type changes.
//! The G13 next wave tracks the `impl` block each function belongs to, so
//! functions pair with their same-type counterpart instead of the first
//! same-name function in the file, and move/rename resolution is scoped to
//! the crate that owns the file (a same-signature function in another crate
//! does not excuse a removed entry point). When any scanned function is in a
//! `#[contractimpl]` block, entrypoint rules only consider methods of
//! `#[contractimpl]` blocks (inherent `pub fn` or trait-impl methods, which
//! have no `pub`); free helpers are ignored. Trees with no `#[contractimpl]`
//! keep the legacy `pub fn` entrypoint rule so synthetic fixtures and tests
//! stay stable.
//! They do not attempt to recover storage layouts from compiled wasm (the
//! deployed-spec problem is separate).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use quote::ToTokens;
use syn::visit::{self, Visit};

use crate::report::{
    digest_report, sha256_hex, Finding, Report, Severity, Summary, REPORT_SCHEMA, TOOL_VERSION,
};

/// A monotone boolean formula over authorisation facts. `True` means an
/// auth check definitely happened on the path; `Atom(name)` means a call to a
/// helper with that name happened, and is true only when every definition of
/// that helper in the scanned tree is itself auth-enforcing.
#[derive(Debug, Clone)]
enum AuthFormula {
    True,
    False,
    Atom(String),
    And(Vec<AuthFormula>),
    Or(Vec<AuthFormula>),
}

impl AuthFormula {
    fn atom(name: impl Into<String>) -> Self {
        AuthFormula::Atom(name.into())
    }

    fn and(items: Vec<AuthFormula>) -> Self {
        let mut kept = Vec::new();
        for item in items {
            match item {
                AuthFormula::False => return AuthFormula::False,
                AuthFormula::True => {}
                AuthFormula::And(inner) => kept.extend(inner),
                other => kept.push(other),
            }
        }
        match kept.len() {
            0 => AuthFormula::True,
            1 => kept.pop().unwrap(),
            _ => AuthFormula::And(kept),
        }
    }

    fn or(items: Vec<AuthFormula>) -> Self {
        let mut kept = Vec::new();
        for item in items {
            match item {
                AuthFormula::True => return AuthFormula::True,
                AuthFormula::False => {}
                AuthFormula::Or(inner) => kept.extend(inner),
                other => kept.push(other),
            }
        }
        match kept.len() {
            0 => AuthFormula::False,
            1 => kept.pop().unwrap(),
            _ => AuthFormula::Or(kept),
        }
    }

    fn evaluate(&self, name_auth: &dyn Fn(&str) -> bool) -> bool {
        match self {
            AuthFormula::True => true,
            AuthFormula::False => false,
            AuthFormula::Atom(name) => name_auth(name),
            AuthFormula::And(items) => items.iter().all(|f| f.evaluate(name_auth)),
            AuthFormula::Or(items) => items.iter().any(|f| f.evaluate(name_auth)),
        }
    }
}

#[derive(Debug, Clone)]
struct CallSite {
    name: String,
    /// Auth state guaranteed on entry to this call (all paths reaching it).
    auth_before: AuthFormula,
}

#[derive(Debug, Clone)]
pub struct FnInfo {
    pub name: String,
    pub is_pub: bool,
    pub params: usize,
    /// Normalised parameter types (whitespace removed, `self` receivers -> `self`).
    pub param_types: Vec<String>,
    /// Normalised return type (empty when there is no annotation or `-> ()`).
    pub return_type: String,
    pub has_require_auth: bool,
    pub has_update_current_contract: bool,
    pub line: usize,
    /// Function body (sanitised, comments and string bodies stripped).
    pub body: String,
    /// Normalised type of the `impl` block this function is defined in
    /// (`None` for free functions and trait declarations). Pairing prefers a
    /// same-name function in the same `impl` block, which keeps trait methods
    /// and inherent helpers that share a name from being mispaired.
    pub impl_target: Option<String>,
    /// True when the function is defined inside an `impl` block annotated
    /// `#[contractimpl]`: the blocks Soroban exports as contract entry points.
    pub in_contractimpl: bool,
    /// True for methods of a trait impl (`impl Trait for Type`). Inside a
    /// `#[contractimpl]` block these are contract entry points even without
    /// `pub`, because trait impl methods cannot carry `pub`.
    pub is_trait_impl: bool,
    /// True when every path through the function body (or every path that
    /// returns) performs an auth check before returning.
    auth_formula: AuthFormula,
    /// Path-sensitive auth state at every `update_current_contract` call:
    /// `Some(And(states))` is true only when every such call is dominated by
    /// an auth check on every path reaching it. `None` when there is no call.
    update_formula: Option<AuthFormula>,
    /// Every helper call site with the auth state guaranteed before it.
    call_sites: Vec<CallSite>,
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
    /// sha256 hex of the raw (pre-sanitise) file bytes. A candidate file whose
    /// hash equals its baseline counterpart is byte-identical, so no diff rule
    /// may fire on it.
    pub content_hash: String,
    /// Slash-separated path of the nearest ancestor directory (relative to
    /// the scan root) holding a `Cargo.toml`: the crate this file belongs to.
    /// Empty when no `Cargo.toml` exists between the file and the root, in
    /// which case move resolution falls back to the whole tree.
    pub crate_root: String,
    pub functions: Vec<FnInfo>,
    pub enums: Vec<EnumInfo>,
}

/// True when a raw-string literal starts at `start`: `r"`, `r#"`, `r##"`,
/// `br"`, `br#"`, ... (the `b` prefix is optional). Raw identifiers such as
/// `r#type` do not match because they are not followed by `"`.
fn is_raw_string_start(bytes: &[u8], start: usize) -> bool {
    let mut j = start;
    if bytes.get(j) == Some(&b'b') {
        j += 1;
    }
    if bytes.get(j) != Some(&b'r') {
        return false;
    }
    j += 1;
    while bytes.get(j) == Some(&b'#') {
        j += 1;
    }
    bytes.get(j) == Some(&b'"')
}

/// Strip comments, string bodies, char/byte literals and raw strings so brace
/// counting and keyword searches do not fire inside comments or literals.
/// Newlines inside comments, strings and unterminated constructs are kept so
/// reported line numbers stay exact and the newline count of the input is
/// preserved for arbitrary input. Char literals (`'x'`, `'\''`, `'\u{7b}'`)
/// and byte-char literals (`b'{'`) are removed whole; raw strings (`r"..."`,
/// `r#"..."#`, `br#"..."#`) collapse to the same empty `""` placeholder plain
/// strings use, so no brace or string content leaks into the output.
/// Lifetimes (`&'a Env`) are preserved: at `'`, a following `\` or a closing
/// `'` after one byte means a char literal, otherwise an alphanumeric/`_`
/// start means a lifetime and the quote is kept.
pub fn sanitise(text: &str) -> String {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    while i < len {
        let c = bytes[i];
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            // Line comment: drop up to (not including) the newline.
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && bytes.get(i + 1) == Some(&b'*') {
            // Block comment: drop the content, keep every newline (also when
            // the comment is never closed).
            i += 2;
            while i < len {
                let b = bytes[i];
                if b == b'\n' {
                    out.push('\n');
                    i += 1;
                } else if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    i += 2;
                    break;
                } else {
                    i += 1;
                }
            }
        } else if c == b'"' {
            // Plain string: keep an empty "" pair, drop the body. A
            // backslash-newline line continuation keeps its newline.
            out.push('"');
            out.push('"');
            i += 1;
            while i < len {
                let b = bytes[i];
                if b == b'\\' {
                    // The escaped byte cannot end the string; a line
                    // continuation must still keep its newline.
                    i += 1;
                    if i < len {
                        if bytes[i] == b'\n' {
                            out.push('\n');
                        }
                        i += 1;
                    }
                } else if b == b'"' {
                    i += 1;
                    break;
                } else if b == b'\n' {
                    out.push('\n');
                    i += 1;
                } else {
                    i += 1;
                }
            }
        } else if (c == b'r' || c == b'b') && is_raw_string_start(bytes, i) {
            // Raw or byte-raw string: keep an empty "" pair like a plain
            // string, drop the body, keep every newline (also when the
            // literal is never closed). The terminator is the closing quote
            // plus exactly `hashes` hashes; extra hashes fall through.
            out.push('"');
            out.push('"');
            let mut j = i;
            if bytes[j] == b'b' {
                j += 1;
            }
            j += 1; // skip the `r`
            let mut hashes = 0usize;
            while bytes.get(j) == Some(&b'#') {
                j += 1;
                hashes += 1;
            }
            j += 1; // skip the opening quote
            let mut closed = false;
            while j < len {
                let b = bytes[j];
                if b == b'\n' {
                    out.push('\n');
                    j += 1;
                } else if b == b'"' {
                    let mut k = j + 1;
                    while k < len && bytes[k] == b'#' {
                        k += 1;
                    }
                    if k - (j + 1) >= hashes {
                        i = j + 1 + hashes;
                        closed = true;
                        break;
                    }
                    j += 1;
                } else {
                    j += 1;
                }
            }
            if !closed {
                i = len;
            }
        } else if c == b'\'' {
            // Char literal, byte-char literal (the leading `b` is plain code)
            // or lifetime. An escape always means a literal; `'x'` is a
            // literal; `'a` followed by identifier bytes is a lifetime.
            if bytes.get(i + 1) == Some(&b'\\') {
                // Escape char literal: `'\''`, `'\n'`, `'\u{7b}'`, ...
                // Consume the first escape, then scan to the closing quote,
                // keeping every newline (arbitrary input must not lose lines).
                let mut j = i + 1;
                j += 1; // step onto the escaped byte
                if j < len {
                    if bytes[j] == b'\n' {
                        out.push('\n');
                    }
                    j += 1;
                }
                while j < len {
                    let b = bytes[j];
                    if b == b'\n' {
                        out.push('\n');
                        j += 1;
                    } else if b == b'\\' {
                        j += 1;
                        if j < len {
                            if bytes[j] == b'\n' {
                                out.push('\n');
                            }
                            j += 1;
                        }
                    } else if b == b'\'' {
                        j += 1;
                        break;
                    } else {
                        j += 1;
                    }
                }
                i = j;
            } else if bytes.get(i + 2) == Some(&b'\'') {
                // Single-byte char literal such as `'{'` or `'}'`.
                if bytes.get(i + 1) == Some(&b'\n') {
                    out.push('\n');
                }
                i += 3;
            } else if bytes
                .get(i + 1)
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
            {
                // Lifetime: keep the quote so `&'a Env` survives.
                out.push('\'');
                i += 1;
            } else {
                // Not an identifiable literal (arbitrary input): keep the
                // quote as plain code.
                out.push('\'');
                i += 1;
            }
        } else {
            out.push(c as char);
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

/// If `hash` points at `#`, return the index of the attribute's opening `[`
/// (allowing whitespace between `#` and `[`). Inner attributes `#![...]` are
/// not returned.
fn attr_bracket_index(bytes: &[u8], hash: usize) -> Option<usize> {
    if bytes.get(hash) != Some(&b'#') {
        return None;
    }
    let mut j = hash + 1;
    while j < bytes.len() && (bytes[j] as char).is_whitespace() {
        j += 1;
    }
    if bytes.get(j) == Some(&b'[') {
        Some(j)
    } else {
        None
    }
}

/// Match a test-only cfg attribute starting at `#` (`pos`). Returns the byte
/// index just past the closing `]` for `#[cfg(test)]` or
/// `#[cfg(all(test, ...))]` (whitespace-insensitive). `any(test, ...)` and
/// `not(test)` are not test-only and return `None`.
fn match_test_cfg_attribute(text: &str, pos: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let open = attr_bracket_index(bytes, pos)?;
    let mut i = open + 1;
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        match bytes[i] {
            b'[' => depth += 1,
            b']' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    if depth != 0 {
        return None;
    }
    let inner = &text[open + 1..i - 1];
    let compact: String = inner.chars().filter(|c| !c.is_whitespace()).collect();
    let is_test = if compact == "cfg(test)" {
        true
    } else if compact.starts_with("cfg(all(") && compact.ends_with("))") {
        let body = &compact["cfg(all(".len()..compact.len() - 2];
        let mut items: Vec<String> = Vec::new();
        let mut current = String::new();
        let mut nested = 0usize;
        for ch in body.chars() {
            match ch {
                '(' => {
                    nested += 1;
                    current.push(ch);
                }
                ')' => {
                    nested = nested.saturating_sub(1);
                    current.push(ch);
                }
                ',' if nested == 0 => items.push(std::mem::take(&mut current)),
                _ => current.push(ch),
            }
        }
        items.push(current);
        items.iter().any(|item| item == "test")
    } else {
        false
    };
    if is_test {
        Some(i)
    } else {
        None
    }
}

fn starts_with_word(hay: &[u8], word: &[u8]) -> bool {
    if hay.len() < word.len() || &hay[..word.len()] != word {
        return false;
    }
    !matches!(hay.get(word.len()), Some(b) if b.is_ascii_alphanumeric() || *b == b'_')
}

/// Starting just after a test-only cfg attribute, skip following attributes
/// and visibility/modifier keywords, then return the byte index just after the
/// annotated item's end (`;` terminator or matching `}` of its block).
fn find_item_end(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let mut i = start;
    loop {
        while i < len && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i < len && bytes[i] == b'#' {
            if let Some(open) = attr_bracket_index(bytes, i) {
                let mut depth = 0usize;
                i = open;
                while i < len {
                    match bytes[i] {
                        b'[' => depth += 1,
                        b']' => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                i += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                continue;
            }
        }
        if starts_with_word(&bytes[i..], b"pub") {
            i += 3;
            while i < len && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
            if i < len && bytes[i] == b'(' {
                let mut depth = 1usize;
                i += 1;
                while i < len && depth > 0 {
                    match bytes[i] {
                        b'(' => depth += 1,
                        b')' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    i += 1;
                }
            }
            continue;
        }
        let mut modifier = None;
        for kw in [
            b"async".as_slice(),
            b"unsafe".as_slice(),
            b"const".as_slice(),
            b"extern".as_slice(),
            b"default".as_slice(),
        ] {
            if starts_with_word(&bytes[i..], kw) {
                modifier = Some(kw.len());
                break;
            }
        }
        if let Some(l) = modifier {
            i += l;
            continue;
        }
        break;
    }
    let mut paren = 0usize;
    let mut bracket = 0usize;
    while i < len {
        match bytes[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b';' if paren == 0 && bracket == 0 => return i + 1,
            b'{' if paren == 0 && bracket == 0 => {
                let mut depth = 1usize;
                i += 1;
                while i < len && depth > 0 {
                    match bytes[i] {
                        b'{' => depth += 1,
                        b'}' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    i += 1;
                }
                return i;
            }
            _ => {}
        }
        i += 1;
    }
    len
}

/// Replace test-only cfg-annotated items with spaces, preserving every newline
/// so reported line numbers stay exact. Only `#[cfg(test)]` and
/// `#[cfg(all(test, ...))]` are blanked; `#[cfg(any(test, ...))]` and
/// `#[cfg(not(test))]` remain scanned.
fn blank_out_cfg_items(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            if let Some(attr_end) = match_test_cfg_attribute(text, i) {
                let end = find_item_end(bytes, attr_end);
                for b in &mut out[i..end] {
                    if *b != b'\n' {
                        *b = b' ';
                    }
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// Index of the `)` matching the `(` at `open`, if balanced.
fn matching_paren(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Split a parameter list on top-level commas (ignoring commas inside
/// `<...>`, `(...)`, `{...}` and `[...]`).
fn split_params(param_list: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let (mut angle, mut paren, mut brace, mut bracket) = (0usize, 0usize, 0usize, 0usize);
    for ch in param_list.chars() {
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
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}

/// Normalise one parameter: attributes stripped, `self` receivers normalised to
/// `self`, everything else reduced to the type after the first `:` with all
/// whitespace removed. Unnamed/pattern-less entries fall back to their trimmed
/// whitespace-free text.
fn normalise_param_type(param: &str) -> Option<String> {
    let stripped = strip_attributes(param);
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((_, ty)) = trimmed.split_once(':') {
        return Some(ty.chars().filter(|c| !c.is_whitespace()).collect());
    }
    let no_ws: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if no_ws == "self"
        || no_ws == "mutself"
        || no_ws == "&self"
        || no_ws == "&mutself"
        || (no_ws.starts_with("&'") && no_ws.ends_with("self"))
    {
        Some("self".to_string())
    } else {
        Some(no_ws)
    }
}

/// Parse normalised parameter types from the text between `(` and `)`.
fn parse_param_types(param_list: &str) -> Vec<String> {
    split_params(param_list)
        .iter()
        .filter_map(|p| normalise_param_type(p))
        .collect()
}

/// Parse the normalised return type that follows the parameter list. Attributes
/// and a `where` clause are ignored; `-> ()` and absent returns normalise to
/// the empty string.
fn parse_return_type(text: &str, close_paren: usize) -> String {
    let bytes = text.as_bytes();
    let tail_start = close_paren + 1;
    let mut i = tail_start;
    let mut paren = 0usize;
    let mut bracket = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b'{' | b';' if paren == 0 && bracket == 0 => break,
            _ => {}
        }
        i += 1;
    }
    let tail = &text[tail_start..i.min(text.len())];
    let stripped = strip_attributes(tail);
    // Cut at a top-level `where` keyword token.
    let mut cut = stripped.len();
    let sbytes = stripped.as_bytes();
    let mut k = 0usize;
    while k < sbytes.len() {
        if sbytes[k].is_ascii_alphabetic() || sbytes[k] == b'_' {
            let st = k;
            while k < sbytes.len() && (sbytes[k].is_ascii_alphanumeric() || sbytes[k] == b'_') {
                k += 1;
            }
            if &stripped[st..k] == "where" {
                cut = st;
                break;
            }
        } else {
            k += 1;
        }
    }
    let sig = stripped[..cut].trim();
    let Some(rest) = sig.strip_prefix("->") else {
        return String::new();
    };
    let normalised: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
    if normalised.is_empty() || normalised == "()" {
        String::new()
    } else {
        normalised
    }
}

fn type_text_no_ws(ty: &syn::Type) -> String {
    ty.to_token_stream()
        .to_string()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

fn expr_text_no_ws(expr: &syn::Expr) -> String {
    expr.to_token_stream()
        .to_string()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

fn macro_name(path: &syn::Path) -> Option<String> {
    path.segments.last().map(|s| s.ident.to_string())
}

fn is_diverging_macro(path: &syn::Path) -> bool {
    matches!(
        macro_name(path).as_deref(),
        Some("panic" | "todo" | "unreachable" | "unimplemented" | "abort")
    )
}

struct FlowOut {
    exits: Vec<AuthFormula>,
    updates: Vec<AuthFormula>,
    calls: Vec<CallSite>,
}

struct FlowState {
    state: AuthFormula,
    diverged: bool,
}

impl FlowState {
    fn continuing(state: AuthFormula) -> Self {
        FlowState {
            state,
            diverged: false,
        }
    }

    fn diverging() -> Self {
        FlowState {
            state: AuthFormula::False,
            diverged: true,
        }
    }
}

fn combine_branches(a: FlowState, b: FlowState) -> FlowState {
    match (a.diverged, b.diverged) {
        (true, true) => FlowState::diverging(),
        (true, false) => b,
        (false, true) => a,
        (false, false) => FlowState::continuing(AuthFormula::and(vec![a.state, b.state])),
    }
}

fn record_call(ident: Option<String>, state: AuthFormula, out: &mut FlowOut) -> FlowState {
    let Some(name) = ident else {
        return FlowState::continuing(state);
    };
    let is_update = name.contains("update_current_contract");
    if is_update {
        out.updates.push(state.clone());
    }
    if name.contains("require_auth") {
        return FlowState::continuing(AuthFormula::True);
    }
    if !is_update {
        out.calls.push(CallSite {
            name: name.clone(),
            auth_before: state.clone(),
        });
        let next = AuthFormula::or(vec![state, AuthFormula::atom(name)]);
        return FlowState::continuing(next);
    }
    FlowState::continuing(state)
}

fn flow_exprs<'e, I>(exprs: I, mut state: AuthFormula, out: &mut FlowOut) -> FlowState
where
    I: IntoIterator<Item = &'e syn::Expr>,
{
    for expr in exprs {
        let fs = flow_expr(expr, state, out);
        if fs.diverged {
            return fs;
        }
        state = fs.state;
    }
    FlowState::continuing(state)
}

fn flow_expr(expr: &syn::Expr, state: AuthFormula, out: &mut FlowOut) -> FlowState {
    match expr {
        syn::Expr::Array(e) => flow_exprs(e.elems.iter(), state, out),
        syn::Expr::Assign(e) => {
            let left = flow_expr(&e.left, state, out);
            if left.diverged {
                return left;
            }
            flow_expr(&e.right, left.state, out)
        }
        syn::Expr::Async(_) | syn::Expr::Closure(_) => FlowState::continuing(state),
        syn::Expr::Await(e) => flow_expr(&e.base, state, out),
        syn::Expr::Binary(e) => {
            let left = flow_expr(&e.left, state, out);
            if left.diverged {
                return left;
            }
            if matches!(e.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
                // Short-circuit RHS may not run, so any auth inside it does
                // not dominate code after the expression. Still record
                // updates/returns reachable through it.
                let _ = flow_expr(&e.right, left.state.clone(), out);
                FlowState::continuing(left.state)
            } else {
                flow_expr(&e.right, left.state, out)
            }
        }
        syn::Expr::Block(e) => flow_block(&e.block, state, out),
        syn::Expr::Break(e) => {
            if let Some(inner) = &e.expr {
                let fs = flow_expr(inner, state, out);
                if fs.diverged {
                    return fs;
                }
            }
            FlowState::diverging()
        }
        syn::Expr::Call(e) => {
            let mut cur = state;
            if !matches!(&*e.func, syn::Expr::Path(_)) {
                let fs = flow_expr(&e.func, cur, out);
                if fs.diverged {
                    return fs;
                }
                cur = fs.state;
            }
            let args = flow_exprs(e.args.iter(), cur, out);
            if args.diverged {
                return args;
            }
            let ident = match &*e.func {
                syn::Expr::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
                _ => None,
            };
            record_call(ident, args.state, out)
        }
        syn::Expr::Cast(e) => flow_expr(&e.expr, state, out),
        syn::Expr::Const(e) => flow_block(&e.block, state, out),
        syn::Expr::Field(e) => flow_expr(&e.base, state, out),
        syn::Expr::ForLoop(e) => {
            let iter = flow_expr(&e.expr, state.clone(), out);
            if iter.diverged {
                return iter;
            }
            // The loop body may run zero or more times; record anything
            // reachable inside it, but auth inside does not dominate after.
            let _ = flow_block(&e.body, iter.state.clone(), out);
            FlowState::continuing(iter.state)
        }
        syn::Expr::Group(e) => flow_expr(&e.expr, state, out),
        syn::Expr::If(e) => {
            let cond = flow_expr(&e.cond, state, out);
            if cond.diverged {
                return cond;
            }
            let then_fs = flow_block(&e.then_branch, cond.state.clone(), out);
            let else_fs = match &e.else_branch {
                Some((_, else_expr)) => flow_expr(else_expr, cond.state, out),
                None => FlowState::continuing(cond.state),
            };
            combine_branches(then_fs, else_fs)
        }
        syn::Expr::Index(e) => {
            let base = flow_expr(&e.expr, state, out);
            if base.diverged {
                return base;
            }
            flow_expr(&e.index, base.state, out)
        }
        syn::Expr::Infer(_) | syn::Expr::Lit(_) | syn::Expr::Path(_) => {
            FlowState::continuing(state)
        }
        syn::Expr::Let(e) => flow_expr(&e.expr, state, out),
        syn::Expr::Loop(e) => {
            // Conservative: auth in a loop body is not guaranteed after it
            // (a break may happen on an unauthenticated iteration/path).
            let _ = flow_block(&e.body, state.clone(), out);
            FlowState::continuing(state)
        }
        syn::Expr::Macro(e) => {
            if is_diverging_macro(&e.mac.path) {
                FlowState::diverging()
            } else {
                FlowState::continuing(state)
            }
        }
        syn::Expr::Match(e) => {
            let scrut = flow_expr(&e.expr, state, out);
            if scrut.diverged {
                return scrut;
            }
            let mut continuing = Vec::new();
            for arm in &e.arms {
                let mut arm_state = scrut.state.clone();
                if let Some((_, guard)) = &arm.guard {
                    let g = flow_expr(guard, arm_state, out);
                    if g.diverged {
                        continue;
                    }
                    arm_state = g.state;
                }
                let body = flow_expr(&arm.body, arm_state, out);
                if !body.diverged {
                    continuing.push(body.state);
                }
            }
            if continuing.is_empty() {
                FlowState::diverging()
            } else {
                FlowState::continuing(AuthFormula::and(continuing))
            }
        }
        syn::Expr::MethodCall(e) => {
            let recv = flow_expr(&e.receiver, state, out);
            if recv.diverged {
                return recv;
            }
            let args = flow_exprs(e.args.iter(), recv.state, out);
            if args.diverged {
                return args;
            }
            record_call(Some(e.method.to_string()), args.state, out)
        }
        syn::Expr::Paren(e) => flow_expr(&e.expr, state, out),
        syn::Expr::Range(e) => {
            let mut cur = state;
            if let Some(start) = &e.start {
                let fs = flow_expr(start, cur, out);
                if fs.diverged {
                    return fs;
                }
                cur = fs.state;
            }
            if let Some(end) = &e.end {
                let fs = flow_expr(end, cur, out);
                if fs.diverged {
                    return fs;
                }
                cur = fs.state;
            }
            FlowState::continuing(cur)
        }
        syn::Expr::RawAddr(e) => flow_expr(&e.expr, state, out),
        syn::Expr::Reference(e) => flow_expr(&e.expr, state, out),
        syn::Expr::Repeat(e) => {
            let val = flow_expr(&e.expr, state, out);
            if val.diverged {
                return val;
            }
            flow_expr(&e.len, val.state, out)
        }
        syn::Expr::Return(e) => {
            let mut cur = state;
            if let Some(inner) = &e.expr {
                let fs = flow_expr(inner, cur, out);
                if fs.diverged {
                    return fs;
                }
                cur = fs.state;
            }
            out.exits.push(cur);
            FlowState::diverging()
        }
        syn::Expr::Struct(e) => {
            let fields = flow_exprs(e.fields.iter().map(|f| &f.expr), state, out);
            if fields.diverged {
                return fields;
            }
            match &e.rest {
                Some(rest) => flow_expr(rest, fields.state, out),
                None => fields,
            }
        }
        syn::Expr::Try(e) => {
            let inner = flow_expr(&e.expr, state, out);
            if inner.diverged {
                return inner;
            }
            // `?` may return early on the error path with the current auth
            // state; the success path continues in the same state.
            out.exits.push(inner.state.clone());
            inner
        }
        syn::Expr::TryBlock(e) => flow_block(&e.block, state, out),
        syn::Expr::Tuple(e) => flow_exprs(e.elems.iter(), state, out),
        syn::Expr::Unary(e) => flow_expr(&e.expr, state, out),
        syn::Expr::Unsafe(e) => flow_block(&e.block, state, out),
        syn::Expr::While(e) => {
            let cond = flow_expr(&e.cond, state, out);
            if cond.diverged {
                return cond;
            }
            let _ = flow_block(&e.body, cond.state.clone(), out);
            FlowState::continuing(cond.state)
        }
        _ => FlowState::continuing(state),
    }
}

fn flow_block(block: &syn::Block, mut state: AuthFormula, out: &mut FlowOut) -> FlowState {
    for stmt in &block.stmts {
        match stmt {
            syn::Stmt::Local(local) => {
                if let Some(init) = &local.init {
                    let fs = flow_expr(&init.expr, state, out);
                    if fs.diverged {
                        return fs;
                    }
                    state = fs.state;
                    if let Some((_, diverge)) = &init.diverge {
                        // `let ... else { ... }`: the else path must diverge;
                        // record any return/panic exits from it, while the
                        // successful binding path keeps the init's state.
                        let _ = flow_expr(diverge, state.clone(), out);
                    }
                }
            }
            syn::Stmt::Item(_) => {}
            syn::Stmt::Expr(expr, _) => {
                let fs = flow_expr(expr, state, out);
                if fs.diverged {
                    return fs;
                }
                state = fs.state;
            }
            syn::Stmt::Macro(m) => {
                if is_diverging_macro(&m.mac.path) {
                    return FlowState::diverging();
                }
            }
        }
    }
    FlowState::continuing(state)
}

fn analyze_auth_block(block: &syn::Block) -> (AuthFormula, Option<AuthFormula>, Vec<CallSite>) {
    let mut out = FlowOut {
        exits: Vec::new(),
        updates: Vec::new(),
        calls: Vec::new(),
    };
    let fallthrough = flow_block(block, AuthFormula::False, &mut out);
    if !fallthrough.diverged {
        out.exits.push(fallthrough.state);
    }
    let auth_formula = if out.exits.is_empty() {
        AuthFormula::False
    } else {
        AuthFormula::and(out.exits)
    };
    let update_formula = if out.updates.is_empty() {
        None
    } else {
        Some(AuthFormula::and(out.updates))
    };
    (auth_formula, update_formula, out.calls)
}

fn heuristic_auth_flow(
    body: &str,
    has_require_auth: bool,
    has_update: bool,
) -> (AuthFormula, Option<AuthFormula>, Vec<CallSite>) {
    let called = extract_called_ids(body);
    let formula = if has_require_auth {
        AuthFormula::True
    } else {
        AuthFormula::or(called.iter().cloned().map(AuthFormula::Atom).collect())
    };
    // Without a syntax tree, call-order is unknown: preserve the historical
    // conservative behaviour where a caller that is auth-enforcing anywhere
    // protects calls to helpers it makes.
    let call_sites = called
        .into_iter()
        .map(|name| CallSite {
            name,
            auth_before: formula.clone(),
        })
        .collect();
    let update_formula = if has_update {
        Some(formula.clone())
    } else {
        None
    };
    (formula, update_formula, call_sites)
}

struct ImplCtx {
    target: String,
    in_contractimpl: bool,
    is_trait_impl: bool,
}

struct AstFnCollector<'a> {
    text: &'a str,
    fns: Vec<FnInfo>,
    ctx: Vec<ImplCtx>,
}

impl<'a> AstFnCollector<'a> {
    fn body_text(&self, block: &syn::Block) -> String {
        let open = block.brace_token.span.open().byte_range();
        let close = block.brace_token.span.close().byte_range();
        if open.start < close.start
            && close.start <= self.text.len()
            && open.start < self.text.len()
            && self.text.is_char_boundary(open.start + 1)
            && self.text.is_char_boundary(close.start)
            && &self.text[open.start..=open.start] == "{"
            && &self.text[close.start..=close.start] == "}"
        {
            sanitise(&self.text[open.start + 1..close.start])
        } else {
            sanitise(&block.to_token_stream().to_string())
        }
    }

    fn ast_param_types(sig: &syn::Signature) -> Vec<String> {
        sig.inputs
            .iter()
            .map(|arg| match arg {
                syn::FnArg::Receiver(recv) => {
                    if recv.colon_token.is_some() {
                        type_text_no_ws(&recv.ty)
                    } else {
                        "self".to_string()
                    }
                }
                syn::FnArg::Typed(pat_ty) => type_text_no_ws(&pat_ty.ty),
            })
            .collect()
    }

    fn ast_return_type(sig: &syn::Signature) -> String {
        match &sig.output {
            syn::ReturnType::Default => String::new(),
            syn::ReturnType::Type(_, ty) => {
                let text = type_text_no_ws(ty);
                if text.is_empty() || text == "()" {
                    String::new()
                } else {
                    text
                }
            }
        }
    }

    fn record_fn(&mut self, vis: &syn::Visibility, sig: &syn::Signature, block: &syn::Block) {
        let body = self.body_text(block);
        let has_require_auth = body.contains("require_auth");
        let has_update = body.contains("update_current_contract");
        let (auth_formula, mut update_formula, call_sites) = analyze_auth_block(block);
        if has_update && update_formula.is_none() {
            update_formula = Some(auth_formula.clone());
        }
        let param_types = Self::ast_param_types(sig);
        let (impl_target, in_contractimpl, is_trait_impl) = match self.ctx.last() {
            Some(ctx) => (
                Some(ctx.target.clone()),
                ctx.in_contractimpl,
                ctx.is_trait_impl,
            ),
            None => (None, false, false),
        };
        self.fns.push(FnInfo {
            name: sig.ident.to_string(),
            is_pub: matches!(vis, syn::Visibility::Public(_)),
            params: param_types.len(),
            param_types,
            return_type: Self::ast_return_type(sig),
            has_require_auth,
            has_update_current_contract: has_update,
            line: sig.fn_token.span.start().line.max(1),
            body,
            impl_target,
            in_contractimpl,
            is_trait_impl,
            auth_formula,
            update_formula,
            call_sites,
        });
    }
}

fn attr_is_contractimpl(attr: &syn::Attribute) -> bool {
    attr.path()
        .segments
        .last()
        .is_some_and(|s| s.ident == "contractimpl")
}

impl<'ast, 'a> Visit<'ast> for AstFnCollector<'a> {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.record_fn(&node.vis, &node.sig, &node.block);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.record_fn(&node.vis, &node.sig, &node.block);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if let Some(block) = &node.default {
            // Trait default methods have no visibility keyword; they are not
            // `pub` until implemented.
            self.record_fn(&syn::Visibility::Inherited, &node.sig, block);
        }
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        let mut head = String::new();
        if let Some((_, path, _)) = &node.trait_ {
            head.push_str(&path.to_token_stream().to_string());
            head.push_str(" for ");
        }
        head.push_str(&node.self_ty.to_token_stream().to_string());
        let (target, is_trait_impl) = normalise_impl_target(&head);
        let in_contractimpl = node.attrs.iter().any(attr_is_contractimpl);
        self.ctx.push(ImplCtx {
            target,
            in_contractimpl,
            is_trait_impl,
        });
        visit::visit_item_impl(self, node);
        self.ctx.pop();
    }
}

struct EnumCollector {
    enums: Vec<EnumInfo>,
}

impl<'ast> Visit<'ast> for EnumCollector {
    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        let mut variants = Vec::new();
        let mut variant_shapes = Vec::new();
        for variant in &node.variants {
            let name = variant.ident.to_string();
            let mut shape = name.clone();
            match &variant.fields {
                syn::Fields::Unit => {}
                syn::Fields::Unnamed(fields) => {
                    shape.push('(');
                    for (i, field) in fields.unnamed.iter().enumerate() {
                        if i > 0 {
                            shape.push(',');
                        }
                        shape.push_str(&type_text_no_ws(&field.ty));
                    }
                    shape.push(')');
                }
                syn::Fields::Named(fields) => {
                    shape.push('{');
                    for (i, field) in fields.named.iter().enumerate() {
                        if i > 0 {
                            shape.push(',');
                        }
                        if let Some(ident) = &field.ident {
                            shape.push_str(&ident.to_string());
                        }
                        shape.push(':');
                        shape.push_str(&type_text_no_ws(&field.ty));
                    }
                    shape.push('}');
                }
            }
            if let Some((_, discrim)) = &variant.discriminant {
                shape.push('=');
                shape.push_str(&expr_text_no_ws(discrim));
            }
            variants.push(name);
            variant_shapes.push(shape);
        }
        self.enums.push(EnumInfo {
            name: node.ident.to_string(),
            variants,
            variant_shapes,
            line: node.enum_token.span.start().line.max(1),
        });
    }
}

fn extract_functions_ast(text: &str, file: &syn::File) -> Vec<FnInfo> {
    let mut collector = AstFnCollector {
        text,
        fns: Vec::new(),
        ctx: Vec::new(),
    };
    collector.visit_file(file);
    collector.fns
}

fn extract_enums_ast(file: &syn::File) -> Vec<EnumInfo> {
    let mut collector = EnumCollector { enums: Vec::new() };
    collector.visit_file(file);
    collector.enums
}

pub fn extract_functions(text: &str) -> Result<Vec<FnInfo>> {
    if let Ok(file) = syn::parse_file(text) {
        return Ok(extract_functions_ast(text, &file));
    }
    extract_functions_heuristic(text)
}

fn extract_functions_heuristic(text: &str) -> Result<Vec<FnInfo>> {
    let impls = extract_impls(text);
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
        let (param_types, return_type) = match text[pos..].find('(') {
            Some(rel_open) => {
                let open = pos + rel_open;
                match matching_paren(text, open) {
                    Some(close) => (
                        parse_param_types(&text[open + 1..close]),
                        parse_return_type(text, close),
                    ),
                    None => (Vec::new(), String::new()),
                }
            }
            None => (Vec::new(), String::new()),
        };
        let params = param_types.len();
        let blk = impls.iter().find(|blk| pos > blk.start && pos < blk.end);
        let impl_target = blk.map(|blk| blk.target.clone());
        let in_contractimpl = blk.is_some_and(|blk| blk.in_contractimpl);
        let is_trait_impl = blk.is_some_and(|blk| blk.is_trait_impl);
        let has_require_auth = body.contains("require_auth");
        let has_update_current_contract = body.contains("update_current_contract");
        let (auth_formula, update_formula, call_sites) =
            heuristic_auth_flow(&body, has_require_auth, has_update_current_contract);
        fns.push(FnInfo {
            name,
            is_pub,
            params,
            param_types,
            return_type,
            has_require_auth,
            has_update_current_contract,
            line: line_of(text, pos),
            body,
            impl_target,
            in_contractimpl,
            is_trait_impl,
            auth_formula,
            update_formula,
            call_sites,
        });
        search = end.max(pos + 3);
    }
    Ok(fns)
}

/// One located `impl` item: the byte range of its brace group, the
/// normalised type it implements and whether it is a `#[contractimpl]` block
/// or a trait impl.
struct ImplBlock {
    start: usize,
    end: usize,
    target: String,
    in_contractimpl: bool,
    is_trait_impl: bool,
}

/// True when the `impl` keyword at `pos` is directly preceded (ignoring
/// whitespace and other attributes) by a `#[contractimpl]` or
/// `#[contractimpl(...)]` attribute.
fn preceded_by_contractimpl(text: &str, pos: usize) -> bool {
    let bytes = text.as_bytes();
    let mut end = pos;
    loop {
        while end > 0 && (bytes[end - 1] as char).is_whitespace() {
            end -= 1;
        }
        if end == 0 || bytes[end - 1] != b']' {
            return false;
        }
        // Find the matching `[` for this attribute group (depth handles
        // nested brackets such as `#[contractimpl(contracttrait)]`).
        let mut depth = 0usize;
        let mut i = end - 1;
        let mut start = None;
        loop {
            match bytes[i] {
                b']' => depth += 1,
                b'[' => {
                    depth -= 1;
                    if depth == 0 {
                        start = Some(i);
                        break;
                    }
                }
                _ => {}
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
        let Some(start) = start else {
            return false;
        };
        if start == 0 || bytes[start - 1] != b'#' {
            return false;
        }
        let attr = &text[start + 1..end - 1];
        let attr_name = attr
            .split(|c: char| c == '(' || c.is_whitespace() || c == ':')
            .next()
            .unwrap_or("");
        if attr_name == "contractimpl" {
            return true;
        }
        end = start - 1;
    }
}

/// Locate every `impl` item in sanitised source. Occurrences without a
/// balanced brace group (arbitrary input) are skipped so parsing never fails
/// on them.
fn extract_impls(text: &str) -> Vec<ImplBlock> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(rel) = text[i..].find("impl") {
        let pos = i + rel;
        i = pos + 4;
        // Bare keyword only: `ImplTrait`, `impl_blocks`, `#impl` do not count.
        if pos > 0 {
            let prev = bytes[pos - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' || prev == b'#' {
                continue;
            }
        }
        if bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            continue;
        }
        let Ok((_, close)) = braced_body(text, pos) else {
            continue;
        };
        let Some(open_rel) = text[pos..].find('{') else {
            continue;
        };
        let open = pos + open_rel;
        let head = &text[pos + 4..open];
        let (target, is_trait_impl) = normalise_impl_target(head);
        out.push(ImplBlock {
            start: pos,
            end: close,
            target,
            in_contractimpl: preceded_by_contractimpl(text, pos),
            is_trait_impl,
        });
        i = close + 1;
    }
    out
}

/// Normalise the `impl` head into a pairing key: drop the generic parameter
/// list right after `impl`, cut `where` clauses, split trait impls at the
/// last top-level ` for `, then reduce each side to its last path segment
/// with generic arguments cut. `impl Vault`, `impl super::Vault` and
/// `impl crate::storage::Vault` all normalise to `Vault`; a trait impl keeps
/// the trait side so `impl Vault` and `impl FungibleToken for Vault` get
/// different keys (their same-name functions must not be paired). The second
/// return value is true for trait impls.
fn normalise_impl_target(head: &str) -> (String, bool) {
    let mut rest = head.trim();
    if rest.starts_with('<') {
        let mut depth = 0usize;
        let mut end = 0usize;
        for (idx, ch) in rest.char_indices() {
            match ch {
                '<' => depth += 1,
                '>' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = idx + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &rest[end..];
    }
    if let Some(rel) = rest.find(" where ") {
        rest = &rest[..rel];
    }
    // Trait impls: split at the last top-level ` for `.
    let mut split = None;
    for (idx, _) in rest.match_indices(" for ") {
        let before = &rest[..idx];
        let paren = before
            .matches('(')
            .count()
            .saturating_sub(before.matches(')').count());
        let angle = before
            .matches('<')
            .count()
            .saturating_sub(before.matches('>').count());
        if paren == 0 && angle == 0 {
            split = Some(idx);
        }
    }
    let (trait_side, type_side) = match split {
        Some(f) => (&rest[..f], &rest[f + 5..]),
        None => ("", rest),
    };
    let norm = |side: &str| -> String {
        let trimmed = side.trim();
        let seg = trimmed.rsplit("::").next().unwrap_or(trimmed).trim();
        seg.split('<').next().unwrap_or(seg).trim().to_string()
    };
    let ty = norm(type_side);
    if trait_side.trim().is_empty() {
        (ty, false)
    } else {
        (format!("{}:{}", norm(trait_side), ty), true)
    }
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
    if let Ok(file) = syn::parse_file(text) {
        return Ok(extract_enums_ast(&file));
    }
    extract_enums_heuristic(text)
}

fn extract_enums_heuristic(text: &str) -> Result<Vec<EnumInfo>> {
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

fn has_tests_dir_component(rel_path: &Path) -> bool {
    rel_path
        .components()
        .any(|comp| matches!(comp, std::path::Component::Normal(c) if c == "tests"))
}

/// Slash-separated path of the nearest ancestor directory of `rel` (relative
/// to `root`) that holds a `Cargo.toml`: the crate the file belongs to.
/// Empty when no `Cargo.toml` exists between the file and the root, in which
/// case move resolution falls back to the whole tree (single-crate trees and
/// ad-hoc test trees behave exactly as before).
fn crate_root_of(root: &Path, rel: &Path) -> String {
    let mut prefix = PathBuf::new();
    let mut found = String::new();
    for comp in rel.components() {
        if !matches!(comp, std::path::Component::Normal(_)) {
            continue;
        }
        prefix.push(comp);
        if root.join(&prefix).join("Cargo.toml").is_file() {
            found = prefix.to_string_lossy().replace('\\', "/");
        }
    }
    found
}

/// Relative paths (slash-separated) of every directory under `root` that
/// holds a `Cargo.toml`, using the same directory exclusions as
/// `read_sources`. Used to tell a renamed/removed crate (manifest gone) from
/// a crate that still exists in the candidate tree.
fn crate_dirs(root: &Path) -> HashSet<String> {
    let mut crates = HashSet::new();
    crates.insert(String::new());
    let mut stack: Vec<(PathBuf, String)> = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        if dir.join("Cargo.toml").is_file() {
            crates.insert(rel.clone());
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.is_empty()
                || name.starts_with('.')
                || name == "target"
                || name == "tests"
                || name == "fuzz"
                || name == "benches"
            {
                continue;
            }
            let child = if rel.is_empty() {
                name.to_string()
            } else {
                format!("{rel}/{name}")
            };
            stack.push((path, child));
        }
    }
    crates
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
            // `target`, `tests`, `fuzz` and `benches` are build/test-only
            // conventions and never shipped entry points; `examples` is real
            // code and stays scanned.
            if name.starts_with('.')
                || name == "target"
                || name == "tests"
                || name == "fuzz"
                || name == "benches"
            {
                continue;
            }
            let rel_path = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            if path.is_dir() {
                stack.push(path);
            } else if name.ends_with(".rs") {
                if name == "tests.rs" || name == "test.rs" {
                    continue;
                }
                if has_tests_dir_component(&rel_path) {
                    continue;
                }
                let raw = fs::read_to_string(&path)
                    .with_context(|| format!("reading {}", path.display()))?;
                // Hash the raw bytes BEFORE sanitising so identical files in
                // the baseline and candidate trees compare equal.
                let content_hash = sha256_hex(raw.as_bytes());
                let text = sanitise(&raw);
                let text = blank_out_cfg_items(&text);
                let rel = rel_path.to_string_lossy().replace('\\', "/");
                let crate_root = crate_root_of(root, &rel_path);
                let functions =
                    extract_functions(&text).with_context(|| format!("parsing {rel}"))?;
                let enums = extract_enums(&text).with_context(|| format!("parsing {rel}"))?;
                files.push(SourceFile {
                    rel,
                    content_hash,
                    crate_root,
                    functions,
                    enums,
                });
            }
        }
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(files)
}

/// Every identifier immediately followed (after optional whitespace) by `(`
/// in a sanitised function body. `helper(`, `Self::helper(` and
/// `auth::helper(` all yield `helper`. Nested calls inside argument lists are
/// also found because scanning resumes within the call's parentheses.
fn extract_called_ids(body: &str) -> Vec<String> {
    let bytes = body.as_bytes();
    let mut ids = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &body[start..i];
            let mut j = i;
            while j < bytes.len() && (bytes[j] as char).is_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'(' {
                ids.push(ident.to_string());
            }
        } else {
            i += 1;
        }
    }
    ids
}

/// Least fixpoint: a function is auth-enforcing when its body directly
/// contains `require_auth` (which includes `require_auth_for_args`) or calls a
/// helper name for which *every* definition in the same tree is
/// auth-enforcing. Cycles without a direct check never become auth-enforcing.
fn compute_auth_enforcing(functions: &[&FnInfo]) -> Vec<bool> {
    let n = functions.len();
    let mut is_auth: Vec<bool> = functions.iter().map(|f| f.has_require_auth).collect();
    let mut name_to_indices: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, f) in functions.iter().enumerate() {
        name_to_indices.entry(f.name.clone()).or_default().push(i);
    }
    let called: Vec<Vec<String>> = functions
        .iter()
        .map(|f| extract_called_ids(&f.body))
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..n {
            if is_auth[i] {
                continue;
            }
            for name in &called[i] {
                if let Some(indices) = name_to_indices.get(name) {
                    if indices.iter().all(|&j| is_auth[j]) {
                        is_auth[i] = true;
                        changed = true;
                        break;
                    }
                }
            }
        }
    }
    is_auth
}

/// Contract-entry-point predicate. When `gate_on_contractimpl` is true (the
/// tree declares at least one `#[contractimpl]` block) only functions inside
/// a `#[contractimpl]` block count: a `pub fn` there, or any method of a
/// trait impl (trait impl methods cannot carry `pub`). Free helpers and
/// inherent helper impls are then out of scope for entry-point rules. When no
/// `#[contractimpl]` exists anywhere in the tree (small synthetic fixtures),
/// the older `pub fn` rule is kept so single-file inputs still work.
fn is_entry_point(f: &FnInfo, gate_on_contractimpl: bool) -> bool {
    if f.name == "__constructor" {
        return false;
    }
    if !gate_on_contractimpl {
        return f.is_pub;
    }
    f.in_contractimpl && (f.is_pub || f.is_trait_impl)
}

/// True when the candidate tree contains an entry point with exactly this
/// signature (name, parameter count, normalised parameter types and return
/// type). Used to tell a moved entry point from a removed one: a baseline
/// entry point that reappears verbatim elsewhere in the candidate tree was
/// moved, not deleted, and must not be reported. When `crate_root` is
/// non-empty and that crate still exists in the candidate tree, the search is
/// scoped to it: a same-signature function in a *different* crate of the same
/// repository is a different contract's entry point, not proof that this one
/// survived. A crate that disappeared entirely (a package rename, such as
/// `pulse_token` -> `stellar_trade_token`) falls back to the whole tree so
/// the renamed contract's entry points are still recognised as moved.
#[allow(clippy::too_many_arguments)]
fn candidate_has_signature(
    cand: &[SourceFile],
    cand_crates: &HashSet<String>,
    name: &str,
    params: usize,
    param_types: &[String],
    return_type: &str,
    crate_root: &str,
    gate_on_contractimpl: bool,
) -> bool {
    let crate_present = crate_root.is_empty() || cand_crates.contains(crate_root);
    cand.iter()
        .filter(|sf| !crate_present || crate_root.is_empty() || sf.crate_root == crate_root)
        .any(|sf| {
            sf.functions.iter().any(|g| {
                is_entry_point(g, gate_on_contractimpl)
                    && g.name == name
                    && g.params == params
                    && g.param_types == param_types
                    && g.return_type == return_type
            })
        })
}

/// Pair a baseline entry point with its candidate counterpart: prefer the
/// same-name function inside the same `impl` block (the same implementing
/// type) and fall back to the first same-name function in the file. Name-only
/// pairing mispairs trait methods with inherent helpers that share a name —
/// the corpus' dominant false-positive class. Under contract-entry-point
/// gating only candidate entry points are pairing targets, so a removed entry
/// point is not matched to a same-name helper outside `#[contractimpl]`.
fn pair_candidate<'a>(
    cf: &'a SourceFile,
    f: &FnInfo,
    gate_on_contractimpl: bool,
) -> Option<(usize, &'a FnInfo)> {
    let eligible = |g: &FnInfo| !gate_on_contractimpl || is_entry_point(g, gate_on_contractimpl);
    if let Some(target) = &f.impl_target {
        if let Some(found) = cf.functions.iter().enumerate().find(|(_, g)| {
            eligible(g) && g.impl_target.as_deref() == Some(target.as_str()) && g.name == f.name
        }) {
            return Some(found);
        }
    }
    cf.functions
        .iter()
        .enumerate()
        .find(|(_, g)| eligible(g) && g.name == f.name)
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

    // A candidate file whose raw bytes are identical to its baseline
    // counterpart introduces no change, so no diff rule (and no
    // upgrade-unprotected finding) may fire on it. Without a baseline every
    // file is treated as changed, keeping the single-tree behaviour.
    let unchanged: HashSet<String> = match &base {
        Some(base) => {
            let base_hashes: HashMap<&str, &str> = base
                .iter()
                .map(|sf| (sf.rel.as_str(), sf.content_hash.as_str()))
                .collect();
            cand.iter()
                .filter(|cf| base_hashes.get(cf.rel.as_str()) == Some(&cf.content_hash.as_str()))
                .map(|cf| cf.rel.clone())
                .collect()
        }
        None => HashSet::new(),
    };

    // A tree that uses `#[contractimpl]` anywhere is gated on it: entry-point
    // rules then fire only for exported contract entry points, not helpers.
    let gate_on_contractimpl = base
        .iter()
        .flat_map(|files| files.iter())
        .chain(cand.iter())
        .any(|sf| sf.functions.iter().any(|f| f.in_contractimpl));
    let cand_crates = crate_dirs(candidate);

    let mut findings: Vec<Finding> = Vec::new();
    let mut counters = std::collections::HashMap::<String, usize>::new();
    let mut next = |rule: &str| {
        let c = counters.entry(rule.to_string()).or_insert(0);
        *c += 1;
        *c
    };

    // Flatten the candidate tree so auth resolution and reachability work
    // across files/modules (name-based; duplicates are handled conservatively).
    let mut cand_flat: Vec<(&str, &FnInfo)> = Vec::new();
    let mut cand_prefix: Vec<usize> = Vec::with_capacity(cand.len());
    for sf in &cand {
        cand_prefix.push(cand_flat.len());
        for f in &sf.functions {
            cand_flat.push((sf.rel.as_str(), f));
        }
    }
    let cand_refs: Vec<&FnInfo> = cand_flat.iter().map(|(_, f)| *f).collect();
    let cand_auth = compute_auth_enforcing(&cand_refs);

    // --- upgrade-unprotected: protected when auth-enforcing directly or via a
    // helper, or when every path from a public entry point passes through an
    // auth-enforcing function; unreferenced private swap helpers stay flagged.
    {
        let n = cand_flat.len();
        let mut name_to_indices: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, (_, f)) in cand_flat.iter().enumerate() {
            name_to_indices.entry(f.name.as_str()).or_default().push(i);
        }
        let mut rev: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut incoming: Vec<usize> = vec![0; n];
        for (i, (_, f)) in cand_flat.iter().enumerate() {
            let mut targets: Vec<usize> = Vec::new();
            for name in extract_called_ids(&f.body) {
                if let Some(indices) = name_to_indices.get(name.as_str()) {
                    for &j in indices {
                        if !targets.contains(&j) {
                            targets.push(j);
                        }
                    }
                }
            }
            for &j in &targets {
                rev[j].push(i);
                if j != i {
                    incoming[j] += 1;
                }
            }
        }
        for s in 0..n {
            let (file, f) = cand_flat[s];
            if !f.has_update_current_contract || cand_auth[s] {
                continue;
            }
            // An unchanged file already carried this upgrade path in the
            // baseline; it is not a regression introduced by this change.
            if unchanged.contains(file) {
                continue;
            }
            // Public entry points reachable to `s` over paths on which every
            // function (start and swap caller included) is non-auth-enforcing.
            let mut visited = vec![false; n];
            let mut stack: Vec<usize> = vec![s];
            let mut entries: Vec<usize> = Vec::new();
            visited[s] = true;
            while let Some(cur) = stack.pop() {
                let (_, cf) = cand_flat[cur];
                if is_entry_point(cf, gate_on_contractimpl) {
                    entries.push(cur);
                }
                for &prev in &rev[cur] {
                    if !visited[prev] && !cand_auth[prev] {
                        visited[prev] = true;
                        stack.push(prev);
                    }
                }
            }
            entries.sort_unstable();
            entries.dedup();
            let self_entry = is_entry_point(f, gate_on_contractimpl);
            let message = if self_entry || entries.contains(&s) {
                format!(
                    "`{}` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract",
                    f.name
                )
            } else if let Some(&entry) = entries.first() {
                format!(
                    "`{}` swaps the contract wasm without any `require_auth` on the call path from public entry point `{}`; anyone could upgrade this contract",
                    f.name, cand_flat[entry].1.name
                )
            } else if incoming[s] == 0 {
                format!(
                    "`{}` swaps the contract wasm without any `require_auth` in its body and is never called by any other function; anyone could upgrade this contract",
                    f.name
                )
            } else {
                continue;
            };
            let n_id = next("upgrade-unprotected");
            findings.push(finding(
                "upgrade-unprotected",
                n_id,
                Severity::High,
                file,
                f.line,
                Some(&f.name),
                message,
            ));
        }
    }

    if let Some(base) = &base {
        let mut base_flat: Vec<&FnInfo> = Vec::new();
        let mut base_prefix: Vec<usize> = Vec::with_capacity(base.len());
        for sf in base {
            base_prefix.push(base_flat.len());
            for f in &sf.functions {
                base_flat.push(f);
            }
        }
        let base_auth = compute_auth_enforcing(&base_flat);
        for (bi, bf) in base.iter().enumerate() {
            let Some((ci, cf)) = cand.iter().enumerate().find(|(_, c)| c.rel == bf.rel) else {
                for f in bf
                    .functions
                    .iter()
                    .filter(|f| is_entry_point(f, gate_on_contractimpl))
                {
                    // Crate-scoped move resolution: an identical entry point in
                    // the same crate means it moved, not that it was removed. A
                    // same-signature function in another crate is a different
                    // contract's entry point and does not excuse the removal.
                    if candidate_has_signature(
                        &cand,
                        &cand_crates,
                        &f.name,
                        f.params,
                        &f.param_types,
                        &f.return_type,
                        &bf.crate_root,
                        gate_on_contractimpl,
                    ) {
                        continue;
                    }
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
            // A byte-identical file cannot lose authorisation, visibility,
            // signatures or enum variants relative to its baseline twin, so
            // every diff rule is skipped for unchanged files.
            if unchanged.contains(&cf.rel) {
                continue;
            }
            for (fi, f) in bf.functions.iter().enumerate() {
                if !is_entry_point(f, gate_on_contractimpl) {
                    continue;
                }
                let b_auth = base_auth[base_prefix[bi] + fi];
                match pair_candidate(cf, f, gate_on_contractimpl) {
                    None => {
                        // Crate-scoped move resolution: an identical entry
                        // point in the same crate means it moved, not that it
                        // was removed.
                        if candidate_has_signature(
                            &cand,
                            &cand_crates,
                            &f.name,
                            f.params,
                            &f.param_types,
                            &f.return_type,
                            &bf.crate_root,
                            gate_on_contractimpl,
                        ) {
                            continue;
                        }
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
                    Some((gi, g)) => {
                        let c_auth = cand_auth[cand_prefix[ci] + gi];
                        if b_auth && !c_auth {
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
                        if !b_auth && c_auth {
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
                        if f.is_pub && !g.is_pub {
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
                        } else if g.is_pub
                            || (gate_on_contractimpl && g.in_contractimpl && g.is_trait_impl)
                        {
                            let param_changed = f.param_types != g.param_types;
                            let return_changed = f.return_type != g.return_type;
                            if param_changed || return_changed {
                                let n = next("entrypoint-type-changed");
                                let old_params = format!("({})", f.param_types.join(", "));
                                let new_params = format!("({})", g.param_types.join(", "));
                                let old_ret = if f.return_type.is_empty() {
                                    "()".to_string()
                                } else {
                                    f.return_type.clone()
                                };
                                let new_ret = if g.return_type.is_empty() {
                                    "()".to_string()
                                } else {
                                    g.return_type.clone()
                                };
                                let message = match (param_changed, return_changed) {
                                    (true, true) => format!(
                                        "`{}` parameter types changed from `{}` to `{}` and return type changed from `{}` to `{}`",
                                        g.name, old_params, new_params, old_ret, new_ret
                                    ),
                                    (true, false) => format!(
                                        "`{}` parameter types changed from `{}` to `{}`",
                                        g.name, old_params, new_params
                                    ),
                                    (false, true) => format!(
                                        "`{}` return type changed from `{}` to `{}`",
                                        g.name, old_ret, new_ret
                                    ),
                                    (false, false) => unreachable!(),
                                };
                                findings.push(finding(
                                    "entrypoint-type-changed",
                                    n,
                                    Severity::Medium,
                                    &cf.rel,
                                    g.line,
                                    Some(&g.name),
                                    message,
                                ));
                            }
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

    fn scan_single(files: &[(&str, &str)]) -> Report {
        let dir = tempfile::tempdir().unwrap();
        for (rel, content) in files {
            let path = dir.path().join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(path, content).unwrap();
        }
        scan(None, dir.path()).unwrap()
    }

    fn pair_scan_files(base_files: &[(&str, &str)], cand_files: &[(&str, &str)]) -> Report {
        let base = tempfile::tempdir().unwrap();
        let cand = tempfile::tempdir().unwrap();
        for (root, files) in [(&base, base_files), (&cand, cand_files)] {
            for (rel, content) in files {
                let path = root.path().join(rel);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).unwrap();
                }
                std::fs::write(path, content).unwrap();
            }
        }
        scan(Some(base.path()), cand.path()).unwrap()
    }

    #[test]
    fn entrypoint_type_changed_flags_param_and_return_type_changes() {
        let r = pair_scan(
            "impl C { pub fn pay(env: Env, to: Address, amount: i128) { to.require_auth(); } pub fn tally(env: Env, step: u32) -> i128 { 0 } }",
            "impl C { pub fn pay(env: Env, to: Address, amount: u64) { to.require_auth(); } pub fn tally(env: Env, step: u32) -> u64 { 0 } }",
        );
        assert_eq!(r.findings.len(), 2, "{:?}", r.findings);
        assert_eq!(r.findings[0].id, "entrypoint-type-changed-1");
        assert_eq!(r.findings[0].rule, "entrypoint-type-changed");
        assert!(matches!(r.findings[0].severity, Severity::Medium));
        assert_eq!(r.findings[0].function.as_deref(), Some("pay"));
        assert_eq!(r.findings[0].line, 1);
        assert!(r.findings[0].message.contains("(Env, Address, i128)"));
        assert!(r.findings[0].message.contains("(Env, Address, u64)"));
        assert_eq!(r.findings[1].id, "entrypoint-type-changed-2");
        assert_eq!(r.findings[1].function.as_deref(), Some("tally"));
        assert!(r.findings[1].message.contains("from `i128` to `u64`"));
        assert_eq!(r.verdict, "pass");
        assert_eq!(r.summary.high, 0);
        assert_eq!(r.summary.medium, 2);
    }

    #[test]
    fn entrypoint_type_changed_respects_arity_visibility_and_whitespace() {
        // whitespace/formatting differences are ignored
        let r = pair_scan(
            "impl C { pub fn pay(env: Env, to: Address, amount: i128) -> i128 { 0 } }",
            "impl C {\n    pub fn pay(\n        env: Env,\n        to: Address,\n        amount: i128\n    ) -> i128 {\n        0\n    }\n}",
        );
        assert!(r.findings.is_empty(), "{:?}", r.findings);

        // parameter count changes stay entrypoint-signature-changed (not type-changed)
        let r = pair_scan(
            "impl C { pub fn pay(env: Env, to: Address, amount: i128) { } }",
            "impl C { pub fn pay(env: Env, to: Address) { } }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "entrypoint-signature-changed");

        // public -> private reports visibility only; types are not compared
        let r = pair_scan(
            "impl C { pub fn pay(env: Env, amount: i128) { } }",
            "impl C { fn pay(env: Env, amount: u64) { } }",
        );
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert_eq!(r.findings[0].rule, "entrypoint-visibility-changed");

        // private -> private is never compared
        let r = pair_scan(
            "impl C { fn internal(env: Env, amount: i128) { } }",
            "impl C { fn internal(env: Env, amount: u64) { } }",
        );
        assert!(r.findings.is_empty());

        // parameter and return type changing together -> one finding naming both
        let r = pair_scan(
            "impl C { pub fn both(env: Env, x: u32) -> u32 { 0 } }",
            "impl C { pub fn both(env: Env, x: u64) -> u64 { 0 } }",
        );
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].rule, "entrypoint-type-changed");
        assert!(r.findings[0].message.contains("parameter types changed"));
        assert!(r.findings[0].message.contains("return type changed"));

        // `self` receivers, where clauses and attributes normalise away
        let r = pair_scan(
            "impl C { #[allow(dead_code)] pub fn get(&self, env: Env) -> u32 where u32: Copy { 0 } }",
            "impl C { pub fn get(& self, env: Env) -> u32 { 0 } }",
        );
        assert!(r.findings.is_empty(), "{:?}", r.findings);

        // absent return vs `-> ()` is the same type
        let r = pair_scan(
            "impl C { pub fn run(env: Env) { } }",
            "impl C { pub fn run(env: Env) -> () { } }",
        );
        assert!(r.findings.is_empty(), "{:?}", r.findings);

        // deterministic digests
        let a = pair_scan(
            "impl C { pub fn f(x: u32) {} }",
            "impl C { pub fn f(x: u64) {} }",
        );
        let b = pair_scan(
            "impl C { pub fn f(x: u32) {} }",
            "impl C { pub fn f(x: u64) {} }",
        );
        assert_eq!(a.report_digest, b.report_digest);
    }

    #[test]
    fn auth_resolution_through_helpers_and_cfg_test_canaries() {
        let base = [(
            "src/lib.rs",
            r#"impl Vault {
    pub fn upgrade(env: Env, admin: Address, hash: BytesN<32>) {
        admin.require_auth();
        env.deployer().update_current_contract(hash);
    }
    pub fn set_fee(env: Env, admin: Address, fee: i128) {
        admin.require_auth();
    }
}
enum DataKey { Admin, Registry, Delay }"#,
        )];
        let cand = [
            (
                "src/lib.rs",
                r#"impl Vault {
    pub fn upgrade(env: Env, admin: Address, hash: BytesN<32>) {
        auth::require_admin(&env, &admin);
        env.deployer().update_current_contract(hash);
    }
    pub fn set_fee(env: Env, admin: Address, fee: i128) {
        auth::require_admin(&env, &admin);
    }
}
#[cfg(test)]
mod tests {
    pub fn upgrade_no_auth(env: Env, admin: Address, hash: BytesN<32>) {
        env.deployer().update_current_contract(hash);
    }
    enum DataKey { Delay, Admin, Registry }
}"#,
            ),
            (
                "src/auth.rs",
                r#"pub mod require_admin {
    pub fn require_admin(env: Env, admin: &Address) {
        admin.require_auth();
    }
}"#,
            ),
        ];
        let r = pair_scan_files(&base, &cand);
        assert!(r.findings.is_empty(), "{:?}", r.findings);
        assert_eq!(r.verdict, "pass");
        assert_eq!(r.summary.files_scanned, 2);

        // Ambiguous helper name: one definition lacks auth, so callers are not
        // auth-enforcing -> baseline direct auth to helper becomes auth-removed.
        let r = pair_scan_files(
            &[(
                "src/lib.rs",
                "impl C { pub fn pause(env: Env) { admin.require_auth(); } }",
            )],
            &[
                (
                    "src/lib.rs",
                    "impl C { pub fn pause(env: Env) { helper(&env); } }",
                ),
                ("src/a.rs", "fn helper(env: &Env) { admin.require_auth(); }"),
                ("src/b.rs", "fn helper(env: &Env) { let _ = env; }"),
            ],
        );
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert_eq!(r.findings[0].rule, "auth-removed");

        // `Self::helper` resolving to an auth-enforcing helper is auth-added.
        let r = pair_scan_files(
            &[(
                "src/lib.rs",
                "impl C { pub fn pause(env: Env) { let _ = env; } }",
            )],
            &[
                (
                    "src/lib.rs",
                    "impl C { pub fn pause(env: Env) { Self::helper(&env); } }",
                ),
                (
                    "src/auth.rs",
                    "fn helper(env: &Env) { admin.require_auth(); }",
                ),
            ],
        );
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert_eq!(r.findings[0].rule, "auth-added");

        // An auth-less call cycle never becomes auth-enforcing.
        let r = pair_scan_files(
            &[("src/lib.rs", "impl C { pub fn pause(env: Env) { admin.require_auth(); } }")],
            &[("src/lib.rs", "impl C { pub fn pause(env: Env) { a(&env); } fn a(env: &Env) { b(env); } fn b(env: &Env) { a(env); } }")],
        );
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert_eq!(r.findings[0].rule, "auth-removed");
    }

    #[test]
    fn reachability_decides_upgrade_unprotected_and_keeps_unreferenced_flagged() {
        // Direct public upgrade without auth keeps the existing message.
        let r = scan_single(&[(
            "src/lib.rs",
            "impl C {\n    pub fn upgrade(env: Env, hash: BytesN<32>) {\n        env.deployer().update_current_contract(hash);\n    }\n}",
        )]);
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert_eq!(r.findings[0].rule, "upgrade-unprotected");
        assert_eq!(r.findings[0].function.as_deref(), Some("upgrade"));
        assert_eq!(r.findings[0].line, 2);
        assert!(r.findings[0]
            .message
            .contains("without any `require_auth` in its body"));
        assert!(!r.findings[0].message.contains("public entry point"));

        // Private swap helper called by a public non-auth entry point: flagged
        // at the swap helper, and the message names the public entry point.
        let r = scan_single(&[(
            "src/lib.rs",
            r#"impl C {
    pub fn upgrade(env: Env, hash: BytesN<32>) { do_swap(&env, hash); }
    fn do_swap(env: &Env, hash: BytesN<32>) { env.deployer().update_current_contract(hash); }
}"#,
        )]);
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert_eq!(r.findings[0].rule, "upgrade-unprotected");
        assert_eq!(r.findings[0].function.as_deref(), Some("do_swap"));
        assert_eq!(r.findings[0].line, 3);
        assert!(r.findings[0]
            .message
            .contains("public entry point `upgrade`"));

        // The same path gated by an auth-enforcing helper is protected.
        let r = scan_single(&[(
            "src/lib.rs",
            r#"impl C {
    pub fn upgrade(env: Env, admin: Address, hash: BytesN<32>) { guard(&env, &admin); do_swap(&env, hash); }
    fn guard(env: &Env, admin: &Address) { admin.require_auth(); }
    fn do_swap(env: &Env, hash: BytesN<32>) { env.deployer().update_current_contract(hash); }
}"#,
        )]);
        assert!(r.findings.is_empty(), "{:?}", r.findings);

        // A non-auth swap helper whose only callers are auth-enforcing is protected.
        let r = scan_single(&[(
            "src/lib.rs",
            r#"impl C {
    pub fn upgrade(env: Env, admin: Address, hash: BytesN<32>) { checked_swap(&env, &admin, hash); }
    fn checked_swap(env: &Env, admin: &Address, hash: BytesN<32>) { admin.require_auth(); do_swap(env, hash); }
    fn do_swap(env: &Env, hash: BytesN<32>) { env.deployer().update_current_contract(hash); }
}"#,
        )]);
        assert!(r.findings.is_empty(), "{:?}", r.findings);

        // Unreferenced private swap helper stays flagged conservatively.
        let r = scan_single(&[(
            "src/lib.rs",
            r#"impl C {
    pub fn other(env: Env) { let _ = env; }
    fn orphan_swap(env: &Env, hash: BytesN<32>) { env.deployer().update_current_contract(hash); }
}"#,
        )]);
        assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
        assert_eq!(r.findings[0].function.as_deref(), Some("orphan_swap"));
        assert!(r.findings[0]
            .message
            .contains("never called by any other function"));
    }

    #[test]
    fn cfg_test_items_and_test_files_are_excluded_with_lines_preserved() {
        let src = sanitise(
            r#"#[cfg(test)]
mod tests {
    pub fn upgrade(env: Env, hash: BytesN<32>) {
        env.deployer().update_current_contract(hash);
    }
    enum DataKey { Delay, Admin }
}
impl C {
    pub fn real_swap(env: Env, hash: BytesN<32>) {
        env.deployer().update_current_contract(hash);
    }
}
"#,
        );
        let blanked = blank_out_cfg_items(&src);
        let fns = extract_functions(&blanked).unwrap();
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["real_swap"]);
        assert_eq!(fns[0].line, 9, "line numbers must be preserved");
        assert!(extract_enums(&blanked).unwrap().is_empty());

        // Whitespace-insensitive cfg(test), all(test, ...), and following
        // attributes/visibility are skipped; any(test, ...) and not(test) stay.
        let src = sanitise(
            r#"#[ cfg ( test ) ]
#[allow(dead_code)]
pub fn hidden_a() { admin.require_auth(); }
#[cfg(all(test, feature = "x"))]
pub(crate) fn hidden_b() { admin.require_auth(); }
#[cfg(all(feature = "x", test))]
pub fn hidden_c() { admin.require_auth(); }
#[cfg(any(test, feature = "x"))]
pub fn kept_any() { admin.require_auth(); }
#[cfg(not(test))]
pub fn kept_not() { admin.require_auth(); }
"#,
        );
        let fns = extract_functions(&blank_out_cfg_items(&src)).unwrap();
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["kept_any", "kept_not"]);

        // Test-only directory/file conventions and files_scanned count.
        let r = scan_single(&[
            (
                "src/lib.rs",
                "impl C { pub fn safe(env: Env) { let _ = env; } }",
            ),
            (
                "src/tests/helper.rs",
                "pub fn swap(env: Env) { env.deployer().update_current_contract(env); }",
            ),
            (
                "src/tests.rs",
                "pub fn swap2(env: Env) { env.deployer().update_current_contract(env); }",
            ),
            (
                "src/test.rs",
                "pub fn swap3(env: Env) { env.deployer().update_current_contract(env); }",
            ),
            (
                "nested/tests/deep/more.rs",
                "pub fn swap4(env: Env) { env.deployer().update_current_contract(env); }",
            ),
            // fuzz and benches are test-only conventions too and stay excluded.
            (
                "fuzz/arbitrary.rs",
                "pub fn swap5(env: Env) { env.deployer().update_current_contract(env); }",
            ),
            (
                "benches/bench.rs",
                "pub fn swap6(env: Env) { env.deployer().update_current_contract(env); }",
            ),
            // examples are real code and must stay scanned.
            (
                "examples/example.rs",
                "impl C { pub fn example_safe(env: Env) { let _ = env; } }",
            ),
        ]);
        assert!(r.findings.is_empty(), "{:?}", r.findings);
        assert_eq!(r.summary.files_scanned, 2);
    }

    #[test]
    fn cfg_test_inside_comments_or_strings_does_not_blank_code() {
        let src = sanitise(
            r##"// #[cfg(test)] pub fn fake() { admin.require_auth(); }
let s = "#[cfg(test)] pub fn fake2() { admin.require_auth(); }";
pub fn real() { admin.require_auth(); }
"##,
        );
        let fns = extract_functions(&blank_out_cfg_items(&src)).unwrap();
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["real"]);
        assert_eq!(fns[0].line, 3);
    }

    #[test]
    fn extract_called_ids_finds_paths_and_nested_calls() {
        let body =
            "auth::require_admin(&env, &admin); Self::helper(inner(x)); foo.bar(); let _ = if (x) { 1 } else { 2 };";
        let ids = extract_called_ids(body);
        assert!(ids.contains(&"require_admin".to_string()));
        assert!(ids.contains(&"helper".to_string()));
        assert!(ids.contains(&"inner".to_string()));
        assert!(ids.contains(&"bar".to_string()));
        assert!(!ids.contains(&"auth".to_string()));
        assert!(!ids.contains(&"Self".to_string()));
    }

    #[test]
    fn sanitise_strips_char_byte_and_raw_literals_while_keeping_lifetimes() {
        // Char and byte-char literals never leak braces or quotes.
        for src in [
            "'{'",
            "'}'",
            "b'{'",
            "b'}'",
            "'\\''",
            "'\\u{7b}'",
            "'\\n'",
            "'x'",
        ] {
            let out = sanitise(src);
            assert!(
                !out.contains('{') && !out.contains('}') && !out.contains('"'),
                "literal {src:?} leaked into {out:?}"
            );
        }
        // Raw strings at every hash depth, including the byte-raw form, each
        // reduced to the same empty-string placeholder plain strings use.
        for src in [
            "r\"a { b } c\"",
            "r#\"a { b } \\\"q\\\" c\"#",
            "r##\"a { b } \"# c\"##",
            "br#\"a { b } \\\"q\\\" c\"#",
            "br\"a { b } c\"",
        ] {
            let out = sanitise(src);
            assert_eq!(
                out, "\"\"",
                "raw string {src:?} must reduce to the \"\" placeholder, got {out:?}"
            );
        }
        // Lifetimes survive verbatim, including generic and mutable uses.
        let src = "pub fn f<'a>(env: &'a Env, other: &'a mut Env) -> &'a Env { env }";
        assert_eq!(sanitise(src), src);
        // Newlines survive unclosed block comments and string line
        // continuations.
        assert_eq!(sanitise("/*\n").matches('\n').count(), 1);
        assert_eq!(sanitise("/* a\nb").matches('\n').count(), 1);
        assert_eq!(sanitise("\"a\\\nb\"").matches('\n').count(), 1);
        assert_eq!(sanitise("\"abc\n").matches('\n').count(), 1);
        // Idempotence on well-formed literal-heavy input.
        let src = "let a = b'{'; let b = r#\"{ }\"#; let c: &'a Env = env;";
        let once = sanitise(src);
        assert_eq!(sanitise(&once), once, "not idempotent for {once:?}");
    }

    #[test]
    fn unchanged_files_are_skipped_and_self_scan_is_clean() {
        // Self-scan control: a tree scanned against itself is byte-identical,
        // so every file is unchanged and no diff rule may fire — not even
        // upgrade-unprotected on a genuinely vulnerable unchanged file.
        let vulnerable = "impl C {\n    pub fn upgrade(env: Env, hash: BytesN<32>) {\n        env.deployer().update_current_contract(hash);\n    }\n}";
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/lib.rs"), vulnerable).unwrap();
        let report = scan(Some(dir.path()), dir.path()).unwrap();
        assert!(
            report.findings.is_empty(),
            "self-scan must be clean: {:?}",
            report.findings
        );
        assert_eq!(report.verdict, "pass");

        // A changed file still reports: the candidate adds an unprotected
        // upgrade that the baseline does not have.
        let base = tempfile::tempdir().unwrap();
        let cand = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(base.path().join("src")).unwrap();
        std::fs::create_dir_all(cand.path().join("src")).unwrap();
        std::fs::write(
            base.path().join("src/lib.rs"),
            "impl C { pub fn keep(env: Env) { let _ = env; } }",
        )
        .unwrap();
        std::fs::write(
            cand.path().join("src/lib.rs"),
            "impl C { pub fn keep(env: Env) { let _ = env; }\n    pub fn upgrade(env: Env, hash: BytesN<32>) { env.deployer().update_current_contract(hash); } }",
        )
        .unwrap();
        let report = scan(Some(base.path()), cand.path()).unwrap();
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.rule == "upgrade-unprotected"),
            "a changed file must still report: {:?}",
            report.findings
        );
    }

    #[test]
    fn moved_entry_points_are_resolved_tree_wide() {
        // File-gone branch: the entry point's file disappears, but an
        // identical pub fn exists elsewhere in the candidate tree -> moved,
        // not removed.
        let r = pair_scan_files(
            &[(
                "src/lib.rs",
                "impl C { pub fn pay(env: Env, to: Address, amount: i128) { to.require_auth(); } }",
            )],
            &[(
                "src/moved.rs",
                "impl D { pub fn pay(env: Env, to: Address, amount: i128) { to.require_auth(); } }",
            )],
        );
        assert!(
            !r.findings.iter().any(|f| f.rule == "entrypoint-removed"),
            "a moved entry point must not be reported: {:?}",
            r.findings
        );

        // ... with a signature change it is still reported.
        let r = pair_scan_files(
            &[(
                "src/lib.rs",
                "impl C { pub fn pay(env: Env, to: Address, amount: i128) { to.require_auth(); } }",
            )],
            &[(
                "src/moved.rs",
                "impl D { pub fn pay(env: Env, to: Address, amount: u64) { to.require_auth(); } }",
            )],
        );
        assert!(
            r.findings.iter().any(|f| f.rule == "entrypoint-removed"),
            "a moved entry point with a changed signature must still be reported: {:?}",
            r.findings
        );

        // fn-gone branch: the file exists in both trees but the entry point
        // moved to another file with an identical signature.
        let r = pair_scan_files(
            &[(
                "src/lib.rs",
                "impl C { pub fn pay(env: Env, to: Address) { to.require_auth(); } }",
            )],
            &[
                (
                    "src/lib.rs",
                    "impl C { pub fn keep(env: Env) { let _ = env; } }",
                ),
                (
                    "src/moved.rs",
                    "impl D { pub fn pay(env: Env, to: Address) { to.require_auth(); } }",
                ),
            ],
        );
        assert!(
            !r.findings.iter().any(|f| f.rule == "entrypoint-removed"),
            "a moved entry point must not be reported: {:?}",
            r.findings
        );

        // fn-gone branch with a signature change: still reported.
        let r = pair_scan_files(
            &[(
                "src/lib.rs",
                "impl C { pub fn pay(env: Env, to: Address) { to.require_auth(); } }",
            )],
            &[
                (
                    "src/lib.rs",
                    "impl C { pub fn keep(env: Env) { let _ = env; } }",
                ),
                (
                    "src/moved.rs",
                    "impl D { pub fn pay(env: Env, to: Address, extra: u32) { to.require_auth(); } }",
                ),
            ],
        );
        assert!(
            r.findings.iter().any(|f| f.rule == "entrypoint-removed"),
            "a moved entry point with a changed signature must still be reported: {:?}",
            r.findings
        );
    }

    #[test]
    fn same_name_functions_in_different_impl_blocks_do_not_mispair() {
        // An inherent impl and a trait impl of the same type share a function
        // name. Pairing must match by implementing type, not by the first
        // same-name function in the file: here both functions are unchanged
        // and the file only gains a comment, which name-only pairing misreads
        // as a visibility/auth change.
        let base = concat!(
            "impl Vault {\n",
            "    pub fn mint(env: Env) { let _ = env; }\n",
            "}\n",
            "\n",
            "impl FungibleToken for Vault {\n",
            "    fn mint(env: Env) { let _ = env; }\n",
            "}\n"
        );
        let cand = format!("{base}// doc comment added so the file hash changes\n");
        let r = pair_scan(base, &cand);
        assert!(
            r.findings.is_empty(),
            "same-name functions in different impl blocks must not mispair: {:?}",
            r.findings
        );

        // A real change inside one impl block is still caught on the right
        // function: the inherent `pub fn mint` becomes non-pub while the
        // trait method is untouched.
        let cand = base.replace(
            "impl Vault {\n    pub fn mint(env: Env) { let _ = env; }\n}",
            "impl Vault {\n    fn mint(env: Env) { let _ = env; }\n}",
        );
        let r = pair_scan(base, &cand);
        let vis: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.rule == "entrypoint-visibility-changed")
            .collect();
        assert_eq!(vis.len(), 1, "{:?}", r.findings);
        assert_eq!(vis[0].function.as_deref(), Some("mint"));
        assert_eq!(r.summary.medium, 1);
    }

    #[test]
    fn move_resolution_is_scoped_to_the_same_crate() {
        // A same-signature function in a DIFFERENT crate of the same
        // workspace is a different contract's entry point; it does not excuse
        // the removal and the finding must still fire.
        let r = pair_scan_files(
            &[
                ("crate_a/Cargo.toml", "[package]\nname = \"crate_a\"\n"),
                (
                    "crate_a/src/lib.rs",
                    "impl C { pub fn pay(env: Env, to: Address) { to.require_auth(); } }",
                ),
            ],
            &[
                ("crate_a/Cargo.toml", "[package]\nname = \"crate_a\"\n"),
                ("crate_b/Cargo.toml", "[package]\nname = \"crate_b\"\n"),
                (
                    "crate_b/src/lib.rs",
                    "impl C { pub fn pay(env: Env, to: Address) { to.require_auth(); } }",
                ),
            ],
        );
        assert!(
            r.findings.iter().any(|f| f.rule == "entrypoint-removed"),
            "a removal must not be excused by a same-signature function in another crate: {:?}",
            r.findings
        );

        // A move within the SAME crate is still resolved: no finding.
        let r = pair_scan_files(
            &[
                ("crate/Cargo.toml", "[package]\nname = \"c\"\n"),
                (
                    "crate/src/old.rs",
                    "impl C { pub fn pay(env: Env, to: Address) { to.require_auth(); } }",
                ),
            ],
            &[
                ("crate/Cargo.toml", "[package]\nname = \"c\"\n"),
                (
                    "crate/src/lib.rs",
                    "impl C { pub fn keep(env: Env) { let _ = env; } }",
                ),
                (
                    "crate/src/new.rs",
                    "impl C { pub fn pay(env: Env, to: Address) { to.require_auth(); } }",
                ),
            ],
        );
        assert!(
            !r.findings.iter().any(|f| f.rule == "entrypoint-removed"),
            "a same-crate move must not be reported: {:?}",
            r.findings
        );
    }

    #[test]
    fn contractimpl_gating_excludes_helpers_from_entrypoint_rules() {
        // The tree uses #[contractimpl], so entry-point rules only look at
        // functions inside #[contractimpl] blocks. A free helper changing
        // signature or a deleted helper module must not be reported as an
        // entry-point change.
        let base_contract = concat!(
            "pub struct Vault;\n",
            "#[contractimpl]\n",
            "impl Vault {\n",
            "    pub fn pay(env: Env, to: Address) { let _ = (env, to); }\n",
            "}\n"
        );
        let r = pair_scan_files(
            &[
                (
                    "crate/Cargo.toml",
                    "[package]\nname = \"crate\"\n",
                ),
                ("crate/src/lib.rs", base_contract),
                (
                    "crate/src/helpers.rs",
                    "pub fn compute(a: u32, b: u32) -> u32 { a + b }\npub fn legacy_helper(e: &Env) { let _ = e; }\n",
                ),
            ],
            &[
                (
                    "crate/Cargo.toml",
                    "[package]\nname = \"crate\"\n",
                ),
                ("crate/src/lib.rs", base_contract),
                (
                    "crate/src/helpers.rs",
                    "pub fn compute(a: u64) -> u64 { a }\n",
                ),
            ],
        );
        assert!(
            r.findings.is_empty(),
            "helper changes outside #[contractimpl] must not fire entry-point rules: {:?}",
            r.findings
        );
    }

    #[test]
    fn contractimpl_trait_method_without_pub_is_an_entry_point() {
        // Trait impl methods cannot carry `pub`; inside #[contractimpl] they
        // are still exported contract entry points, so a type change and a
        // removal must be reported and not mistaken for a visibility change.
        let base = concat!(
            "pub struct Vault;\n",
            "#[contractimpl]\n",
            "impl Token for Vault {\n",
            "    fn transfer(e: &Env, to: Address, amount: i128) { let _ = (e, to, amount); }\n",
            "    fn paused(e: &Env) -> bool { let _ = e; false }\n",
            "}\n"
        );
        let cand = concat!(
            "pub struct Vault;\n",
            "#[contractimpl]\n",
            "impl Token for Vault {\n",
            "    fn transfer(e: &Env, to: Address, amount: u64) { let _ = (e, to, amount); }\n",
            "}\n"
        );
        let r = pair_scan(base, cand);
        let type_changed: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.rule == "entrypoint-type-changed")
            .collect();
        assert_eq!(type_changed.len(), 1, "{:?}", r.findings);
        assert_eq!(type_changed[0].function.as_deref(), Some("transfer"));
        let removed: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.rule == "entrypoint-removed")
            .collect();
        assert_eq!(removed.len(), 1, "{:?}", r.findings);
        assert_eq!(removed[0].function.as_deref(), Some("paused"));
        assert!(
            !r.findings
                .iter()
                .any(|f| f.rule == "entrypoint-visibility-changed"),
            "trait impl methods must not trigger visibility findings: {:?}",
            r.findings
        );
    }

    #[test]
    fn crate_rename_still_resolves_moved_entry_points() {
        // The whole baseline crate disappears and reappears under a new
        // directory/package name (pulse_token -> stellar_trade_token). The
        // entry points moved with it, so nothing is reported.
        let contract = concat!(
            "#[contractimpl]\n",
            "impl C {\n",
            "    pub fn pay(env: Env, to: Address) { to.require_auth(); }\n",
            "}\n"
        );
        let r = pair_scan_files(
            &[
                (
                    "pulse_token/Cargo.toml",
                    "[package]\nname = \"pulse_token\"\n",
                ),
                ("pulse_token/src/lib.rs", contract),
            ],
            &[
                (
                    "stellar_trade_token/Cargo.toml",
                    "[package]\nname = \"stellar_trade_token\"\n",
                ),
                ("stellar_trade_token/src/lib.rs", contract),
            ],
        );
        assert!(
            r.findings.is_empty(),
            "a renamed crate's moved entry points must not be reported: {:?}",
            r.findings
        );

        // When the baseline crate still exists, a same-signature entry point
        // in another crate is a different contract and does not excuse the
        // removal.
        let r = pair_scan_files(
            &[
                ("crate_a/Cargo.toml", "[package]\nname = \"crate_a\"\n"),
                ("crate_a/src/lib.rs", contract),
            ],
            &[
                ("crate_a/Cargo.toml", "[package]\nname = \"crate_a\"\n"),
                (
                    "crate_a/src/lib.rs",
                    "#[contractimpl]\nimpl C { pub fn keep(env: Env) { let _ = env; } }\n",
                ),
                ("crate_b/Cargo.toml", "[package]\nname = \"crate_b\"\n"),
                ("crate_b/src/lib.rs", contract),
            ],
        );
        assert!(
            r.findings.iter().any(|f| f.rule == "entrypoint-removed"),
            "a removal in an existing crate must not be excused by another crate: {:?}",
            r.findings
        );
    }
}
