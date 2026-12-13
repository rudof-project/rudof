use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use rudof_rdf_sink::{RdfSink, WriterSink};
use rudof_rl::{RuleSetIR, RuleSetParser};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rules = r"
        PREFIX : <http://example.org/>
        RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
        RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
    ";
    let data = r"
        PREFIX : <http://example.org/>
        :alice :parent :bob .
        :bob :parent :carol .
    ";
    let rule_set = RuleSetParser::parse(rules, None)?;
    let ir = RuleSetIR::compile(&rule_set)?;
    let base = OxigraphInMemory::from_str(data, &RDFFormat::Turtle, None, &ReaderMode::Strict)?;
    let inferred = ir.infer(&base)?;

    let mut sink = WriterSink::new(std::io::stdout());
    inferred.write_to(&mut sink)?;
    sink.finish()?;
    Ok(())
}
