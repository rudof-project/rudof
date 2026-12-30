use crate::{
    cli::{
        parser::{
            CommonArgsOutputForceOverWrite, PgschemaValidateArgs, ShaclValidateArgs, ShexValidateArgs, ValidateArgs,
        },
        wrappers::ValidationModeCli,
    },
    commands::{
        PgschemaValidateCommand, ShaclValidateCommand, ShexValidateCommand,
        base::{Command, CommandContext},
    },
};
use anyhow::Result;

/// Implementation of the `validate` command.
///
/// This struct holds the specific arguments parsed by `clap` and
/// implements the [Command] trait to execute validation logic.
pub struct ValidateCommand {
    /// Arguments specific to validate.
    args: ValidateArgs,
}

impl ValidateCommand {
    pub fn new(args: ValidateArgs) -> Self {
        Self { args }
    }

    /// Convert ValidateArgs to ShexValidateArgs
    fn to_shex_args(&self) -> Result<ShexValidateArgs> {
        Ok(ShexValidateArgs {
            data: self.args.data.clone(),
            schema: self.args.schema.clone(),
            compiled_schema: None,
            compile_to: None,
            schema_format: self.args.schema_format,
            shapemap: self.args.shapemap.clone(),
            shapemap_format: Some(self.args.shapemap_format),
            node: self.args.node.clone(),
            sort_by: self.args.sort_by.into(),
            shape: self.args.shape.clone(),
            data_format: self.args.data_format,
            base_schema: self.args.base_schema.clone(),
            base_data: self.args.base_data.clone(),
            reader_mode: self.args.reader_mode,
            result_format: self.args.result_format.into(),
            details_layout: self.args.details_layout,
            map_state: self.args.map_state.clone(),
            max_steps: self.args.max_steps,
            strategy: crate::cli::wrappers::EndpointStrategyCli::Sparql,
            strict_iris: false,
            external_resolvers: Vec::new(),
            list_external_resolvers: false,
            show_intermediate_results: self.args.show_intermediate_results,
            statistics: self.args.statistics,
            visited: self.args.visited.clone(),
            visited_format: self.args.visited_format,
            valid: self.args.valid.clone(),
            valid_format: self.args.valid_format,
            invalid: self.args.invalid.clone(),
            invalid_format: self.args.invalid_format,
            common: self.args.common.clone(),
        })
    }

    /// Convert ValidateArgs to ShaclValidateArgs  
    fn to_shacl_args(&self) -> Result<ShaclValidateArgs> {
        Ok(ShaclValidateArgs {
            data: self.args.data.clone(),
            data_format: self.args.data_format,
            base_data: self.args.base_data.clone(),
            reader_mode: self.args.reader_mode,
            shapes: self.args.schema.clone(),
            shapes_format: self.args.schema_format.try_into()?,
            base_shapes: self.args.base_schema.clone(),
            mode: self.args.shacl_validation_mode,
            result_format: self.args.result_format.into(),
            sort_by: self.args.sort_by.into(),
            no_errors: self.args.no_errors,
            with_evidences: self.args.with_evidences,
            evidences_shapes_only: self.args.evidences_shapes_only,
            recursion_semantics: self.args.recursion_semantics,
            allow_service: self.args.allow_service,
            fetch_strategy: None,
            statistics: self.args.statistics,
            visited: self.args.visited.clone(),
            visited_format: self.args.visited_format,
            valid: self.args.valid.clone(),
            valid_format: self.args.valid_format,
            invalid: self.args.invalid.clone(),
            invalid_format: self.args.invalid_format,
            common: self.args.common.clone(),
        })
    }

    /// Convert ValidateArgs to PgschemaValidateArgs
    fn to_pgschema_args(&self) -> Result<PgschemaValidateArgs> {
        Ok(PgschemaValidateArgs {
            schema: self.args.schema.clone(),
            data: self.args.data.clone(),
            data_format: self.args.data_format,
            typemap: self.args.shapemap.clone(),
            result_validation_format: self.args.result_format.try_into()?,
            common: CommonArgsOutputForceOverWrite {
                output: self.args.common.output.clone(),
                force_overwrite: self.args.common.force_overwrite,
            },
        })
    }
}

impl Command for ValidateCommand {
    /// Returns the unique identifier for this command.
    fn name(&self) -> &'static str {
        "validate"
    }

    /// Executes the validate logic.
    fn execute(&self, ctx: &mut CommandContext) -> Result<()> {
        match self.args.validation_mode {
            ValidationModeCli::ShEx => {
                let shex_args = self.to_shex_args()?;
                let cmd = ShexValidateCommand::new(shex_args);
                cmd.execute(ctx)
            },
            ValidationModeCli::Shacl => {
                let shacl_args = self.to_shacl_args()?;
                let cmd = ShaclValidateCommand::new(shacl_args);
                cmd.execute(ctx)
            },
            ValidationModeCli::PGSchema => {
                let pgschema_args = self.to_pgschema_args()?;
                let cmd = PgschemaValidateCommand::new(pgschema_args);
                cmd.execute(ctx)
            },
        }
    }
}
