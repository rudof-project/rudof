use crate::cli::parser::InferArgs;
use crate::cli::wrappers::resolve_backend;
use crate::commands::base::{Command, CommandContext};
use anyhow::{Context, Result, anyhow};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_lib::formats::{BackendSpec, ResultDataFormat};
use rudof_lib::types::RdfSink;
use rudof_rdf::rdf_impl::OxigraphEndpoint;
use rudof_rdf_sink::SparqlUpdateSink;

/// Implementation of the `infer` command.
///
/// Loads the data and the rules or the shapes, when given, applies the SPARQL 1.2
/// RL rules or the SHACL rules, and sends the inferred triples to a sink: the
/// output, in an RDF format, or a SPARQL Update endpoint.
pub struct InferCommand {
    args: InferArgs,
}

impl InferCommand {
    pub fn new(args: InferArgs) -> Self {
        Self { args }
    }

    fn load_data(&self, ctx: &mut CommandContext) -> Result<()> {
        let backend = resolve_backend(&self.args.common);
        if self.args.data.is_empty() && !matches!(backend, BackendSpec::Endpoint(_) | BackendSpec::Lbug) {
            return Ok(());
        }
        let data_format = self.args.data_format.into();
        let reader_mode = self.args.reader_mode.into();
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
        if let Some(extraction) = &html_extraction {
            loading = loading.with_html_extraction(extraction);
        }
        loading.execute()?;
        Ok(())
    }

    fn load_rules(&self, ctx: &mut CommandContext) -> Result<()> {
        let Some(rules) = &self.args.rules else {
            return Ok(());
        };
        let rules_format = self.args.rules_format.into();
        let mut loading = ctx.rudof.load_rules(rules).with_rules_format(&rules_format);
        if let Some(base) = self.args.rules_base.as_deref() {
            loading = loading.with_base(base);
        }
        loading.execute()?;
        Ok(())
    }

    /// Whether the command runs the SHACL rules of a shapes graph, not SPARQL 1.2 RL rules.
    fn uses_shacl(&self) -> bool {
        self.args.shacl || self.args.shapes.is_some() || !self.args.rule_sets.is_empty()
    }

    fn load_shapes(&self, ctx: &mut CommandContext) -> Result<()> {
        let Some(shapes) = &self.args.shapes else {
            return Ok(());
        };
        let shapes_format = self.args.shapes_format.into();
        ctx.rudof
            .load_shacl_shapes()
            .with_shacl_schema(shapes)
            .with_shacl_schema_format(&shapes_format)
            .execute()?;
        Ok(())
    }

    /// Sends the inferred triples to `--result-endpoint`.
    fn infer_to_endpoint(&self, ctx: &mut CommandContext, url: &str) -> Result<()> {
        let strategy = self.args.strategy.into();
        let iri = IriS::new(url).map_err(|e| anyhow!("Invalid --result-endpoint '{url}': {e}"))?;
        let endpoint = OxigraphEndpoint::new(&iri, &PrefixMap::new())
            .map_err(|e| anyhow!("Failed to connect to the SPARQL endpoint '{url}': {e}"))?;
        let batch_size = usize::try_from(self.args.result_batch_size).unwrap_or(usize::MAX);
        let mut sink = SparqlUpdateSink::new(endpoint).with_batch_size(batch_size);
        let report = if self.uses_shacl() {
            ctx.rudof
                .infer_shacl(&mut sink)
                .with_rule_sets(&self.args.rule_sets)
                .execute()?
        } else {
            ctx.rudof.infer(&mut sink).with_strategy(&strategy).execute()?
        };
        sink.finish().context("Failed to write the inferred triples")?;
        writeln!(ctx.writer, "Inserted {} inferred triples into {url}", report.triples)?;
        Ok(())
    }

    /// Writes the inferred triples to the output in `--result-format`.
    fn infer_to_writer(&self, ctx: &mut CommandContext) -> Result<()> {
        let strategy = self.args.strategy.into();
        let result_format: ResultDataFormat = self.args.result_format.into();
        if self.uses_shacl() {
            ctx.rudof
                .serialize_shacl_inference(&mut ctx.writer)
                .with_rule_sets(&self.args.rule_sets)
                .with_result_format(&result_format)
                .execute()?;
            return Ok(());
        }
        ctx.rudof
            .serialize_inference(&mut ctx.writer)
            .with_strategy(&strategy)
            .with_result_format(&result_format)
            .execute()?;
        Ok(())
    }
}

impl Command for InferCommand {
    fn name(&self) -> &'static str {
        "infer"
    }

    fn execute(&self, ctx: &mut CommandContext) -> Result<()> {
        self.load_data(ctx)?;
        self.load_rules(ctx)?;
        self.load_shapes(ctx)?;
        match &self.args.result_endpoint {
            Some(url) => self.infer_to_endpoint(ctx, url),
            None => self.infer_to_writer(ctx),
        }
    }
}
