use crate::rdf_core::vocabs::RdfVocabulary;
use crate::vocab_term;

/// SHACL vocabulary terms
pub struct ShaclVocab;

impl RdfVocabulary for ShaclVocab {
    const BASE: &'static str = "http://www.w3.org/ns/shacl#";
}

// Base
vocab_term!(ShaclVocab, SH, "");

// Value type
vocab_term!(ShaclVocab, SH_NODE_KIND, "nodeKind");
vocab_term!(ShaclVocab, SH_CLASS, "class");
vocab_term!(ShaclVocab, SH_DATATYPE, "datatype");

// Node kind
vocab_term!(ShaclVocab, SH_BLANK_NODE, "BlankNode");
vocab_term!(ShaclVocab, SH_IRI, "IRI");
vocab_term!(ShaclVocab, SH_BLANK_NODE_OR_IRI, "BlankNodeOrIRI");
vocab_term!(ShaclVocab, SH_BLANK_NODE_OR_LITERAL, "BlankNodeOrLiteral");
vocab_term!(ShaclVocab, SH_LITERAL, "Literal");
vocab_term!(ShaclVocab, SH_IRI_OR_LITERAL, "IRIOrLiteral");
vocab_term!(ShaclVocab, SH_TRIPLE_TERM, "TripleTerm"); // SHACL 1.2

// Severity
vocab_term!(ShaclVocab, SH_INFO, "Info");
vocab_term!(ShaclVocab, SH_WARNING, "Warning");
vocab_term!(ShaclVocab, SH_VIOLATION, "Violation");
vocab_term!(ShaclVocab, SH_DEBUG, "Debug"); // SHACL 1.2
vocab_term!(ShaclVocab, SH_TRACE, "Trace"); // SHACL 1.2

// Shape Type
vocab_term!(ShaclVocab, SH_SCHEMA, "Schema");
vocab_term!(ShaclVocab, SH_SHAPE, "Shape");
vocab_term!(ShaclVocab, SH_NODE_SHAPE, "NodeShape");
vocab_term!(ShaclVocab, SH_PROPERTY_SHAPE, "PropertyShape");
vocab_term!(ShaclVocab, SH_SHAPE_CLASS, "ShapeClass"); // SHACL 1.2

// Validation
vocab_term!(ShaclVocab, SH_VALIDATION_REPORT, "ValidationReport");
vocab_term!(ShaclVocab, SH_VALIDATION_RESULT, "ValidationResult");
vocab_term!(ShaclVocab, SH_CONFORMS, "conforms");
vocab_term!(ShaclVocab, SH_DEACTIVATED, "deactivated");
vocab_term!(ShaclVocab, SH_DETAIL, "detail");
vocab_term!(ShaclVocab, SH_FOCUS_NODE, "focusNode");
vocab_term!(ShaclVocab, SH_MESSAGE, "message");
vocab_term!(ShaclVocab, SH_RESULT, "result");
vocab_term!(ShaclVocab, SH_RESULT_PATH, "resultPath");
vocab_term!(ShaclVocab, SH_RESULT_SEVERITY, "resultSeverity");
vocab_term!(ShaclVocab, SH_RESULT_MESSAGE, "resultMessage");
vocab_term!(ShaclVocab, SH_SHAPES_GRAPH, "shapesGraph");
vocab_term!(ShaclVocab, SH_SEVERITY, "severity");
vocab_term!(ShaclVocab, SH_SOURCE_SHAPE, "sourceShape");
vocab_term!(ShaclVocab, SH_VALUE, "value");

// Logical constratints
vocab_term!(ShaclVocab, SH_AND, "and");
vocab_term!(ShaclVocab, SH_NOT, "not");
vocab_term!(ShaclVocab, SH_OR, "or");
vocab_term!(ShaclVocab, SH_XONE, "xone");

// Property pair
vocab_term!(ShaclVocab, SH_DISJOINT, "disjoint");
vocab_term!(ShaclVocab, SH_EQUALS, "equals");
vocab_term!(ShaclVocab, SH_LESS_THAN, "lessThan");
vocab_term!(ShaclVocab, SH_LESS_THAN_OR_EQUALS, "lessThanOrEquals");
vocab_term!(ShaclVocab, SH_SUBSET_OF, "subsetOf");

// Non validating
vocab_term!(ShaclVocab, SH_DESCRIPTION, "description");
vocab_term!(ShaclVocab, SH_NAME, "name");
vocab_term!(ShaclVocab, SH_ORDER, "order");
vocab_term!(ShaclVocab, SH_GROUP, "group");

