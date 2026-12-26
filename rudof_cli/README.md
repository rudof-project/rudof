# rudof_cli

[![crates.io](https://img.shields.io/crates/v/rudof_cli.svg)](https://crates.io/crates/rudof_cli)
[![docs.rs](https://img.shields.io/docsrs/rudof_cli)](https://docs.rs/rudof_cli)

The command line tool of rudof, a semantic-less tool for the Semantic Web. It inspects RDF data and validates it with ShEx, SHACL or PG-Schema. It also runs SPARQL queries and converts between data modeling languages such as ShEx, SHACL, DCTAP and rdf-config. Other commands generate synthetic data, and start an interactive shell or an MCP server.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo install rudof_cli
```

The crate installs two binaries:

| Binary | Purpose |
| --- | --- |
| `rudof` | The command line tool. |
| `rudof-completions` | Generates shell completion scripts. |

The [installation page](https://rudof-project.github.io/rudof/general/installation.html) of the user manual describes the other ways to install rudof: release binaries, Debian packages, Nix and Docker.

## Usage

```sh
rudof validate examples/user.ttl --schema examples/user.shex --shapemap examples/user.sm
```

Run `rudof --help` for the list of commands, and `rudof <command> --help` for the options of one command. The [CLI reference](https://rudof-project.github.io/rudof/cli_usage/index.html) of the user manual documents every command.

## Documentation

- The [user manual](https://rudof-project.github.io/rudof/).
- The [API reference](https://docs.rs/rudof_cli). The library part of the crate is for internal use.

## Internals

The crate uses the command pattern, in three layers.

### CLI layer: cli/

- `parser/` defines the command line with the Clap derive macros. It has one file per command (`data.rs`, `shex.rs`, `query.rs` and more) and a shared `base.rs` with the `Command` enum. Shared arguments are in `CommonArgsAll`, `CommonArgsNoBackend` and `CommonArgsOutputForceOverWrite`.
- `wrappers/` holds CLI versions of the library enums, one file per domain. The `cli_wrapper!` macro generates each wrapper: a Clap `ValueEnum`, the conversions to and from the library type, and the help text. The parser uses only these wrapper types, so the command line and the library can change independently.
- `prefix_expand.rs` expands prefixed names in arguments, for example `es:E10`.

### Command layer: commands/

- `base.rs` defines the core of the command system:
  - The `Command` trait, with `execute(&self, ctx: &mut CommandContext)` and `name(&self)`.
  - `CommandContext`, the shared environment of a command: the output writer, a configured `Rudof` instance, the debug level and the color support. `CommandContext::from_cli` loads the configuration, creates the `Rudof` instance and the writer, and detects the terminal capabilities.
  - `CommandFactory::create`, which maps each `Command` enum variant to a boxed `Command` object.
  - `extract_common`, which gets the shared arguments of each command.
- One module per command (`shex.rs`, `shacl_validate.rs`, `query.rs` and more). Each command converts the wrapper types to library types, calls `rudof_lib`, and writes the result to the context writer.

### Output layer: output/

- `color.rs` decides whether to use color (always, never or auto). It reads `FORCE_COLOR` and `NO_COLOR`, detects the terminal with `supports-color`, and caches the result.
- `writer.rs` creates the writer: stdout with color detection, or a file without color. It refuses to overwrite a file unless the user passes `--force-overwrite`.
- `error_display.rs` formats errors for the user.

### Other modules

| Module | Purpose |
| --- | --- |
| `shell/` | The interactive shell (`rudof shell`), built on `rustyline`: the read-eval-print loop and the completer. |
| `generator/completions.rs` | The `rudof-completions` binary. |
| `logging.rs` | The `tracing` setup and the `RUST_LOG` handling. |
| `signals.rs` | Ctrl+C handling inside the interactive shell. |

### Command lifecycle

`main.rs` runs each command in five steps:

1. Setup: load `.env` files, configure logging to stderr, and set the environment for dependent libraries.
2. Parsing: read the arguments with `clientele::args_os()` and `Cli::parse_from()`. This also accepts paths that are not valid UTF-8.
3. Factory: create the command object with `CommandFactory::create()`.
4. Context: build the `CommandContext` with `CommandContext::from_cli()`.
5. Execution: call `command.execute(&mut ctx)`. Errors go up with `?` and `main` reports them.

### Add a command

1. Create `cli/parser/my_command.rs` with the arguments structure. Flatten the matching shared arguments (`CommonArgsAll`, `CommonArgsNoBackend` or `CommonArgsOutputForceOverWrite`). Use wrapper types for enums.

   ```rust
   #[derive(Args, Debug, Clone)]
   pub struct MyCommandArgs {
       #[command(flatten)]
       pub common: CommonArgsNoBackend,

       /// Input data file
       #[arg(short, long)]
       pub input: String,

       /// Data format
       #[arg(short, long, value_enum)]
       pub format: DataFormatCli,
   }
   ```

2. Add a variant to the `Command` enum in `cli/parser/base.rs`. The doc comment of the variant is the help text.
3. Add a match arm to `extract_common` in `commands/base.rs`.
4. Create `commands/my_command.rs` with a type that implements `Command`:

   ```rust
   pub struct MyCommand {
       args: MyCommandArgs,
   }

   impl Command for MyCommand {
       fn name(&self) -> &'static str {
           "my-command"
       }

       fn execute(&self, ctx: &mut CommandContext) -> Result<()> {
           let format = (&self.args.format).into();
           // Call rudof_lib through ctx.rudof
           writeln!(ctx.writer, "Done")?;
           Ok(())
       }
   }
   ```

5. Register the module in `commands/mod.rs`, and add a match arm to `CommandFactory::create`.
6. Document the command in a new page in `docs/src/cli_usage/`, and add it to `docs/src/SUMMARY.md`.

### Dependencies

| Crate | Use |
| --- | --- |
| `clap`, `clap_complete`, `clap_complete_nushell` | Arguments and shell completions. |
| `rustyline` | The interactive shell. |
| `tokio` | The async runtime. |
| `anyhow`, `thiserror` | Errors. |
| `tracing`, `tracing-subscriber` | Logging. |
| `tabled` | Tables in the output. |
| `supports-color` | Color detection. |
| `clientele` | Argument helpers. |

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.
