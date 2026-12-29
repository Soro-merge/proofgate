//! Deterministic property/fuzz-style tests for the source sanitiser and the
//! function/enum extractors.
//!
//! `guard` is a binary-only crate (no `[lib]` target in `Cargo.toml`), so an
//! integration test cannot `use guard::scan::...`. Instead this file compiles
//! the real `report` and `scan` modules straight from `src/` with `#[path]`,
//! exercising the shipped implementation without touching the manifest or any
//! other source file. All randomness comes from a small fixed-seed LCG so the
//! tests are fully deterministic and need no extra crates.

#[path = "../src/report.rs"]
#[allow(dead_code)]
mod report;

#[path = "../src/scan.rs"]
mod scan;

use scan::{extract_enums, extract_functions, sanitise};

/// Tiny deterministic linear-congruential generator (PCG-style output shift).
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }

    /// Uniform-enough value in `0..n` (n must be non-zero).
    fn below(&mut self, n: usize) -> usize {
        (self.next_u32() as usize) % n
    }
}

const SOUP_TOKENS: &[&str] = &[
    "{", "}", "'", "\"", "b'", "r#\"", "//", "/*", "*/", "(", ")", ";", "fn ", "x", "\n",
];

#[test]
fn random_token_soup_never_panics() {
    let mut rng = Lcg::new(0x5eed_0001);
    for _ in 0..2000 {
        let len = 1 + rng.below(48);
        let mut soup = String::new();
        for _ in 0..len {
            soup.push_str(SOUP_TOKENS[rng.below(SOUP_TOKENS.len())]);
        }
        let clean = sanitise(&soup);
        // Ok or Err are both acceptable; the property is "no panic".
        let _ = extract_functions(&clean);
        let _ = extract_enums(&clean);
    }
}

#[test]
fn sanitise_preserves_newline_count_for_arbitrary_input() {
    const ALPHABET: &[&str] = &[
        "{", "}", "'", "\"", "\\", "b'", "r#\"", "\"#", "//", "/*", "*/", "(", ")", ";", "fn ",
        "x", "\n", " ", "u", "7", "*", "/", "#",
    ];

    // Explicit edge cases: unclosed block comment ending in a newline, escaped
    // newline in a string, trailing backslash, unterminated strings, multiline
    // raw strings and line comments.
    let edge_cases = [
        "/*\n",
        "/* a\nb",
        "/*\n*/",
        "\"a\\\nb\"",
        "\"abc\n",
        "\"\\",
        "// c\nx",
        "r#\"a\nb\"#",
        "r#\"unclosed\n",
        "'\n",
        "",
    ];
    for src in edge_cases {
        let out = sanitise(src);
        assert_eq!(
            out.matches('\n').count(),
            src.matches('\n').count(),
            "newline count changed for {src:?} -> {out:?}"
        );
    }

    let mut rng = Lcg::new(0x5eed_0002);
    for _ in 0..500 {
        let len = rng.below(65);
        let mut src = String::new();
        for _ in 0..len {
            src.push_str(ALPHABET[rng.below(ALPHABET.len())]);
        }
        let out = sanitise(&src);
        assert_eq!(
            out.matches('\n').count(),
            src.matches('\n').count(),
            "newline count changed for {src:?} -> {out:?}"
        );
    }
}

#[test]
fn sanitise_is_idempotent_on_well_formed_inputs() {
    let samples = [
        "pub fn f(env: &Env) { admin.require_auth(); }",
        "// line comment\nfn a() {}\n/* block\ncomment */\nfn b() {}",
        "let s = \"string with { braces } and \\\"quotes\\\"\";",
        "let s = r#\"raw { string } \"quoted\"\"#;",
        "let s = r##\"nested \"# raw { } string\"##;",
        "let c = '{'; let d = '}'; let e = '\\''; let u = '\\u{7b}';",
        "fn f<'a>(env: &'a Env) -> &'a Env { env }",
        "impl C {\n    pub fn a() {\n        if true { let _ = \"}\"; }\n    }\n}\n",
    ];
    for src in samples {
        let once = sanitise(src);
        let twice = sanitise(&once);
        assert_eq!(twice, once, "sanitise is not idempotent for {src:?}");
    }

    let mut rng = Lcg::new(0x5eed_0003);
    for _ in 0..200 {
        let parts = 1 + rng.below(5);
        let mut src = String::new();
        for _ in 0..parts {
            src.push_str(samples[rng.below(samples.len())]);
            src.push('\n');
        }
        let once = sanitise(&src);
        let twice = sanitise(&once);
        assert_eq!(twice, once, "sanitise is not idempotent for {src:?}");
    }
}

