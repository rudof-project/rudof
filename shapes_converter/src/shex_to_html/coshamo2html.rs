use super::{HtmlSchema, HtmlShape, Name, ShEx2HtmlConfig, ShEx2HtmlError, ShapeTemplateEntry, ValueConstraint};
use crate::CoShaMo2Uml;
use crate::shex_to_uml::Texts;
use coshamo::{Annotations, CoShaMo, Property, Shape, ShapeLabel};
use minijinja::{Environment, Template, path_loader, value::Serde};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_viz::VizConfig;
#[cfg(not(target_family = "wasm"))]
use rudof_viz::{DiagramScope, ImageFormat, VizEngine};
use std::ffi::OsStr;
use std::fs::OpenOptions;
#[cfg(not(target_family = "wasm"))]
use std::io::{BufWriter, Write};
use std::path::Path;

/// Converts CoShaMo models to HTML pages: one for the model, and one for each shape.
pub struct CoShaMo2Html {
    config: ShEx2HtmlConfig,
    current_html: HtmlSchema,
    uml_converter: CoShaMo2Uml,
    viz_config: VizConfig,
    prefixmap: PrefixMap,
}

impl CoShaMo2Html {
    pub fn new(config: ShEx2HtmlConfig) -> Self {
        CoShaMo2Html {
            uml_converter: CoShaMo2Uml::new(&config.shex2uml),
            config,
            current_html: HtmlSchema::new(),
            viz_config: VizConfig::default(),
            prefixmap: PrefixMap::new(),
        }
    }

    /// Sets how the embedded diagrams look.
    #[must_use]
    pub fn with_viz_config(mut self, viz_config: VizConfig) -> Self {
        self.viz_config = viz_config;
        self
    }

    pub fn current_html(&self) -> &HtmlSchema {
        &self.current_html
    }

    pub fn convert(&mut self, coshamo: &CoShaMo) -> Result<(), ShEx2HtmlError> {
        self.prefixmap = coshamo.prefixmap().clone().without_rich_qualifying();
        if self.config.embed_svg_schema || self.config.embed_svg_shape {
            self.uml_converter.convert(coshamo)?;
        }
        let parent = self.create_name_for_schema();
        for (label, shape) in coshamo.shapes() {
            let html_shape = self.convert_shape(label, shape, &parent)?;
            let (node, _) = self.current_html.get_node_adding_label(&html_shape.name().name());
            self.current_html.add_component(node, html_shape)?;
        }

        if self.config.embed_svg_shape {
            let names: Vec<_> = self.current_html.shapes().map(|shape| shape.name().name()).collect();
            let mut images = Vec::new();
            for name in names {
                images.push((name.clone(), self.create_svg_shape(&name)?));
            }
            for shape in self.current_html.shapes_mut() {
                let name = shape.name().name();
                if let Some((_, svg)) = images.iter().find(|(n, _)| *n == name) {
                    shape.set_svg_shape(svg);
                }
            }
        }
        if self.config.embed_svg_schema {
            let svg = self.create_svg_schema()?;
            self.current_html.set_svg_schema(&svg);
        }
        Ok(())
    }

    fn convert_shape(&mut self, label: &ShapeLabel, shape: &Shape, parent: &Name) -> Result<HtmlShape, ShEx2HtmlError> {
        let mut name = self.shape_name(label);
        self.add_label(&mut name, shape.annotations());
        let mut html_shape = HtmlShape::new(name, parent.clone());

        for label in shape.extends() {
            let name = self.referenced_shape(label, parent)?;
            html_shape.add_extends(&name);
        }
        for constraint in shape.constraint().conjuncts() {
            if let coshamo::ValueConstraint::Ref(label) = constraint {
                self.referenced_shape(label, parent)?;
            }
        }
        if !shape.constraint().is_any() {
            html_shape.set_constraint(&self.text(shape.constraint()));
        }
        for (path, property) in shape.property_ranges() {
            let text = Texts::plain(&self.prefixmap).path(&path, None);
            let mut name = match path.predicate() {
                Some(predicate) => self.iri_name(predicate).with_text(&text),
                None => Name::new(&text, None, self.config.target_folder()),
            };
            self.add_label(&mut name, property.annotations());
            let value = self.convert_value(&property, parent)?;
            html_shape.add_entry(ShapeTemplateEntry::new(name, value, property.cardinality().into()));
        }
        Ok(html_shape)
    }