// Other
vocab_term!(ShaclVocab, SH_CLOSED, "closed");
vocab_term!(ShaclVocab, SH_CONDITION, "condition");
vocab_term!(ShaclVocab, SH_BY_TYPES, "ByTypes");
vocab_term!(ShaclVocab, SH_ENTAILMENT, "entailment");
vocab_term!(ShaclVocab, SH_HAS_VALUE, "hasValue");
vocab_term!(ShaclVocab, SH_IGNORED_PROPERTIES, "ignoredProperties");
vocab_term!(ShaclVocab, SH_IN, "in");
vocab_term!(ShaclVocab, SH_TEXT, "text");

// String based
vocab_term!(ShaclVocab, SH_PATTERN, "pattern");
vocab_term!(ShaclVocab, SH_FLAGS, "flags");
vocab_term!(ShaclVocab, SH_LANGUAGE_IN, "languageIn");
vocab_term!(ShaclVocab, SH_MIN_LENGTH, "minLength");
vocab_term!(ShaclVocab, SH_MAX_LENGTH, "maxLength");
vocab_term!(ShaclVocab, SH_UNIQUE_LANG, "uniqueLang");
vocab_term!(ShaclVocab, SH_SINGLE_LINE, "singleLine");
vocab_term!(ShaclVocab, SH_MIN_LIST_LENGTH, "minListLength");
vocab_term!(ShaclVocab, SH_MAX_LIST_LENGTH, "maxListLength");
vocab_term!(ShaclVocab, SH_UNIQUE_MEMBERS, "uniqueMembers");
vocab_term!(ShaclVocab, SH_MEMBER_SHAPE, "memberShape");
vocab_term!(ShaclVocab, SH_SOME_VALUE, "someValue");
vocab_term!(ShaclVocab, SH_ROOT_CLASS, "rootClass");
vocab_term!(ShaclVocab, SH_UNIQUE_VALUES_FOR, "uniqueValuesFor");

// Cardinality
vocab_term!(ShaclVocab, SH_MIN_COUNT, "minCount");
vocab_term!(ShaclVocab, SH_MAX_COUNT, "maxCount");

// Value range
vocab_term!(ShaclVocab, SH_MIN_INCLUSIVE, "minInclusive");
vocab_term!(ShaclVocab, SH_MIN_EXCLUSIVE, "minExclusive");
vocab_term!(ShaclVocab, SH_MAX_INCLUSIVE, "maxInclusive");
vocab_term!(ShaclVocab, SH_MAX_EXCLUSIVE, "maxExclusive");

// Shape based
vocab_term!(ShaclVocab, SH_NODE, "node");
vocab_term!(ShaclVocab, SH_PROPERTY, "property");
vocab_term!(ShaclVocab, SH_QUALIFIED_MIN_COUNT, "qualifiedMinCount");
vocab_term!(ShaclVocab, SH_QUALIFIED_MAX_COUNT, "qualifiedMaxCount");
vocab_term!(ShaclVocab, SH_QUALIFIED_VALUE_SHAPE, "qualifiedValueShape");
vocab_term!(ShaclVocab, SH_PATH, "path");
vocab_term!(
    ShaclVocab,
    SH_QUALIFIED_VALUE_SHAPES_DISJOINT,
    "qualifiedValueShapesDisjoint"
);
vocab_term!(ShaclVocab, SH_REIFICATION_REQUIRED, "reificationRequired"); // SHACL 1.2
vocab_term!(ShaclVocab, SH_REIFIER_SHAPE, "reifierShape"); // SHACL 1.2
vocab_term!(ShaclVocab, SH_NODE_BY_EXPRESSION, "nodeByExpression"); // SHACL 1.2

// Node expression based
vocab_term!(ShaclVocab, SH_EXPRESSION, "expression"); // SHACL 1.2

// Value nodes of property shapes, from node expressions
vocab_term!(ShaclVocab, SH_DEFAULT_VALUE, "defaultValue"); // SHACL 1.2
vocab_term!(ShaclVocab, SH_VALUES, "values"); // SHACL 1.2

// Targets
vocab_term!(ShaclVocab, SH_TARGET_NODE, "targetNode");
vocab_term!(ShaclVocab, SH_TARGET_CLASS, "targetClass");
vocab_term!(ShaclVocab, SH_TARGET_SUBJECTS_OF, "targetSubjectsOf");
vocab_term!(ShaclVocab, SH_TARGET_OBJECTS_OF, "targetObjectsOf");
vocab_term!(ShaclVocab, SH_TARGET_WHERE, "targetWhere");
vocab_term!(ShaclVocab, SH_EXPLICIT_SHAPE, "shape"); // SHACL 1.2, SH_SHAPE is the class sh:Shape

