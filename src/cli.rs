// SPDX-FileCopyrightText: 2026 Chen Linxuan <me@black-desk.cn>
//
// SPDX-License-Identifier: GPL-3.0-or-later

#[derive(clap::Parser, Debug)]
#[command(
    name = "djotfmt",
    version,
    about = "A tool to format Djot markup documentation.",
    long_about= include_str!("../docs/long_about.txt").trim(),
    after_help= include_str!("../docs/after_help.txt").trim(),
)]
pub struct Cli {
    #[arg(short, long, action = clap::ArgAction::Count, help = "Set verbosity level")]
    pub verbose: u8,

    #[arg(default_value = "/dev/stdin", help = "Input file(s)")]
    pub input: Vec<std::path::PathBuf>,

    #[clap(short, help = "Inplace edit <file>s")]
    pub inplace: bool,

    #[arg(
        long,
        conflicts_with = "inplace",
        help = "Check formatting without changing files"
    )]
    pub check: bool,

    #[arg(
        long,
        conflicts_with_all = ["check", "inplace", "columns"],
        help = "Print parser events as JSON lines instead of formatting"
    )]
    pub events: bool,

    #[clap(
        short,
        help = "Set the maximum number of allowed columns",
        default_value_t = 72
    )]
    pub columns: usize,
}
