use crate::cli::parser::PgschemaArgs;
use crate::commands::base::{Command, CommandContext};
use anyhow::Result;
use rudof_lib::formats::VizEngine;

/// Implementation of the `pgschema` command.
///
/// This struct holds the specific arguments parsed by `clap` and
/// implements the [Command] trait to execute Property Graph Schema logic.
pub struct PgschemaCommand {
    /// Arguments specific to Property Graph Schema command.
    args: PgschemaArgs,
}

impl PgschemaCommand {
    pub fn new(args: PgschemaArgs) -> Self {
        Self { args }
    }
}

impl Command for PgschemaCommand {
    /// Returns the unique identifier for this command.
    fn name(&self) -> &'static str {
        "pgschema"
    }

    /// Executes the Property Graph Schema command logic.
    ///
    /// With no `--schema`, there is nothing new to load, so this just
    /// re-serializes whatever PGSchema is already loaded in the session
    /// (useful in the interactive shell, where state persists across
    /// commands).
    fn execute(&self, ctx: &mut CommandContext) -> Result<()> {
        let pg_schema_format = self.args.schema_format.into();
        let result_pg_schema_format = self.args.result_schema_format.into();
        let viz_engine: Option<VizEngine> = self.args.viz_engine.map(Into::into);

        if let Some(schema) = &self.args.schema {
            ctx.rudof
                .load_pg_schema(schema)
                .with_pg_schema_format(&pg_schema_format)
                .execute()?;
        }

        let mut serialization = ctx
            .rudof
            .serialize_pg_schema(&mut ctx.writer)
            .with_result_pg_schema_format(&result_pg_schema_format);
        if let Some(engine) = &viz_engine {
            serialization = serialization.with_viz_engine(engine);
        }
        serialization.execute()?;

        Ok(())
    }
}