// SPARQL
vocab_term!(ShaclVocab, SH_SOURCE_CONSTRAINT, "sourceConstraint");
vocab_term!(ShaclVocab, SH_SPARQL, "sparql");
vocab_term!(ShaclVocab, SH_SELECT, "select");
vocab_term!(ShaclVocab, SH_SPARQL_EXPR, "sparqlExpr"); // SHACL 1.2 SPARQL
vocab_term!(ShaclVocab, SH_PREFIXES, "prefixes");
vocab_term!(ShaclVocab, SH_PREFIX, "prefix");
vocab_term!(ShaclVocab, SH_DECLARE, "declare");
vocab_term!(ShaclVocab, SH_NAMESPACE, "namespace");
vocab_term!(ShaclVocab, SH_SPARQL_CONSTRAINT, "SPARQLConstraint");
vocab_term!(ShaclVocab, SH_PARAMETER, "parameter");
vocab_term!(ShaclVocab, SH_VALIDATOR, "validator");
vocab_term!(ShaclVocab, SH_NODE_VALIDATOR, "nodeValidator");
vocab_term!(ShaclVocab, SH_PROPERTY_VALIDATOR, "propertyValidator");
vocab_term!(ShaclVocab, SH_ASK, "ask");
vocab_term!(ShaclVocab, SH_OPTIONAL, "optional");
vocab_term!(ShaclVocab, SH_KEY_PARAMETER, "keyParameter"); // SHACL 1.2
vocab_term!(ShaclVocab, SH_BODY_EXPRESSION, "bodyExpression"); // SHACL 1.2
vocab_term!(ShaclVocab, SH_LIST_PARAMETER_EXPRESSION, "ListParameterExpression"); // SHACL 1.2
vocab_term!(ShaclVocab, SH_NAMED_PARAMETER_EXPRESSION, "NamedParameterExpression"); // SHACL 1.2
vocab_term!(
    ShaclVocab,
    SH_LIST_PARAMETER_EXPRESSION_FUNCTION,
    "ListParameterExpressionFunction"
); // SHACL 1.2
vocab_term!(
    ShaclVocab,
    SH_NAMED_PARAMETER_EXPRESSION_FUNCTION,
    "NamedParameterExpressionFunction"
); // SHACL 1.2
vocab_term!(ShaclVocab, SH_SPARQL_ASK_VALIDATOR, "SPARQLAskValidator");
vocab_term!(ShaclVocab, SH_SPARQL_SELECT_VALIDATOR, "SPARQLSelectValidator");
vocab_term!(ShaclVocab, SH_LABEL_TEMPLATE, "labelTemplate");

// SHACL Paths
vocab_term!(ShaclVocab, SH_ALTERNATIVE_PATH, "alternativePath");
vocab_term!(ShaclVocab, SH_ZERO_OR_ONE_PATH, "zeroOrOnePath");
vocab_term!(ShaclVocab, SH_ZERO_OR_MORE_PATH, "zeroOrMorePath");
vocab_term!(ShaclVocab, SH_ONE_OR_MORE_PATH, "oneOrMorePath");
vocab_term!(ShaclVocab, SH_INVERSE_PATH, "inversePath");

// Constraint Components
vocab_term!(ShaclVocab, SH_CONSTRAINT_COMPONENT, "ConstraintComponent");

vocab_term!(
    ShaclVocab,
    SH_NODE_KIND_CONSTRAINT_COMPONENT,
    "NodeKindConstraintComponent"
);
vocab_term!(ShaclVocab, SH_CLASS_CONSTRAINT_COMPONENT, "ClassConstraintComponent");
vocab_term!(
    ShaclVocab,
    SH_DATATYPE_CONSTRAINT_COMPONENT,
    "DatatypeConstraintComponent"
);

vocab_term!(
    ShaclVocab,
    SH_DEACTIVATED_CONSTRAINT_COMPONENT,
    "DeactivatedConstraintComponent"
);

vocab_term!(ShaclVocab, SH_AND_CONSTRAINT_COMPONENT, "AndConstraintComponent");
vocab_term!(ShaclVocab, SH_NOT_CONSTRAINT_COMPONENT, "NotConstraintComponent");
vocab_term!(ShaclVocab, SH_OR_CONSTRAINT_COMPONENT, "OrConstraintComponent");
vocab_term!(ShaclVocab, SH_XONE_CONSTRAINT_COMPONENT, "XoneConstraintComponent");

