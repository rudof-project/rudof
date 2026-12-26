# emacs-rudof

An [Emacs dynamic module](https://www.gnu.org/software/emacs/manual/html_node/elisp/Dynamic-Modules.html)
exposing rudof's ShEx conformance validation to Emacs Lisp, built with the
[`emacs`](https://crates.io/crates/emacs) crate.

## Building

```shell
cargo build --release -p emacs-rudof
```

This produces `target/release/libemacs_rudof.{so,dylib,dll}` (the exact
extension depends on the platform; Emacs's `module-file-suffix` already
matches whichever one your build produces).

## Usage

The module exposes a *stateful* API: `rudof-new` creates an opaque
handle (a `user-ptr`) threaded through every other function as their first
argument, with the same `read_data`/`read_shex`/`read_shapemap`/`validate_shex`
shape as the Python bindings (`bindings/python/src/api/`). Nothing about the
loaded schema/data/ShapeMap is ever represented in Lisp -- only the handle
is, plus the final, flattened validation-result triples.

The module provides the Emacs feature `rudof-dyn`. Load it with `module-load`.
To use `(require 'rudof-dyn)` instead, copy or link the library to a folder on
`load-path` with the name `rudof-dyn` and the extension of `module-file-suffix`.

```emacs-lisp
(module-load "/path/to/target/release/libemacs_rudof.dylib")

(let ((rudof (rudof-new)))
  (rudof-read-shex
   rudof
   "PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
    <http://example.org/PersonShape> { <http://example.org/age> xsd:integer }"
   "shexc" nil)
  (rudof-read-data
   rudof "<http://example.org/alice> <http://example.org/age> 30 ." "turtle" nil)
  ;; read-shapemap must come *after* read-shex/read-data -- see below.
  (rudof-read-shapemap
   rudof "<http://example.org/alice>@<http://example.org/PersonShape>" nil nil nil)
  (rudof-validate-shex rudof))
;; => (("http://example.org/alice" "http://example.org/PersonShape" "conformant" "..."))
```

`rudof-validate-shex` returns a flat list of `(node shape status
reason)` string quadruples (one per ShapeMap association), ready for e.g.
a flymake backend to walk directly -- no JSON/text parsing needed on the
Lisp side. `status` is one of `"conformant"`/`"nonconformant"`/`"pending"`/
`"inconsistent"`; `reason` is a human-readable explanation (e.g. why a node
failed to conform), usable as a diagnostic message as-is. Every function
signals a Lisp error (using rudof's own message) on malformed input or a
validation-setup failure (bad format
name, unparsable schema/data/ShapeMap, nothing loaded yet, etc.).

Format arguments accept the same names as the `rudof` CLI (e.g.
`"turtle"`/`"ntriples"`/`"jsonld"` for RDF data, `"html"` for the microdata of an
HTML page, `"shexc"`/`"shexj"` for
ShEx schemas, `"compact"` for ShapeMaps); passing `nil` uses each one's
own default (see each function's doc comment in `src/validate.rs`).

### Convert schemas and ShapeMaps

`rudof-convert-schema` converts a schema and returns the result as a string.
Its arguments are the handle, the input, the input mode, the output mode, the
input format, the output format, a base IRI and a ShapeMap. The modes and the
formats have the same names as in `rudof convert`. The last four arguments can
be `nil`.

```emacs-lisp
;; ShEx to SHACL. The ShapeMap becomes the targets of the shapes.
(rudof-convert-schema
 (rudof-new)
 "PREFIX : <http://example.org/> :Person { :name . }"
 "shex" "shacl" "shexc" "turtle" nil ":alice@:Person")

;; DCTAP to CoShaMo, the common model of all these languages
(rudof-convert-schema (rudof-new) profile "dctap" "coshamo" nil nil nil nil)

;; The targets of SHACL shapes to a ShapeMap
(rudof-convert-schema (rudof-new) shapes "shacl" "shapemap" "turtle" nil nil nil)
```

The converted schema stays loaded in the handle, and replaces the previous one.

### Load order matters

`rudof_lib::Rudof::load_shapemap` itself requires data (and a schema) to
already be loaded, since a compact-syntax ShapeMap's node/shape selectors
are resolved against the data's/schema's currently-declared prefixes --
so **`read-shapemap` must come after both `read-shex` and `read-data`**,
not before. Once loaded, the ShapeMap no longer depends on the data
store, so re-reading data afterward (e.g. on every edit in a "data"
buffer) does not require re-reading the ShapeMap too -- only `read-data`
+ `validate-shex` need to be re-run, leaving the (typically much larger,
unchanged) schema and ShapeMap alone.

### `read-data` replaces, never accumulates

`rudof-read-data` always *replaces* whatever data was previously
loaded into the same handle -- this deliberately differs from
`rudof_lib::Rudof::load_data`'s own default of merging new data into
existing data. An editor buffer's *current* text should always become
the data exactly as written, not the previous text with the new text
silently appended underneath it on every edit.

## Testing

`cargo test -p emacs-rudof` runs the shexTest `validation/manifest.jsonld`
suite (requires the `shex_testsuite/shexTest` submodule: `git submodule
update --init shex_testsuite/shexTest`) as individually named, parallelized
tests, by default limited to a fixture subset chosen to exercise every
distinct `trait` tag in the manifest at least once -- a couple of seconds.

That subset, how many fixtures it contains, and the two commands below are
all stored in `tests/shextest_ranked_manifest.json` (a checked-in,
reviewable/diffable file, not computed at test time) -- edit its
`default_fast_tier_size` field directly to change the subset size; no code
change needed.

For the full 1153-fixture suite (expect several minutes even in
`--release`, so this isn't run by default):

```shell
RUDOF_SHEXTEST_FULL=1 cargo test -p emacs-rudof --release
```

After bumping the shexTest submodule, regenerate the ranking (preserves the
existing `default_fast_tier_size`):

```shell
RUDOF_SHEXTEST_GENERATE_RANKING=1 cargo test -p emacs-rudof --test shextest
```

## Why a dynamic module, not a C-ABI library

Plain Emacs Lisp has no built-in FFI for calling into an arbitrary C-ABI
shared library; `module-load` instead expects a library implementing
Emacs's own `emacs-module` ABI. The `emacs` crate generates that ABI glue
from ordinary `#[defun]`-annotated Rust functions, so this crate's own code
is just the validation logic itself (see `src/validate.rs`).

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.
