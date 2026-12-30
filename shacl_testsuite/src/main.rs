#[cfg(not(target_family = "wasm"))]
mod cli {
    use anyhow::{Context, Result};
    use clap::Parser;
    use shacl_testsuite::config::Config;
    use shacl_testsuite::print_result_mode::PrintResultMode;
    use shacl_testsuite::run_mode::RunMode;
    use shacl_testsuite::runner::Engine;
    use shacl_testsuite::suite::{RunOptions, TestSuite};
    use std::fs;
    use std::path::{Path, PathBuf};

    const DEFAULT_CONFIG: &str = "shacl_testsuite/config.toml";

    /// Runs a W3C SHACL test suite and shows the results. It also writes the implementation report for
    /// the W3C, in EARL.
    #[derive(Parser, Debug)]
    #[command(version)]
    struct Cli {
        /// The root folder of the test suite. It has the file tests/manifest.ttl
        #[arg(short = 's', long, value_name = "FOLDER")]
        suite: Option<PathBuf>,

        /// The configuration file [default: shacl_testsuite/config.toml]
        #[arg(short = 'c', long, value_name = "FILE")]
        config: Option<PathBuf>,

        /// What to do after a test fails
        #[arg(value_enum, short = 'x', long, alias = "run_mode", default_value_t)]
        run_mode: RunMode,

        /// What to show
        #[arg(value_enum, short = 'p', long, alias = "print_result_mode", default_value_t)]
        print_result_mode: PrintResultMode,

        /// Run only this test, for example core/node/closed-003, or the tests of this folder.
        /// You can repeat it
        #[arg(short = 'e', long = "entry", value_name = "NAME")]
        entries: Option<Vec<String>>,

        /// Run only the tests of this conformance criterion, for example Core. You can repeat it
        #[arg(short = 't', long = "criterion", value_name = "NAME")]
        criteria: Option<Vec<String>>,

        /// The engine that validates the data
        #[arg(value_enum, long)]
        engine: Option<Engine>,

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
            engine: cli.engine.unwrap_or(config.engine),
            entries: cli.entries.or(config.single_entries),
            criteria: cli.criteria,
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