    fn convert_value(&mut self, property: &Property, parent: &Name) -> Result<ValueConstraint, ShEx2HtmlError> {
        let mut constraints = property.value().conjuncts();
        if constraints
            .iter()
            .any(|c| matches!(c, coshamo::ValueConstraint::Ref(_)))
        {
            // The link does not show that the values are nodes
            constraints.retain(|c| !matches!(c, coshamo::ValueConstraint::NodeKind(_)));
        }
        let value = coshamo::ValueConstraint::and(constraints.into_iter().cloned());
        if !property.set_constraints().is_empty() || !property.triple().is_any() {
            let texts = Texts::plain(&self.prefixmap);
            let set_constraints = property.set_constraints().iter().map(|c| texts.set_constraint(c));
            let text = std::iter::once(texts.constraint(&value)).chain(texts.reifiers(property));
            let text = text.chain(set_constraints);
            return Ok(ValueConstraint::Text(text.collect::<Vec<_>>().join(" ")));
        }
        Ok(match &value {
            coshamo::ValueConstraint::Any => ValueConstraint::Any,
            coshamo::ValueConstraint::Datatype(iri) => ValueConstraint::datatype(self.iri_name(iri)),
            coshamo::ValueConstraint::Ref(label) => ValueConstraint::Ref(self.referenced_shape(label, parent)?),
            other => ValueConstraint::Text(self.text(other)),
        })
    }

    fn text(&self, constraint: &coshamo::ValueConstraint) -> String {
        Texts::plain(&self.prefixmap).constraint(constraint)
    }

    /// The page of a shape that other shapes use, although the model may not have the shape.
    fn referenced_shape(&mut self, label: &ShapeLabel, parent: &Name) -> Result<Name, ShEx2HtmlError> {
        let name = self.shape_name(label);
        let (node, found) = self.current_html.get_node_adding_label(&name.name());
        if !found {
            self.current_html
                .add_component(node, HtmlShape::new(name.clone(), parent.clone()))?;
        }
        Ok(name)
    }

    fn shape_name(&self, label: &ShapeLabel) -> Name {
        match label {
            ShapeLabel::Iri(iri) => self.iri_name(iri),
            ShapeLabel::BNode(_) => Name::new(&label.to_string(), None, self.config.target_folder()),
        }
    }

    fn iri_name(&self, iri: &IriS) -> Name {
        let text = self.prefixmap.qualify(iri);
        Name::new(&text, Some(iri.as_str()), self.config.target_folder())
    }

    fn add_label(&self, name: &mut Name, annotations: &Annotations) {
        let mut labels = self.config.annotation_label.iter();
        if let Some(label) = labels.find_map(|predicate| annotations.text(predicate)) {
            name.add_label(label);
        }
    }

    fn create_name_for_schema(&self) -> Name {
        let landing_page = self.config.landing_page();
        let name = landing_page.file_stem().unwrap_or_else(|| OsStr::new("index"));
        Name::new(&name.to_string_lossy(), None, &landing_page)
    }

    #[cfg(target_family = "wasm")]
    pub fn create_svg_schema(&self) -> Result<String, ShEx2HtmlError> {
        Ok(String::new())
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn create_svg_schema(&self) -> Result<String, ShEx2HtmlError> {
        let mut str_writer = BufWriter::new(Vec::new());
        self.uml_converter.as_image(
            str_writer.by_ref(),
            ImageFormat::Svg,
            &DiagramScope::all(),
            VizEngine::PlantUml,
            &self.viz_config,
            self.config.shex2uml.plantuml_path(),
        )?;
        let str = String::from_utf8(str_writer.into_inner()?)?;
        Ok(str)
    }

    #[cfg(target_family = "wasm")]
    #[expect(clippy::result_large_err)]
    pub fn create_svg_shape(&self, _name: &str) -> Result<String, ShEx2HtmlError> {
        Ok(String::new())
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn create_svg_shape(&self, name: &str) -> Result<String, ShEx2HtmlError> {
        let mut str_writer = BufWriter::new(Vec::new());
        self.uml_converter.as_image(
            str_writer.by_ref(),
            ImageFormat::Svg,
            &DiagramScope::neighs(name),
            VizEngine::PlantUml,
            &self.viz_config,
            self.config.shex2uml.plantuml_path(),
        )?;
        let str = String::from_utf8(str_writer.into_inner()?)?;
        Ok(str)
    }

    pub fn export_schema<P: AsRef<Path>>(&self, path: P) -> Result<(), ShEx2HtmlError> {
        let environment = create_env(path);
        let landing_page = self.config.landing_page();
        let template = environment.get_template(self.config.landing_page_name.as_str())?;
        let out = OpenOptions::new()
            .write(true)
            .truncate(true)
            .create(true)
            .open(landing_page)
            .map_err(|e| ShEx2HtmlError::ErrorCreatingLandingPage {
                name: self.config.landing_page_name().clone(),
                error: e,
            })?;

        /* Generate landing page */
        template.render_captured_to(Serde(self.current_html.to_landing_html_schema(&self.config)), out)?;

        /* Generate a page for each shape */
        let shape_template = environment.get_template(self.config.shape_template_name.as_str())?;
        for shape in self.current_html.shapes() {
            generate_shape_page(shape, &shape_template, &self.config)?;
        }
        Ok(())
    }
}

pub fn create_env<P: AsRef<Path>>(path: P) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_loader(path_loader(path));
    env
}

fn generate_shape_page(
    shape: &HtmlShape,
    template: &Template<'_, '_>,
    _config: &ShEx2HtmlConfig,
) -> Result<(), ShEx2HtmlError> {
    let name = shape.name();
    if let Some((path, _local_name)) = name.get_path_localname() {
        let file_name = path.as_path().display().to_string();
        let out_shape = OpenOptions::new()
            .write(true)
            .truncate(true)
            .create(true)
            .open(path)
            .map_err(|e| ShEx2HtmlError::ErrorCreatingShapesFile {
                name: file_name,
                error: e,
            })?;
        let _state = template.render_captured_to(Serde(shape), out_shape)?;
        Ok(())
    } else {
        // It doesn't generate local page because name doesn't have a local ref
        Ok(())
    }
}

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use super::*;

