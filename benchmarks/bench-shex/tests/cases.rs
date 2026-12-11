//! Every case gives the result that it declares. Without this, a change that breaks validation
//! looks like a speedup.

#![cfg(not(target_family = "wasm"))]

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bench_shex::cases::{self, Expected};
    use bench_shex::pipeline::{self, Prepared};
    use shex_validation::ValidatorConfig;

    #[test]
    fn validate_cases_give_the_expected_result() {
        for case in cases::validate_cases() {
            let id = &case.id;
            let prepared = Prepared::new(&case.inputs).unwrap_or_else(|e| panic!("{id}: {e}"));
            let result = prepared.validate().unwrap_or_else(|e| panic!("{id}: {e}"));
            let mut count = 0;
            for (node, label, status) in result.iter() {
                let ok = match case.expected {
                    Expected::Conformant => status.is_conformant(),
                    Expected::NonConformant => status.is_non_conformant(),
                };
                assert!(ok, "{id}: {node}@{label} is not {:?}: {status:?}", case.expected);
                count += 1;
            }
            assert_eq!(count, case.inputs.focus_nodes, "{id}: wrong number of focus nodes");
        }
    }

    /// A non-conformant case and its conformant pair differ only in the data. So the non-conformant
    /// result comes from the data, not from a shape label that the schema does not have.
    #[test]
    fn nonconformant_cases_differ_from_their_pair_only_in_the_data() {
        let cases = cases::validate_cases();
        assert_eq!(cases.len() % 2, 0);
        for pair in cases.chunks(2) {
            let (yes, no) = (&pair[0], &pair[1]);
            assert_eq!(yes.expected, Expected::Conformant, "{}", yes.id);
            assert_eq!(no.expected, Expected::NonConformant, "{}", no.id);
            assert_eq!(no.id, yes.id.replace("/conformant", "/nonconformant"));
            assert_eq!(yes.inputs.schema, no.inputs.schema, "{}", no.id);
            assert_eq!(yes.inputs.shapemap, no.inputs.shapemap, "{}", no.id);
            assert_ne!(yes.inputs.data, no.inputs.data, "{}", no.id);
        }
    }

    #[test]
    fn schema_cases_go_through_every_schema_stage() {
        let base = pipeline::base();
        let cfg = ValidatorConfig::default();
        for case in cases::schema_cases() {
            let id = &case.id;
            let ast = pipeline::parse(&case.schema, Some(base.clone()), &base).unwrap_or_else(|e| panic!("{id}: {e}"));
            let ir = pipeline::compile(&ast, Some(base.clone()), &cfg).unwrap_or_else(|e| panic!("{id}: {e}"));
            pipeline::validator_init(&ir, &cfg).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
    }

    /// CodSpeed keeps the history of a benchmark by its name, which is `<stage>/<family>/<variant>`.
    #[test]
    fn names_are_unique_and_have_family_and_variant() {
        let ids: Vec<String> = cases::validate_cases()
            .into_iter()
            .map(|c| c.id)
            .chain(cases::schema_cases().into_iter().map(|c| c.id))
            .collect();
        let mut seen = HashSet::new();
        for id in &ids {
            let parts: Vec<&str> = id.split('/').collect();
            assert_eq!(parts.len(), 2, "{id}: not <family>/<variant>");
            let valid = |s: &str| {
                !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            };
            assert!(
                parts.iter().all(|p| valid(p)),
                "{id}: use lowercase letters, digits and _"
            );
            assert!(seen.insert(id), "{id}: a duplicate name");
        }
    }
}