#[test]
fn char_and_byte_literals_do_not_leak_braces_and_lifetimes_survive() {
    let literals = [
        ("b'{'", "b'{'"),
        ("'{'", "'{'"),
        ("'}'", "'}'"),
        ("b'}'", "b'}'"),
        ("'\\''", "'\\''"),
        ("'\\u{7b}'", "'\\u{7b}'"),
    ];
    for (src, label) in literals {
        let out = sanitise(src);
        assert!(
            !out.contains('{') && !out.contains('}'),
            "char/byte literal {label} leaked a brace: {out:?}"
        );
    }

    // A function whose body contains brace-like char literals still parses as
    // one balanced function.
    let src = "impl C { pub fn f() { let a = b'{'; let b = '{'; let c = '}'; } }";
    let clean = sanitise(src);
    let fns = extract_functions(&clean).expect("char literals must not unbalance braces");
    assert_eq!(fns.len(), 1);
    assert_eq!(fns[0].name, "f");

    // Lifetimes must not be mistaken for unterminated char literals.
    let src = "pub fn f<'a>(env: &'a Env, other: &'a mut Env) -> &'a Env { env }";
    let clean = sanitise(src);
    assert!(clean.contains("&'a Env"), "lifetime lost: {clean:?}");
    assert!(
        clean.contains("&'a mut Env"),
        "mutable lifetime lost: {clean:?}"
    );
    assert!(clean.contains("<'a>"), "generic lifetime lost: {clean:?}");
}

#[test]
fn raw_strings_with_braces_and_quotes_do_not_leak_braces() {
    let cases = [
        r##"let s = r#"a { b } c"#;"##,
        r##"let s = r#"quote " and { brace } and }"#;"##,
        r###"let s = r##"nested "# { } "##;"###,
        r##"let s = r"plain { } string";"##,
    ];
    for src in cases {
        let out = sanitise(src);
        assert!(!out.contains('{'), "raw string leaked `{{`: {out:?}");
        assert!(!out.contains('}'), "raw string leaked `}}`: {out:?}");
    }

    let src = r##"
impl C {
    pub fn real() {
        let _s = r#"fn fake() { } enum Fake { A }"#;
    }
}
"##;
    let clean = sanitise(src);
    let fns = extract_functions(&clean).unwrap();
    let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["real"], "raw string body created fake functions");
    let enums = extract_enums(&clean).unwrap();
    assert!(
        enums.is_empty(),
        "raw string body created a fake enum: {enums:?}"
    );
}

#[test]
fn random_balanced_impl_functions_are_extracted_with_valid_lines() {
    let mut rng = Lcg::new(0x5eed_0006);
    for _ in 0..100 {
        let n = 1 + rng.below(8);
        let mut src = String::from("impl C {\n");
        let mut expected_lines = Vec::new();
        for i in 0..n {
            expected_lines.push(src.matches('\n').count() + 1);
            let body = match rng.below(3) {
                0 => format!("a + {i}"),
                1 => format!("let t = a + {i}; t"),
                _ => format!("if a > {i} {{ a }} else {{ 0 }}"),
            };
            src.push_str(&format!(
                "    pub fn f{i}(a: u32) -> u32 {{\n        {body}\n    }}\n"
            ));
        }
        src.push_str("}\n");
        let total_lines = src.lines().count();

        for (label, input) in [("sanitised", sanitise(&src)), ("raw", src.clone())] {
            let fns = extract_functions(&input)
                .unwrap_or_else(|e| panic!("{label} balanced impl must parse: {e:#}\n{src}"));
            assert_eq!(fns.len(), n, "{label} source:\n{src}");
            for (i, f) in fns.iter().enumerate() {
                assert_eq!(f.name, format!("f{i}"));
                assert!(f.is_pub);
                assert_eq!(f.params, 1);
                assert_eq!(f.line, expected_lines[i], "{label} line for f{i}");
                assert!(
                    f.line >= 1 && f.line <= total_lines,
                    "{label} line {} outside 1..={total_lines}",
                    f.line
                );
            }
        }
    }
}

#[test]
fn random_balanced_enums_report_variants_and_valid_lines() {
    let mut rng = Lcg::new(0x5eed_0007);
    for _ in 0..100 {
        let n = 1 + rng.below(6);
        let mut src = String::from("pub enum E {\n");
        let mut expected_variants = Vec::new();
        let mut expected_shapes = Vec::new();
        for i in 0..n {
            match rng.below(3) {
                0 => {
                    src.push_str(&format!("    V{i},\n"));
                    expected_shapes.push(format!("V{i}"));
                }
                1 => {
                    src.push_str(&format!("    V{i}(u32),\n"));
                    expected_shapes.push(format!("V{i}(u32)"));
                }
                _ => {
                    src.push_str(&format!("    V{i} {{ x: u32 }},\n"));
                    expected_shapes.push(format!("V{i}{{x:u32}}"));
                }
            }
            expected_variants.push(format!("V{i}"));
        }
        src.push_str("}\n");
        let total_lines = src.lines().count();

        let enums = extract_enums(&sanitise(&src)).expect("balanced enum must parse");
        assert_eq!(enums.len(), 1, "source:\n{src}");
        let e = &enums[0];
        assert_eq!(e.name, "E");
        assert_eq!(e.variants, expected_variants);
        assert_eq!(e.variant_shapes, expected_shapes);
        assert!(e.line >= 1 && e.line <= total_lines);
    }
}