    const YAML: &str = "
prefixes: { ex: http://example.org/, xsd: http://www.w3.org/2001/XMLSchema# }
shapes:
  ex:Person:
    label: A person
    nodeKind: IRI
    properties:
      ex:name: { datatype: xsd:string, card: 1..3, label: Its name }
      ex:knows: { shape: ex:Person, card: 0..* }
      ex:gender: { values: [ex:Male, ex:Female], card: 2..* }
      ^ex:owns: { nodeKind: IRI, shape: ex:Thing }
      ex:address/ex:city: { nodeKind: IRI, uniqueLang: true, disjoint: ex:birthPlace }
  ex:Employee: { shape: ex:Person }
  <http://other.org/a/b>:
    extends: ex:Person
    properties: { ex:code: { card: 2 } }
";

    #[test]
    fn a_model_has_a_page_for_each_shape() {
        let folder = tempfile::tempdir().unwrap();
        let config = ShEx2HtmlConfig::default()
            .with_target_folder(folder.path())
            .with_embed_svg_schema(false)
            .with_embed_svg_shape(false);
        let mut converter = CoShaMo2Html::new(config.clone());
        converter.convert(&CoShaMo::from_yaml(YAML).unwrap()).unwrap();
        converter
            .export_schema(concat!(env!("CARGO_MANIFEST_DIR"), "/default_templates"))
            .unwrap();
        let read = |name: &str| {
            let page = std::fs::read_to_string(folder.path().join(name)).unwrap();
            page.split_whitespace().collect::<Vec<_>>().join(" ")
        };

        let landing_page = std::fs::read_to_string(config.landing_page()).unwrap();
        for expected in [
            "ex_Person.html",
            "A person",
            "_http___other.org_a_b_.html",
            "ex_Thing.html",
        ] {
            assert!(landing_page.contains(expected), "{expected}: {landing_page}");
        }
        let person = read("ex_Person.html");
        for expected in [
            "<p>IRI</p>",
            "xsd:string</a>",
            "Its name",
            "From 1 to 3",
            "@<a href=\"ex_Person.html\">ex:Person</a>",
            "[ ex:Male ex:Female ]",
            "2 or more",
            "^ex:owns",
            "ex:address&#x2f;ex:city",
            "uniqueLang",
            "disjoint=ex:birthPlace",
            "@<a href=\"ex_Thing.html\">ex:Thing</a>",
        ] {
            assert!(person.contains(expected), "{expected}: {person}");
        }
        // The conjunction with a shape does not extend it
        let employee = read("ex_Employee.html");
        assert!(employee.contains("<p>@ex:Person</p>"), "{employee}");
        assert!(!employee.contains("ex_Person.html"), "{employee}");
        let other = read("_http___other.org_a_b_.html");
        for expected in ["Exactly 2", "<a href=\"ex_Person.html\">ex:Person</a>"] {
            assert!(other.contains(expected), "{expected}: {other}");
        }
    }
}
