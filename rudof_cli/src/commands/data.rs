use crate::cli::parser::DataArgs;
use crate::cli::wrappers::resolve_backend;
use crate::commands::base::{Command, CommandContext};
use anyhow::Result;
use rudof_lib::formats::{BackendSpec, VizEngine};

/// Implementation of the `data` command.
///
/// This struct holds the specific arguments parsed by `clap` and
/// implements the [Command] trait to execute Data command logic.
pub struct DataCommand {
    /// Arguments specific to Data command.
    args: DataArgs,
}

impl DataCommand {
    pub fn new(args: DataArgs) -> Self {
        Self { args }
    }
}

impl Command for DataCommand {
    /// Returns the unique identifier for this command.
    fn name(&self) -> &'static str {
        "data"
    }

    /// Executes the Data command logic.
    ///
    /// With no `data` arguments (and no `--endpoint`/`--backend endpoint=...`),
    /// there is nothing new to load, so this just re-serializes whatever data
    /// is already loaded in the session (useful in the interactive shell,
    /// where state persists across commands).
    fn execute(&self, ctx: &mut CommandContext) -> Result<()> {
        let data_format = self.args.data_format.into();
        let reader_mode = self.args.reader_mode.into();
        let result_format = self.args.result_format.into();
        let viz_engine: Option<VizEngine> = self.args.viz_engine.map(Into::into);

        let backend = resolve_backend(&self.args.common);
        let has_data_source =
            !self.args.data.is_empty() || matches!(backend, BackendSpec::Endpoint(_) | BackendSpec::Lbug);

        if has_data_source {
            let html_extraction = self.args.common.html_extraction();
            let mut loading = ctx
                .rudof
                .load_data()
                .with_data_format(&data_format)
                .with_reader_mode(&reader_mode)
                .with_backend(backend)
                .with_endpoint_limits(self.args.common.endpoint_limits());
            if !self.args.data.is_empty() {
                loading = loading.with_data(&self.args.data);
            }
            if let Some(base) = self.args.base.as_deref() {
                loading = loading.with_base(base);
            }
            if !self.args.prefixes.is_empty() {
                loading = loading.with_prefixes(&self.args.prefixes);
            }
            if let Some(extraction) = &html_extraction {
                loading = loading.with_html_extraction(extraction);
            }
            loading.execute()?;
        }

        let mut serialization = ctx
            .rudof
            .serialize_data(&mut ctx.writer)
            .with_result_data_format(&result_format);
        if let Some(engine) = &viz_engine {
            serialization = serialization.with_viz_engine(engine);
        }
        if let Some(nodes) = self.args.predicate_nodes {
            serialization = serialization.with_predicate_nodes(nodes.into());
        }
        serialization.execute()?;

        Ok(())
    }
}
