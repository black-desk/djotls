// SPDX-FileCopyrightText: 2026 Chen Linxuan <me@black-desk.cn>
//
// SPDX-License-Identifier: GPL-3.0-or-later

#[path = "../src/fmt.rs"]
mod fmt;
// This custom harness does not register the parser module's unit tests.
#[allow(dead_code)]
#[path = "../src/parser/mod.rs"]
mod parser;

mod common;

use libtest_mimic::{Arguments, Failed, Trial};
use pretty_assertions::assert_eq;

fn discover_tests(base: &str, extensions: &[&str]) -> Vec<Vec<std::path::PathBuf>> {
    let base = std::path::Path::new(base);
    let mut groups: std::collections::BTreeMap<String, Vec<std::path::PathBuf>> =
        std::collections::BTreeMap::new();

    for ext in extensions {
        let pattern = base.join(format!("*.{ext}"));
        for entry in glob::glob(pattern.to_str().unwrap()).unwrap() {
            let path = entry.unwrap();
            let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
            groups.entry(stem).or_default().push(path);
        }
    }

    groups
        .into_values()
        .filter(|paths| paths.len() == extensions.len())
        .collect()
}

fn parse_max_cols(content: &str) -> usize {
    let mut max_cols = 72;
    for line in content.lines() {
        if let Some(idx) = line.find("@columns:") {
            let rest = &line[idx + "@columns:".len()..];
            let num = rest
                .trim_start()
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .unwrap_or("");
            if let Ok(cols) = num.parse::<usize>() {
                max_cols = cols;
            }
        }
    }
    max_cols
}

fn run_format_test(
    input_path: std::path::PathBuf,
    expected_path: std::path::PathBuf,
) -> Result<(), Failed> {
    let input = std::fs::read_to_string(&input_path).map_err(|e| e.to_string())?;
    let expected = std::fs::read_to_string(&expected_path).map_err(|e| e.to_string())?;

    let max_cols = parse_max_cols(&input);
    let config = fmt::FmtConfig { max_cols };

    let output = fmt::format(&input, &config);

    assert_eq!(
        output,
        expected,
        "test case {:?}",
        input_path.file_stem().unwrap()
    );
    Ok(())
}

fn run_idempotent_test(path: std::path::PathBuf) -> Result<(), Failed> {
    let input = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;

    let max_cols = parse_max_cols(&input);
    let config = fmt::FmtConfig { max_cols };

    let output = fmt::format(&input, &config);

    assert_eq!(output, input, "idempotent test failed for {:?}", path);
    Ok(())
}

fn run_upstream_idempotent_test(input: &str, max_cols: usize) -> Result<(), Failed> {
    let config = fmt::FmtConfig { max_cols };
    let formatted = fmt::format(input, &config);
    let reformatted = fmt::format(&formatted, &config);
    assert_eq!(
        reformatted, formatted,
        "upstream formatter idempotency failed at {max_cols} columns; input: {input:?}"
    );
    Ok(())
}

fn main() {
    let args = Arguments::from_args();
    let mut trials = Vec::new();

    let tests = discover_tests("./tests/", &["in", "out"]);
    assert!(!tests.is_empty(), "no test cases found");

    for paths in &tests {
        let input_path = paths
            .iter()
            .find(|p| p.extension().unwrap() == "in")
            .unwrap()
            .clone();
        let expected_path = paths
            .iter()
            .find(|p| p.extension().unwrap() == "out")
            .unwrap()
            .clone();
        let name = input_path
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        trials.push(Trial::test(format!("fmt::{}", name), move || {
            run_format_test(input_path, expected_path)
        }));
    }

    let idem_tests = discover_tests("./tests/", &["out"]);
    assert!(!idem_tests.is_empty(), "no idempotent test cases found");

    for paths in &idem_tests {
        let path = paths[0].clone();
        let stem = path.file_stem().unwrap().to_str().unwrap().to_string();

        let name = format!("fmt::idempotent::{}", stem);

        trials.push(Trial::test(name, move || run_idempotent_test(path)));
    }

    // These checks need only the fixture sources, not Node.js or the reference
    // AST: formatting an arbitrary input once must produce a fixed point.
    for (file_name, index, input) in common::upstream_test_cases() {
        for max_cols in [24, 72] {
            let input = input.clone();
            trials.push(Trial::test(
                format!("fmt::upstream::idempotent::{file_name}::case_{index}::{max_cols}"),
                move || run_upstream_idempotent_test(&input, max_cols),
            ));
        }
    }

    let documents = common::discover_documents();
    assert!(!documents.is_empty(), "no project documents found");
    for path in documents {
        let name = format!("fmt::docs::{}", path.display());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        trials.push(Trial::test(name, move || run_idempotent_test(path)));
    }

    libtest_mimic::run(&args, trials).exit();
}
