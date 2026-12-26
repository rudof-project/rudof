use coshamo::Path;
use prefixmap::PrefixMap;
use prefixmap::error::PrefixMapError;

use crate::shex_to_sparql::Var;

/// Two variables with a path between them.
pub struct TriplePattern {
    subj: Var,
    path: Path,
    obj: Var,
}

impl TriplePattern {
    pub fn new(subj: &Var, path: &Path, obj: &Var) -> TriplePattern {
        TriplePattern {
            subj: subj.clone(),
            path: path.clone(),
            obj: obj.clone(),
        }
    }

    pub fn show_qualified(
        &self,
        formatter: &mut std::fmt::Formatter<'_>,
        prefixmap: &PrefixMap,
    ) -> Result<(), PrefixMapError> {
        let path = self.path.to_sparql(&|iri| prefixmap.qualify(iri));
        write!(formatter, "{} {} {} .", self.subj, path, self.obj).map_err(PrefixMapError::FormatError)?;
        Ok(())
    }
}