#[test]
fn random_comments_are_stripped_and_newlines_preserved() {
    let mut rng = Lcg::new(0x5eed_0008);
    for _ in 0..200 {
        let mut src = String::from("let a = 1;");
        let extra = rng.below(5);
        for _ in 0..extra {
            match rng.below(3) {
                0 => src.push_str("\n// SENTINEL { } require_auth"),
                1 => {
                    src.push_str("\n/* SENTINEL { }");
                    for _ in 0..rng.below(3) {
                        src.push_str("\n still comment }");
                    }
                    src.push_str(" */");
                }
                _ => src.push_str("\nlet x = 1;"),
            }
        }
        let out = sanitise(&src);
        assert!(!out.contains("SENTINEL"), "comment text leaked: {out:?}");
        assert!(!out.contains("require_auth"), "comment keyword leaked");
        assert!(
            !out.contains('{') && !out.contains('}'),
            "comment brace leaked: {out:?}"
        );
        assert_eq!(out.matches('\n').count(), src.matches('\n').count());
    }
}

#[test]
fn string_bodies_do_not_leak_keywords_or_braces() {
    let samples = [
        r#"let s = "require_auth { } update_current_contract";"#,
        r#"let s = "escaped \" quote { } still string";"#,
        r#"let s = "line\nbreak";"#,
    ];
    for src in samples {
        let out = sanitise(src);
        assert!(
            !out.contains("require_auth"),
            "string keyword leaked: {out:?}"
        );
        assert!(
            !out.contains("update_current_contract"),
            "string keyword leaked: {out:?}"
        );
        assert!(
            !out.contains('{') && !out.contains('}'),
            "brace leaked: {out:?}"
        );
    }

    let src = r#"impl C { pub fn f() { let _ = "admin.require_auth()"; } }"#;
    let fns = extract_functions(&sanitise(src)).unwrap();
    assert_eq!(fns.len(), 1);
    assert!(!fns[0].has_require_auth);
    assert!(!fns[0].has_update_current_contract);
}

#[test]
fn random_trait_declarations_skip_bodyless_and_keep_implemented() {
    let mut rng = Lcg::new(0x5eed_0010);
    for _ in 0..100 {
        let n = 1 + rng.below(6);
        let mut src = String::from("pub trait T {\n");
        let mut expected = Vec::new();
        for i in 0..n {
            if rng.below(2) == 0 {
                src.push_str(&format!("    fn decl{i}(a: u32, b: u32);\n"));
            } else {
                src.push_str(&format!("    fn impl{i}(a: u32) {{\n        a\n    }}\n"));
                expected.push(format!("impl{i}"));
            }
        }
        src.push_str("}\n");
        let fns = extract_functions(&sanitise(&src)).expect("balanced trait must parse");
        let names: Vec<String> = fns.iter().map(|f| f.name.clone()).collect();
        assert_eq!(names, expected, "source:\n{src}");
    }
}

#[test]
fn impl_target_keys_never_panic_and_separate_trait_from_inherent() {
    // The impl-block tracking that feeds function pairing must never panic on
    // arbitrary input and must not turn soup into a parse error.
    let mut rng = Lcg::new(0x5eed_0011);
    for _ in 0..400 {
        let len = 1 + rng.below(80);
        let mut soup = String::new();
        for _ in 0..len {
            soup.push_str(SOUP_TOKENS[rng.below(SOUP_TOKENS.len())]);
        }
        let clean = sanitise(&soup);
        let _ = extract_functions(&clean); // Ok or Err both fine; no panic.
    }

    // An inherent impl and a trait impl of the same type get different keys,
    // so their same-name functions are never paired with each other.
    let src = sanitise(
        "impl Vault { pub fn mint(env: Env) {} }\nimpl FungibleToken for Vault { fn mint(env: Env) {} }",
    );
    let fns = extract_functions(&src).unwrap();
    assert_eq!(fns.len(), 2, "{fns:?}");
    assert_eq!(fns[0].impl_target.as_deref(), Some("Vault"));
    assert_eq!(fns[1].impl_target.as_deref(), Some("FungibleToken:Vault"));
    assert!(!fns[0].in_contractimpl && !fns[1].in_contractimpl);
    assert!(fns[1].is_trait_impl && !fns[0].is_trait_impl);

    // A #[contractimpl] attribute (even with other attributes between it and
    // `impl`) marks the block and its functions; free functions never do.
    let src = sanitise(
        "#[contractimpl]\n#[allow(unused)]\nimpl Vault { pub fn mint(env: Env) {} }\n#[contractimpl]\nimpl FungibleToken for Vault { fn mint(env: Env) {} }\nfn free(env: Env) {}\n",
    );
    let fns = extract_functions(&src).unwrap();
    assert_eq!(fns.len(), 3, "{fns:?}");
    assert!(fns[0].in_contractimpl && !fns[0].is_trait_impl);
    assert!(fns[1].in_contractimpl && fns[1].is_trait_impl);
    assert!(!fns[2].in_contractimpl && fns[2].impl_target.is_none());
}
