#[cfg(not(target_family = "wasm"))]
mod cli {
    use anyhow::{Context, Result};
    use clap::Parser;
    use srl_testsuite::config::Config;
    use srl_testsuite::print_result_mode::PrintResultMode;
    use srl_testsuite::run_mode::RunMode;
    use srl_testsuite::suite::{RunOptions, TestSuite};
    use std::fs;
    use std::path::{Path, PathBuf};

    const DEFAULT_CONFIG: &str = "srl_testsuite/config.toml";

    /// Runs the W3C test suite of SPARQL 1.2 RL and shows the results. It also writes the implementation report for
    /// the W3C, in EARL.
    #[derive(Parser, Debug)]
    #[command(version)]
    struct Cli {
        /// The root folder of the test suite. It has the file manifest-sparql-rl.ttl
        #[arg(short = 's', long, value_name = "FOLDER")]
        suite: Option<PathBuf>,

        /// The configuration file [default: srl_testsuite/config.toml]
        #[arg(short = 'c', long, value_name = "FILE")]
        config: Option<PathBuf>,

        /// What to do after a test fails
        #[arg(value_enum, short = 'x', long, alias = "run_mode", default_value_t)]
        run_mode: RunMode,

        /// What to show
        #[arg(value_enum, short = 'p', long, alias = "print_result_mode", default_value_t)]
        print_result_mode: PrintResultMode,

        /// Run only this test, for example eval/eval-basic-01, or the tests of this folder.
        /// You can repeat it
        #[arg(short = 'e', long = "entry", value_name = "NAME")]
        entries: Option<Vec<String>>,

        /// Write the output to this file, and the totals to the terminal
        #[arg(short = 'o', long, value_name = "FILE")]
        output_file: Option<PathBuf>,
    }

    pub fn main() -> Result<()> {
        let cli = Cli::parse();
        let config = match &cli.config {
            Some(path) => Config::from_file(path)?,
            None if Path::new(DEFAULT_CONFIG).exists() => Config::from_file(Path::new(DEFAULT_CONFIG))?,
            None => Config::default(),
        };

        let suite = TestSuite::load(&cli.suite.unwrap_or(config.suite))?;
        let result = suite.run(&RunOptions {
            run_mode: cli.run_mode,
            entries: cli.entries.or(config.single_entries),
            excluded: config.excluded_entries,
        })?;

        let text = cli.print_result_mode.render(&result)?;
        match &cli.output_file {
            Some(path) => fs::write(path, text).with_context(|| format!("Error writing {}", path.display()))?,
            None => print!("{text}"),
        }
        if cli.output_file.is_some() || cli.print_result_mode.is_earl() {
            eprintln!("{}", result.totals());
        }
        Ok(())
    }
}

#[cfg(not(target_family = "wasm"))]
fn main() -> anyhow::Result<()> {
    cli::main()
}

#[cfg(target_family = "wasm")]
fn main() {}
