use crate::{Result, Rudof, errors::DataError, formats::DataReaderMode};
#[cfg(not(target_family = "wasm"))]
use crate::{api::data::staging::journal_snapshot, formats::DataFormat, types::Data};
#[cfg(not(target_family = "wasm"))]
use reqwest::blocking::ClientBuilder;
#[cfg(not(target_family = "wasm"))]
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderValue, USER_AGENT};
#[cfg(not(target_family = "wasm"))]
use sparql_service::RdfData;
#[cfg(not(target_family = "wasm"))]
use {crate::api::data::implementations::merge_html, rudof_iri::IriS};

/// Accept header advertising every RDF serialization Rudof can parse, in
/// order of preference, so a Linked Data server can content-negotiate a
/// format we can actually read.
#[cfg(not(target_family = "wasm"))]
const RDF_ACCEPT: &str = "text/turtle, application/rdf+xml;q=0.9, application/ld+json;q=0.8, \
                          application/trig;q=0.7, application/n-quads;q=0.6, application/n-triples;q=0.5, \
                          text/n3;q=0.4, text/html;q=0.2, */*;q=0.1";

/// Dereferences `uri` over HTTP(S), content-negotiating for an RDF
/// serialization, following redirects, and merging the resulting triples
/// into the current RDF data.
#[cfg(not(target_family = "wasm"))]
pub fn dereference(
    rudof: &mut Rudof,
    uri: &str,
    reader_mode: Option<&DataReaderMode>,
    merge: Option<bool>,
) -> Result<()> {
    // As in `load_data`: the triples are merged into (or replace) the whole graph,
    // so an open staging frame falls back to a snapshot taken before any of it.
    journal_snapshot(rudof);

    let reader_mode = reader_mode.copied().unwrap_or_default();
    let merge = merge.unwrap_or(true);

    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static(RDF_ACCEPT));
    headers.insert(USER_AGENT, HeaderValue::from_static("rudof"));

    let client = ClientBuilder::new()
        .default_headers(headers)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|error| {
            Box::new(DataError::DereferenceError {
                uri: uri.to_owned(),
                error: format!("failed to build HTTP client: {error}"),
            })
        })?;

    let response = client.get(uri).send().map_err(|error| {
        Box::new(DataError::DereferenceError {
            uri: uri.to_owned(),
            error: error.to_string(),
        })
    })?;

    let final_url = response.url().to_string();

    if !response.status().is_success() {
        return Err(Box::new(DataError::DereferenceHttpStatus {
            uri: uri.to_owned(),
            status: response.status().to_string(),
        })
        .into());
    }

    let data_format = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(DataFormat::from_mime_type)
        .unwrap_or_default();

    let body = response.text().map_err(|error| {
        Box::new(DataError::DereferenceError {
            uri: uri.to_owned(),
            error: error.to_string(),
        })
    })?;

    if !merge || rudof.data.is_none() || matches!(rudof.data, Some(ref data) if data.is_pg()) {
        let rdf_data = RdfData::new()
            .with_rdf_data_config(rudof.config.rdf_data())
            .map_err(|error| {
                Box::new(DataError::RdfDataConfig {
                    error: error.to_string(),
                })
            })?;
        rudof.data = Some(Data::RDFData(Box::new(rdf_data)));
    }

    let document_id = format!("url:{final_url}");
    let parse_error = |error: String| {
        Box::new(DataError::FailedParsingRdfData {
            source_name: final_url.clone(),
            format: data_format.to_string(),
            base: final_url.clone(),
            reader_mode: reader_mode.to_string(),
            error,
        })
    };

    // An HTML page is read as the RDF of its microdata, RDFa and JSON-LD, resolved against the page URL.
    if matches!(data_format, DataFormat::Html) {
        let base = IriS::new(&final_url).map_err(|error| {
            Box::new(DataError::DereferenceError {
                uri: uri.to_owned(),
                error: error.to_string(),
            })
        })?;
        let extraction = rudof.config.rdf_data().html_extraction();
        let rdf_data = rudof.data.as_mut().unwrap().unwrap_rdf_mut();
        return rdf_data
            .merge_document(Some(&document_id), |graph| {
                merge_html(graph, &mut body.as_bytes(), &final_url, &base, extraction)
            })
            .map_err(|error| parse_error(error.to_string()))?;
    }

    let format = data_format.try_into()?;
    rudof
        .data
        .as_mut()
        .unwrap()
        .unwrap_rdf_mut()
        .merge_document(Some(&document_id), |graph| {
            graph.merge_from_reader(
                &mut body.as_bytes(),
                &final_url,
                &format,
                Some(final_url.as_str()),
                &reader_mode.into(),
            )
        })
        .map_err(|error| parse_error(error.to_string()))?
        .map_err(|error| parse_error(error.to_string()))?;

    Ok(())
}

/// Dereferencing needs blocking HTTP requests, which are not available on wasm.
#[cfg(target_family = "wasm")]
pub fn dereference(
    _rudof: &mut Rudof,
    uri: &str,
    _reader_mode: Option<&DataReaderMode>,
    _merge: Option<bool>,
) -> Result<()> {
    Err(Box::new(DataError::DereferenceError {
        uri: uri.to_string(),
        error: "HTTP requests are not supported on wasm".to_string(),
    })
    .into())
}
