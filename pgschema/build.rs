use std::process::exit;

fn main() {
    // The parsers are generated into OUT_DIR, not into the source tree: docs.rs (and any
    // other read-only checkout of the crate) cannot write to `src/`. `src/parser/mod.rs`
    // includes the generated files with `rustemo::rustemo_mod!`.
    let mut settings = rustemo_compiler::Settings::new().trace(false).force(true);
    if std::env::var("CARGO_FEATURE_ARRAYS").is_ok() {
        settings = settings.generator_table_type(rustemo_compiler::GeneratorTableType::Arrays);
    }

    if let Err(e) = settings.process_dir() {
        eprintln!("{}", e);
        exit(1);
    }
}
