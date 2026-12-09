# rudof_mcp

[![crates.io](https://img.shields.io/crates/v/rudof_mcp.svg)](https://crates.io/crates/rudof_mcp)
[![docs.rs](https://img.shields.io/docsrs/rudof_mcp)](https://docs.rs/rudof_mcp)

A [Model Context Protocol](https://modelcontextprotocol.io/) (MCP) server for rudof. An MCP client can use it to load RDF data and query it with SPARQL. The client can also validate the data with ShEx or SHACL, inspect nodes, and export the graph to other formats or to a diagram. The server uses [`rudof_lib`](https://crates.io/crates/rudof_lib) and the [`rmcp`](https://crates.io/crates/rmcp) SDK.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

Most users run the server through the `rudof` command line tool:

```sh
cargo install rudof_cli
```

To embed the server in your own program, add the crate:

```sh
cargo add rudof_mcp
```

The crate does not build for WebAssembly.

## Usage

Start the server with the `rudof mcp` command:

```sh
rudof mcp                                    # stdio, the default
rudof mcp --transport streamable-http        # HTTP on 127.0.0.1:8000/rudof
```

A client that starts the server as a subprocess needs the command. The image export tools also need the path to `plantuml.jar`:

```json
{
  "mcpServers": {
    "rudof": {
      "command": "/path/to/rudof",
      "args": ["mcp"],
      "env": { "PLANTUML": "/path/to/plantuml.jar" },
      "enabled": true
    }
  }
}
```

The [mcp page](https://rudof-project.github.io/rudof/cli_usage/mcp.html) of the user manual describes the transports, the options, the security configuration, and the tools, prompts and resources of the server.

### Embed the server

```rust
use rudof_mcp::server::{run_mcp, McpConfig};

run_mcp(McpConfig::default())?; // stdio
```

```rust
use rudof_mcp::server::{run_mcp, McpConfig, TransportType};

let config = McpConfig {
    transport: TransportType::StreamableHTTP,
    bind_address: "0.0.0.0".to_string(),
    port: 9000,
    route_path: "/mcp".to_string(),
    allowed_origins: vec!["https://app.example.com:443".to_string()],
    // A wildcard bind accepts only loopback `Host` headers until you name the host here
    allowed_hosts: vec!["rdf.example.com".to_string()],
};

run_mcp(config)?;
```

`run_mcp` creates its own Tokio runtime. Inside an existing runtime, use `run_mcp_async(config).await` with the same configuration.

## Documentation

See the [API reference](https://docs.rs/rudof_mcp) for all public types and functions.

## Internals

### server module

This module starts the server. It does not know what the server offers.

| File | Content |
| --- | --- |
| `server_impl.rs` | `McpConfig` (transport, bind address, port, route, allowed origins and hosts) and its defaults. `run_mcp` and `run_mcp_async` select the transport. |
| `transport.rs` | `TransportType`: `Stdio` or `StreamableHTTP`. |
| `stdio_server.rs` | Serves one `RudofMcpService` over stdio. Only MCP messages go to stdout, so all diagnostics go through `tracing` to stderr. |
| `streamable_http/http_server.rs` | Mounts the `rmcp` `StreamableHttpService` on an `axum` route, with one service per session. |

The HTTP transport uses the `rmcp` validation that the specification requires: `Origin`, `Host`, `MCP-Protocol-Version`, session routing and `DELETE` termination. An empty origin list turns origin validation off, so the server fills it with the loopback defaults. A reverse proxy handles CORS.

### service module

This module is the MCP surface. Each session has one `RudofMcpService`, so an HTTP deployment can hold several sessions at the same time.

| File | Content |
| --- | --- |
| `mcp_service.rs` | `RudofMcpService`, the session state: a `Rudof` instance behind a mutex, the tool and prompt routers, the client log level and the log rate limiter. It also answers completion requests. |
| `handlers.rs` | The `ServerHandler` implementation: capabilities, resources, completions and `logging/setLevel`. The `#[tool_handler]` and `#[prompt_handler]` macros send tool and prompt calls to the routers. |
| `tools/` | `tools_impl.rs` declares each tool with `#[tool]`. A sibling `*_tools_impl.rs` file holds the request and response types and the logic. `params.rs` limits the format and mode enums to the values that the server supports. `helpers.rs` holds the shared code. |
| `prompts/`, `resources/`, `resource_templates/` | The same layout: one declaration module and one implementation file per domain. |
| `errors.rs` | The protocol errors, each with its JSON-RPC code. |
| `logging.rs` | `notifications/message`, filtered by the client log level and rate limited. |
| `state.rs` | The state file that a container restores its data from. If the folder of `/app/state/data.json` (or `RUDOF_MCP_STATE_PATH`) exists, the server uses it. |

### Two kinds of errors

- A tool reports a problem with its input as a successful response with `isError: true`. `ToolExecutionError` builds it, with a message and a hint, so that a model can correct the call. Examples: a schema that does not parse, an unsupported format, or a missing PlantUML installation.
- The protocol errors in `errors.rs` are for problems that the client cannot fix with a new call. Examples: an unknown resource, a serialization failure, or an internal error.

### File paths

A tool argument can be inline content, a URL or a local path. `rudof_lib::formats::InputSpec` tells them apart. The server resolves a relative path against its working directory, which is the folder where the client started it. The server has no folder of its own on purpose: under the HTTP transport, all sessions share one process.

### Add a tool

1. Add the request and response types and the logic to the `*_tools_impl.rs` file of the domain. For a new domain, add a file and register it in `tools/mod.rs`. Both types derive `JsonSchema`. Parameters with a fixed set of values come from `params.rs`. Serialize the response with `serialize_structured`.
2. Declare the tool in `tools_impl.rs` with `#[tool]`. Pass the output schema with `schema_for_output`. Set the annotations correctly: a tool that writes session state is not `read_only_hint`.
3. Return the facts as structured content and a short summary as text.
4. Document the tool in the [mcp page](https://rudof-project.github.io/rudof/cli_usage/mcp.html) of the user manual. If clients see a change, add a changelog entry.

### Dependencies

`rmcp` (the MCP SDK), `rudof_lib` (all RDF operations), `axum` (the HTTP server) and `tokio` (the async runtime).

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rudof-project/rudof/blob/master/LICENSE-APACHE) or [MIT license](https://github.com/rudof-project/rudof/blob/master/LICENSE-MIT), at your option.