vocab_term!(
    ShaclVocab,
    SH_DISJOINT_CONSTRAINT_COMPONENT,
    "DisjointConstraintComponent"
);
vocab_term!(ShaclVocab, SH_EQUALS_CONSTRAINT_COMPONENT, "EqualsConstraintComponent");
vocab_term!(
    ShaclVocab,
    SH_LESS_THAN_CONSTRAINT_COMPONENT,
    "LessThanConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_LESS_THAN_OR_EQUALS_CONSTRAINT_COMPONENT,
    "LessThanOrEqualsConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_SUBSET_OF_CONSTRAINT_COMPONENT,
    "SubsetOfConstraintComponent"
);

vocab_term!(ShaclVocab, SH_CLOSED_CONSTRAINT_COMPONENT, "ClosedConstraintComponent");
vocab_term!(
    ShaclVocab,
    SH_HAS_VALUE_CONSTRAINT_COMPONENT,
    "HasValueConstraintComponent"
);
vocab_term!(ShaclVocab, SH_IN_CONSTRAINT_COMPONENT, "InConstraintComponent");

vocab_term!(
    ShaclVocab,
    SH_PATTERN_CONSTRAINT_COMPONENT,
    "PatternConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_LANGUAGE_IN_CONSTRAINT_COMPONENT,
    "LanguageInConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MIN_LENGTH_CONSTRAINT_COMPONENT,
    "MinLengthConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MAX_LENGTH_CONSTRAINT_COMPONENT,
    "MaxLengthConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_UNIQUE_LANG_CONSTRAINT_COMPONENT,
    "UniqueLangConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_SINGLE_LINE_CONSTRAINT_COMPONENT,
    "SingleLineConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MIN_LIST_LENGTH_CONSTRAINT_COMPONENT,
    "MinListLengthConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MAX_LIST_LENGTH_CONSTRAINT_COMPONENT,
    "MaxListLengthConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_UNIQUE_MEMBERS_CONSTRAINT_COMPONENT,
    "UniqueMembersConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MEMBER_SHAPE_CONSTRAINT_COMPONENT,
    "MemberShapeConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_SOME_VALUE_CONSTRAINT_COMPONENT,
    "SomeValueConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_ROOT_CLASS_CONSTRAINT_COMPONENT,
    "RootClassConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_UNIQUE_VALUES_FOR_CONSTRAINT_COMPONENT,
    "UniqueValuesForConstraintComponent"
);

vocab_term!(
    ShaclVocab,
    SH_MIN_COUNT_CONSTRAINT_COMPONENT,
    "MinCountConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MAX_COUNT_CONSTRAINT_COMPONENT,
    "MaxCountConstraintComponent"
);

vocab_term!(
    ShaclVocab,
    SH_MIN_INCLUSIVE_CONSTRAINT_COMPONENT,
    "MinInclusiveConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MIN_EXCLUSIVE_CONSTRAINT_COMPONENT,
    "MinExclusiveConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MAX_INCLUSIVE_CONSTRAINT_COMPONENT,
    "MaxInclusiveConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_MAX_EXCLUSIVE_CONSTRAINT_COMPONENT,
    "MaxExclusiveConstraintComponent"
);

vocab_term!(ShaclVocab, SH_NODE_CONSTRAINT_COMPONENT, "NodeConstraintComponent");
vocab_term!(
    ShaclVocab,
    SH_QUALIFIED_VALUE_SHAPE_CONSTRAINT_COMPONENT,
    "QualifiedValueShapeConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_QUALIFIED_MIN_COUNT_CONSTRAINT_COMPONENT,
    "QualifiedMinCountConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_QUALIFIED_MAX_COUNT_CONSTRAINT_COMPONENT,
    "QualifiedMaxCountConstraintComponent"
);
vocab_term!(
    ShaclVocab,
    SH_REIFIER_SHAPE_CONSTRAINT_COMPONENT,
    "ReifierShapeConstraintComponent"
); // SHACL 1.2
vocab_term!(
    ShaclVocab,
    SH_NODE_BY_EXPRESSION_CONSTRAINT_COMPONENT,
    "NodeByExpressionConstraintComponent"
); // SHACL 1.2
vocab_term!(
    ShaclVocab,
    SH_EXPRESSION_CONSTRAINT_COMPONENT,
    "ExpressionConstraintComponent"
); // SHACL 1.2

vocab_term!(ShaclVocab, SH_SOURCE_CONSTRAINT_COMPONENT, "sourceConstraintComponent");

vocab_term!(ShaclVocab, SH_SPARQL_CONSTRAINT_COMPONENT, "SPARQLConstraintComponent");
