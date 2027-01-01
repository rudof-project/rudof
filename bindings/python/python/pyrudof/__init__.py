"""Semantic-less tool for the Semantic Web.

``pyrudof`` wraps `rudof <https://github.com/rudof-project/rudof>`_.

The entry point is :class:`Rudof`, a **stateful session**. Data, schemas and results stay
loaded across calls until a ``reset_*`` method clears them, which is what lets a pipeline
read once and then validate, query and serialize against the same graph.
"""

from importlib.metadata import PackageNotFoundError, version as _version

from ._pyrudof import (
    # --- exceptions ---
    PredicateNodes,
    RudofError,
    ComparisonError,
    ConfigError,
    ConversionError,
    DCTapError,
    DataError,
    GenerateError,
    InputError,
    InternalError,
    IriError,
    MapStateError,
    MaterializeError,
    NodeInspectionError,
    PgDbError,
    PgSchemaError,
    PrefixesError,
    QueryError,
    RdfConfigError,
    RulesError,
    ServiceError,
    ShExError,
    ShaclError,
    ShapeMapError,
    UnsupportedOperationError,
    ValidationError,
    # --- session ---
    Rudof,
    RudofConfig,
    Staging,
    # --- results ---
    ShExValidationReport,
    ShExValidationEntry,
    ShExValidationEntryIterator,
    ShaclValidationReport,
    ShaclValidationEntry,
    ShaclValidationEntryIterator,
    PgSchemaValidationReport,
    PgSchemaValidationEntry,
    PgSchemaValidationEntryIterator,
    QueryResults,
    QueryRowIterator,
    NeighborArc,
    NeighborArcIterator,
    ArcDirection,
    Triple,
    TripleIterator,
    # --- formats: data ---
    RDFFormat,
    ResultDataFormat,
    ReaderMode,
    GraphDiff,
    GraphRelation,
    HtmlExtraction,
    SubgraphMode,
    # --- formats: shex ---
    ShExFormat,
    ResultShexValidationFormat,
    ShexValidationSortMode,
    # --- formats: shacl ---
    ShaclFormat,
    ShaclValidationMode,
    ShaclFetchStrategy,
    ShaclValidationSortMode,
    ResultShaclValidationFormat,
    ShapesGraphSource,
    # --- formats: shapemap ---
    ShapeMapFormat,
    # --- formats: dctap ---
    DCTapFormat,
    ResultDCTapFormat,
    # --- formats: property graph ---
    PgSchemaFormat,
    ResultPgSchemaValidationFormat,
    DbEngine,
    DdlDialect,
    # --- formats: query ---
    QueryType,
    QueryResultFormat,
    # --- formats: conversion ---
    ConversionMode,
    ResultConversionMode,
    ConversionFormat,
    ResultConversionFormat,
    # --- formats: diagrams ---
    VizEngine,
    # --- formats: service and rdf-config ---
    ServiceDescriptionFormat,
    RdfConfigFormat,
    ResultRdfConfigFormat,
    RulesFormat,
    InferenceStrategy,
    # --- generation ---
    DataGenerator,
    GeneratorConfig,
    SchemaFormat,
    OutputFormat,
    CardinalityStrategy,
    EntityDistribution,
    DataQuality,
)

try:
    __version__ = _version("pyrudof")
except PackageNotFoundError:  # pragma: no cover
    __version__ = "0.0.0+unknown"

__all__ = [
    # Errors.
    "PredicateNodes",
    "RudofError",
    "ComparisonError",
    "ConfigError",
    "ConversionError",
    "DCTapError",
    "DataError",
    "GenerateError",
    "InputError",
    "InternalError",
    "IriError",
    "MapStateError",
    "MaterializeError",
    "NodeInspectionError",
    "PgDbError",
    "PgSchemaError",
    "PrefixesError",
    "QueryError",
    "RdfConfigError",
    "RulesError",
    "ServiceError",
    "ShExError",
    "ShaclError",
    "ShapeMapError",
    "UnsupportedOperationError",
    "ValidationError",
    # Session.
    "Rudof",
    "RudofConfig",
    "Staging",
    # Results.
    "ShExValidationReport",
    "ShExValidationEntry",
    "ShExValidationEntryIterator",
    "ShaclValidationReport",
    "ShaclValidationEntry",
    "ShaclValidationEntryIterator",
    "PgSchemaValidationReport",
    "PgSchemaValidationEntry",
    "PgSchemaValidationEntryIterator",
    "QueryResults",
    "QueryRowIterator",
    "NeighborArc",
    "NeighborArcIterator",
    "ArcDirection",
    "Triple",
    "TripleIterator",
    # Formats: data.
    "RDFFormat",
    "ResultDataFormat",
    "ReaderMode",
    "GraphDiff",
    "GraphRelation",
    "HtmlExtraction",
    "SubgraphMode",
    # Formats: shex.
    "ShExFormat",
    "ResultShexValidationFormat",
    "ShexValidationSortMode",
    # Formats: shacl.
    "ShaclFormat",
    "ShaclValidationMode",
    "ShaclFetchStrategy",
    "ShaclValidationSortMode",
    "ResultShaclValidationFormat",
    "ShapesGraphSource",
    # Formats: shapemap.
    "ShapeMapFormat",
    # Formats: dctap.
    "DCTapFormat",
    "ResultDCTapFormat",
    # Formats: property graph.
    "PgSchemaFormat",
    "ResultPgSchemaValidationFormat",
    "DbEngine",
    "DdlDialect",
    # Formats: query.
    "QueryType",
    "QueryResultFormat",
    # Formats: conversion.
    "ConversionMode",
    "ResultConversionMode",
    "ConversionFormat",
    "ResultConversionFormat",
    # Formats: diagrams.
    "VizEngine",
    # Formats: service and rdf-config.
    "ServiceDescriptionFormat",
    "RdfConfigFormat",
    "ResultRdfConfigFormat",
    "RulesFormat",
    "InferenceStrategy",
    # Generation.
    "DataGenerator",
    "GeneratorConfig",
    "SchemaFormat",
    "OutputFormat",
    "CardinalityStrategy",
    "EntityDistribution",
    "DataQuality",
]
