# RDF backends

The `--backend` flag controls where data is loaded and how it is queried. It is available on all commands that consume RDF data: `data`, `node`, `query`, `shacl`, `shacl-validate`, `shex-validate` and `validate` — and, in the form of a database engine choice, on [`rudof connect`](../cli_usage/connect.md).

## Accepted values

| Value | What it does |
|---|---|
| `memory` | Default. Parses the input(s) into an in-process `OxigraphInMemory` graph backed by `oxrdf::Graph`. |
| `qlever` | Launches a local QLever Docker container, builds an on-disk index from the input(s), and serves SPARQL via the container's HTTP endpoint. |
| `lbug` | Refers to the connected [LadybugDB](https://github.com/LadybugDB/ladybug) property graph database (see [`connect`](../cli_usage/connect.md)). Accepted here, but not yet functional — see [below](#the-lbug-backend-not-yet-implemented-for-rdf-loading). |
| `endpoint=<URL_OR_NAME>` | Queries a remote SPARQL endpoint by URL, or by the name of an endpoint registered in the TOML config. |

This is the same `--backend` flag and type used by [`rudof connect`](../cli_usage/connect.md) to pick a database engine — one flag, one type, shared across the whole CLI.

## The `memory` backend (default)

All input files are parsed eagerly into an in-process RDF graph. This is the simplest option and works with local files, remote URLs, and stdin.

```sh
rudof data simple.ttl                       # memory is the implicit default
rudof data --backend memory simple.ttl     # same, made explicit
```

## The `endpoint` backend

Routes all SPARQL queries to an external SPARQL endpoint rather than loading data locally. The endpoint can be given as:

- a full URL: `--backend endpoint=https://query.wikidata.org/sparql`
- a short name registered in the TOML config: `--backend endpoint=wikidata`

```sh
rudof query -q my.sparql --backend endpoint=wikidata
rudof node -n :a --backend endpoint=https://my.sparql.server/sparql
```

### Shortcut: `--endpoint` / `-e`

Since the endpoint backend is the most frequently used non-default option, every command that accepts `--backend` also accepts a dedicated `--endpoint <URL_OR_NAME>` (short form `-e`) flag. It is exactly equivalent to `--backend endpoint=<URL_OR_NAME>` and accepts the same URL-or-named-endpoint values:

```sh
rudof query -q my.sparql -e wikidata
rudof node -n :a --endpoint https://my.sparql.server/sparql
```

`--endpoint` and `--backend` are mutually exclusive, passing both is rejected at the command line.

Inside `rudof shell`, `endpoint <NAME>` activates a registered endpoint once for the rest of the session instead of repeating `-e` on every line (matched case-insensitively, so `wikidata`/`Wikidata`/`WikiData` are all the same endpoint), and `endpoint FILE.toml` registers a brand-new one from a local file — see [shell](../cli_usage/shell.md#registering-a-new-endpoint-from-a-file). `Wikidata`, `DBpedia` and `UniProt` are registered by default, defined in [`rudof_rdf/endpoints/`](https://github.com/rudof-project/rudof/tree/master/rudof_rdf/endpoints) — every file in that folder is registered automatically — see the [Config reference](../references/config.md#rdfendpointsname) for the `[rdf.endpoints.<name>]` shape used to register more of your own in `rudof.toml`.

### Request rate: `--min-request-interval`

To respect the usage policies of public endpoints, rudof waits a minimum interval between two requests to the same endpoint: by default 1100 ms for a remote host and none for `localhost`. The built-in public endpoints keep 1100 ms. For your own endpoint, lower the interval with `--min-request-interval <MS>`, which overrides the configured value for that run. `0` disables the wait, but a `429 Too Many Requests` response still makes rudof back off:

```sh
rudof shex-validate -s schema.shex -m shapemap.sm -e https://my.sparql.server/sparql --min-request-interval 0
```

To make the setting permanent, set `min_request_interval_ms` per endpoint or under `[rdf]` in the TOML config (see [Request rate limiting](../references/config.md#request-rate-limiting)).

`shex-validate` fetches the nodes of the shapemap ahead of validation, up to 20 per SPARQL query. `--max-nodes-per-query <N>` changes that number (`1` disables batching), and `--max-concurrent-requests <N>` lets up to `N` of these queries run at once (default 1). See [Batching and concurrent requests](../references/config.md#batching-and-concurrent-requests).

### Alternative endpoint access: `--strategy` (Wikibase instances)

`rudof shex-validate` accepts an additional `--strategy sparql|dereference` flag (default `sparql`) alongside `--endpoint`/`-e`. `dereference` answers every lookup by fetching the node's own IRI directly over HTTP — `GET`, `Accept: text/turtle`, following redirects — instead of issuing a SPARQL query. This works because Wikibase instances (Wikidata, [MaRDI](https://portal.mardi4nfdi.de/), …) publish every entity as Linked Data: `http://www.wikidata.org/entity/Q80` is itself dereferenceable, and the response for a single entity already includes its full statement/qualifier/reference structure — the same data a handful of SPARQL round-trips would otherwise take separate requests to assemble.

```sh
rudof shex-validate -s es:E371 -n wd:Q80 -e wikidata                        # SPARQL (default)
rudof shex-validate -s es:E371 -n wd:Q80 -e wikidata --strategy dereference # HTTP dereferencing
```

Trade-offs to keep in mind:

- **Faster and gentler on the SPARQL query service** for validation-shaped access patterns (each node dereferenced costs one request, typically served from the wiki's own cache rather than the separately-throttled SPARQL backend), but only sees a referenced entity's *label*, not its own properties, until that entity is itself dereferenced — so validating a well-connected node can still mean fetching many entities, just via plain HTTP instead of SPARQL.
- **No inverse (`^predicate`) support beyond what's already been fetched.** Dereferencing a node only ever returns its *outgoing* triples; there is no index to ask "what points at this node". Inverse-shape and closed-shape (`EXTRA`) constraints only see links from entities already dereferenced earlier in the same run, so results can be incomplete for those specifically — `sparql` remains the accurate choice for schemas that rely on them.
- **No raw SPARQL under this strategy** — a SPARQL-based node selector, or the `query`/`sparql`/`node` commands' own SPARQL paths, error clearly rather than silently falling back to the endpoint's query service.

## The `lbug` backend (not yet implemented for RDF loading)

`rudof` can already derive a property graph from RDF and copy data *into* a LadybugDB database (`rudof connect`/[`load`](../cli_usage/load.md)/[`ddl`](../cli_usage/ddl.md)), but it cannot yet read a property graph back *out* as RDF triples. So while `--backend lbug` is accepted on every RDF-loading command for consistency with the rest of the CLI, using it there fails with a clear error rather than doing nothing silently:

```sh
$ rudof data --backend lbug
Error: Data error: Data source specification error: the 'lbug' backend cannot supply RDF data yet: ...
```

Closing this gap — reading a LadybugDB graph back out as RDF so it can be validated with SHACL like any other backend — is planned future work. Until then, work with LadybugDB directly through [`rudof connect`](../cli_usage/connect.md), [`load`](../cli_usage/load.md), and `query --dialect cypher` (see the [full workflow example](../cli_usage/connect.md#full-workflow)).

## The `qlever` backend

The `qlever` backend routes data loading through a locally-launched QLever Docker container. QLever builds a compact on-disk index once and then answers SPARQL queries against it, so memory usage on subsequent runs is bounded by QLever's server cache rather than the dataset size. It is well-suited for large, read-heavy workloads.

### Requirements

- `rudof` must be built with the `qlever` feature:

  ```sh
  cargo install rudof_cli --features qlever
  ```

- A running Docker daemon. The first run will pull the `adfreiburg/qlever` image (~1 GB).
- Every input must be a file-system path (remote URLs and stdin are not supported for this backend).
- *(Optional, only if you pass compressed dumps)* A decompressor binary on `$PATH` for each compression family you intend to use:
  - **bzip2 (`.bz2`)**: install `lbzip2` (parallel, recommended) or fall back to `bzip2` (single-threaded).
  - **xz (`.xz`)**: `xz`.
  - **gzip (`.gz`)**: install `pigz` (parallel, recommended) or fall back to `gzip` (single-threaded).

### How it works

A QLever run has two phases. It builds the index once, and serves it on each run.

1. rudof selects the index folder: `[rdf.qlever].index_dir` from the configuration, or a folder in the platform cache (typically `~/.cache/rudof/qlever/<fingerprint>/`). The fingerprint comes from the path, format, graph IRI and compression of each input, so different inputs use different folders.
2. If the index already exists, rudof skips the build.
3. rudof connects to Docker and pulls the `adfreiburg/qlever` image if necessary (about 1 GB on the first run).
4. A one-shot container builds the index:
   - Turtle, N-Triples and N-Quads files are mounted read-only into the container. rudof does not copy or parse them.
   - Compressed files (`.nt.bz2`, `.ttl.xz` and so on) are decompressed on the host and streamed to the container. See [Streaming compressed dumps](#streaming-compressed-dumps).
   - Other formats (RDF/XML, JSON-LD, TriG, N3) are converted first: TriG and JSON-LD to N-Quads, RDF/XML and N3 to N-Triples.
5. A long-running container serves the index on a host port (ephemeral, or `host_port` from the configuration). rudof waits until the SPARQL endpoint answers.
6. All rudof operations then use SPARQL over HTTP against the container.

The index stays on disk between runs, so the next run with the same inputs starts at step 5. To delete the index at shutdown when the current run created it, set `auto_delete_if_created = true` in `[rdf.qlever]`.

### Streaming compressed dumps

The QLever backend can ingest compressed RDF dumps **without ever materialising the decompressed form on disk**.

When you pass a compressed file, `rudof`:

1. Probes `$PATH` for a decompressor for that family (preferring parallel implementations).
2. Spawns it on the host with the compressed file as input.
3. Pipes its stdout straight into the QLever container's stdin, where `IndexBuilderMain` reads it via `-f -`.

Nothing decompressed ever touches disk; the decompressor uses host CPU cores (not the container's), so multi-threaded `lbzip2` / `pigz`-style binaries get full benefit of your machine.

**Supported compression families** and the decompressors `rudof` looks for, in priority order:

| Extension | Tries (parallel first)           | Fallback (single-threaded) |
|-----------|----------------------------------|----------------------------|
| `.bz2`    | `lbzip2 -dc`, `lbzcat -dc`       | `bzip2 -dc`                |
| `.xz`     | `xz -dc -T0`, `xzcat -T0`        | *(same; `-T0` is harmless when the file isn't parallelisable)* |
| `.gz`     | `pigz -dc`                       | `gzip -dc`, `zcat`         |

**Accepted inner formats** are the QLever-native ones — `.nt`, `.ttl`, `.nq` — so the file must look like `dump.nt.bz2`, `data.ttl.xz`, etc. Non-native compressed inputs (e.g. `dump.jsonld.bz2`) are rejected with a clear error; decompress or pre-convert them to a native format first.

**Usage** is identical to the uncompressed flow, `rudof` notices the suffix automatically:

```sh
rudof data latest-truthy.nt.bz2 --backend qlever
rudof query -q my.sparql data.nt.xz --backend qlever
```

On startup, `rudof` logs which decompressor it picked:

```
streaming compressed input (bz2) via /usr/bin/lbzip2 (parallel)
```

**Limitations of the compressed-dump path:**

- **At most one compressed input per index build.** You can mix one compressed file with any number of uncompressed files in the same invocation, but two compressed inputs in the same build are rejected (the index builder reads at most one stream via stdin).
- **Native inner format only.** As above: `.jsonld.bz2`, `.trig.xz`, etc. are rejected.
- **Decompressor must be on `$PATH`.** If no decompressor for the input's family is found, `rudof` errors with the list of binaries it tried so you know what to install.

### Configuring the QLever backend

QLever-specific settings live in a `[rdf.qlever]` section of the TOML config file passed via `--config-file`:

```toml
[rdf.qlever]
# Docker image. Defaults: adfreiburg/qlever : commit-a307781.
image_name = "adfreiburg/qlever"
image_tag  = "commit-a307781"

# Where on the host the index lives. If unset, defaults to <XDG_CACHE_HOME>/rudof/qlever/<input-fingerprint>.
# index_dir = "/var/lib/rudof/qlever"

# Index base name (the -i argument to QLever).
index_name = "default"

# Wipe the index on Drop if this run created it. Default: false.
auto_delete_if_created = false

# Pin the host port. If unset, Docker picks an ephemeral one.
# host_port = 7001

# Container-side port the QLever server binds to.
container_port = 7001

# QLever server flags (see IndexBuilderMain -h / ServerMain -h).
memory_max_size           = "5G"  # -m
cache_max_size            = "2G"  # -c
cache_max_size_single_entry = "1G" # -e
# stxxl_memory            = "2G"  # -m on the index builder
# parser_buffer_size      = "10M"
# access_token            = "…"   # -a (for SPARQL UPDATE)
# num_simultaneous_queries = 4    # -j
# default_query_timeout   = "30s" # -s
# no_patterns             = false # -P
# no_pattern_trick        = false # -T
# text                    = false # -t
# only_pso_and_pos_permutations = false # -o
# throw_on_unbound_variables    = false

# Run the container as the host UID/GID so index files end up owned by you
# (Linux only). Default: true.
run_as_host_user = true

# Seconds to wait for the server to answer a SPARQL probe before giving up.
server_readiness_timeout_secs = 60
```

All `[rdf.qlever]` fields are optional (an empty `[rdf.qlever]` section is enough to start QLever with sensible defaults).

> [!NOTE]
> The `[rdf.qlever]` section in the config is only recognised when `rudof` is built with the `qlever` feature.

### Limitations

- **Read-only:** `add_triple`, `remove_triple`, `add_triples`, `remove_triples` and `add_bnode` return errors, and so does opening a staging frame over the loaded data (`begin_staging`/`staging`), which needs a graph it can change.
- **File paths only:** remote URLs and stdin are not accepted as inputs; mixed input sets produce an error.
- **`--data-format pg` is rejected:** the property-graph format is incompatible with QLever's indexer.
- **Strict Turtle syntax:** QLever's index builder rejects SPARQL-style prefix declarations (`prefix : <…>` without `@` and without a trailing `.`) even though oxigraph accepts them. Use Turtle-conformant `@prefix : <…> .` declarations (or run files through a normalizer) before passing them to `--backend qlever`.
