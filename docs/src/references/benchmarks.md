# Benchmarks

## SHACL validation

These figures compare the SHACL validation time of rudof with other SHACL libraries, for a conforming and a non-conforming RDF graph. The last two figures use the Python bindings.

The [`benchmarks`](https://github.com/rudof-project/rudof/tree/master/benchmarks) folder of the repository has the ShEx benchmarks, which you can run locally.

<figure>
    <img
        src="../assets/img/conformant.svg"
        alt="Conforming RDF graph against a SHACL shape"
    />
    <figcaption>
    Conforming RDF graph against a SHACL shape
    </figcaption>
</figure>

<figure>
    <img
        src="../assets/img/non-conformant.svg"
        alt="Non-conforming RDF graph against a SHACL shape"
    />
    <figcaption>
    Non-conforming RDF graph against a SHACL shape
    </figcaption>
</figure>

<figure>
    <img
        src="../assets/img/py-conformant.svg"
        alt="Conforming RDF graph against a SHACL shape, Python-bindings"
    />
    <figcaption>
    Conforming RDF graph against a SHACL shape, Python bindings
    </figcaption>
</figure>

<figure>
    <img
        src="../assets/img/py-non-conformant.svg"
        alt="Non-conforming RDF graph against a SHACL shape, Python-bindings"
    />
    <figcaption>
    Non-conforming RDF graph against a SHACL shape, Python bindings
    </figcaption>
</figure>
