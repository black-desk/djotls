// SPDX-FileCopyrightText: 2026 Chen Linxuan <me@black-desk.cn>
//
// SPDX-License-Identifier: GPL-3.0-or-later

#[path = "../fmt.rs"]
mod fmt;
#[path = "../parser/mod.rs"]
mod parser;

#[path = "../cli.rs"]
mod cli;

fn main() -> std::process::ExitCode {
    use clap::Parser;
    let matches = cli::Cli::parse();

    colog::default_builder()
        .filter_level(match matches.verbose {
            0 => log::LevelFilter::Warn,
            1 => log::LevelFilter::Info,
            2 => log::LevelFilter::Debug,
            _ => log::LevelFilter::Trace,
        })
        .init();

    log::trace!("CLI options: {:?}", matches);

    match run(matches) {
        Ok(true) => std::process::ExitCode::SUCCESS,
        Ok(false) => std::process::ExitCode::from(1),
        Err(error) => {
            eprintln!("djotfmt: {error}");
            std::process::ExitCode::from(2)
        }
    }
}

fn write_events(out: &mut impl std::io::Write, input: &str) -> std::io::Result<()> {
    for event in parser::parse_events(input) {
        let event = serde_json::json!({
            "startpos": event.startpos,
            "endpos": event.endpos,
            "annot": event.annot,
        });
        serde_json::to_writer(&mut *out, &event)?;
        writeln!(out)?;
    }
    Ok(())
}

fn run(matches: cli::Cli) -> std::io::Result<bool> {
    let mut formatted = true;

    for file in matches.input {
        log::trace!("Processing file: {}", file.display());

        let input = std::fs::read_to_string(&file)?;
        if matches.events {
            use std::io::Write;
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            write_events(&mut out, &input)?;
            out.flush()?;
            continue;
        }

        let config = fmt::FmtConfig {
            max_cols: matches.columns,
        };
        let result = fmt::format(&input, &config);
        if matches.check {
            if result != input {
                eprintln!("Needs formatting: {}", file.display());
                formatted = false;
            }
            continue;
        }

        let output: &mut dyn std::io::Write = match matches.inplace {
            false => {
                log::trace!("Writing to stdout");
                &mut std::io::stdout()
            }
            true => {
                let swap = file.with_extension("djotfmt.swp");

                log::trace!("Writing to swap file {}", swap.display());

                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    // Keep private input contents private while writing too.
                    options.mode(0o600);
                }
                &mut options.open(swap)?
            }
        };

        log::trace!("Start render file");

        output.write_all(result.as_bytes())?;

        log::trace!("File rendered");

        if !matches.inplace {
            continue;
        }

        let swap = file.with_extension("djotfmt.swp");
        assert!(swap.exists(), "Swap file does not exist");
        // Copy permissions after writing, which can clear special mode bits.
        std::fs::set_permissions(&swap, std::fs::metadata(&file)?.permissions())?;

        log::trace!(
            "Renaming swap file {} to {}",
            swap.display(),
            file.display()
        );

        std::fs::rename(file.with_extension("djotfmt.swp"), file)?;
    }

    Ok(formatted)
}

#[cfg(test)]
mod tests {
    use super::fmt;

    const PUNCTUATION: &[char] = &[' ', '\n', '\t', ',', ';', '?', '/'];

    /// A small deterministic generator keeps this property test reproducible while
    /// still exercising Unicode text, whitespace, and punctuation-heavy inputs.
    fn generated_input(seed: &mut u64) -> String {
        let length = next(seed) as usize % 257;
        let mut input = String::new();
        for _ in 0..length {
            let value = next(seed);
            if !value.is_multiple_of(4) {
                input.push(PUNCTUATION[(value >> 8) as usize % PUNCTUATION.len()]);
                continue;
            }

            let safe = ['a', 'b', 'c', 'd', 'e', 'f', 'g', '中', '文', '🙂'];
            input.push(safe[value as usize % safe.len()]);
        }
        input
    }

    fn next(seed: &mut u64) -> u64 {
        // Constants from the PCG family; deterministic across platforms.
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *seed
    }

    #[test]
    fn formatting_is_idempotent_for_generated_inputs() {
        // CI gets a sustained fuzzing run by default. Shorter runs are useful for
        // local iteration: `DJOTLS_FUZZ_DURATION_SECS=5 cargo test --bin djotfmt formatting_is_idempotent`.
        let duration_secs = std::env::var("DJOTLS_FUZZ_DURATION_SECS")
            .ok()
            .map(|value| {
                value.parse::<u64>().unwrap_or_else(|_| {
                    panic!("DJOTLS_FUZZ_DURATION_SECS must be an integer: {value:?}")
                })
            })
            .unwrap_or(120);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(duration_secs);
        let mut seed = 0xd707_1d3a_5eed_u64;
        let mut case = 0;
        while case == 0 || std::time::Instant::now() < deadline {
            let input = generated_input(&mut seed);
            for max_cols in [24, 72] {
                let config = fmt::FmtConfig { max_cols };
                let formatted = fmt::format(&input, &config);
                let reformatted = fmt::format(&formatted, &config);
                assert_eq!(
                    reformatted, formatted,
                    "formatter is not idempotent for generated case {case} at {max_cols} columns; input: {input:?}"
                );
            }
            case += 1;
        }
        eprintln!("formatter fuzz test checked {case} generated inputs in {duration_secs}s");
    }
}
