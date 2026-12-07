# MCP Server

<!-- audited: 2026-12-07 -->

The Elle MCP server gives a coding assistant structured access to an Elle codebase over the Model Context Protocol.

The [MCP](https://modelcontextprotocol.io) server is written in Elle and maintained in a
[separate repository](https://github.com/elle-lisp/mcp), included as a
git submodule under `mcp/`. [Its README](https://github.com/elle-lisp/mcp/blob/main/README.md)
states what the server does: its flags, tools, notifications and tests. This
document holds what Elle owns: the build, and the schema of the graph.

**See also:** [Agent Reasoning in Elle](analysis/agent-reasoning.md) for how to use MCP + portrait together. [Portrait](analysis/portrait.md) for local file analysis. [Analysis directory](analysis/) for an overview of code understanding tools. [The eval tool](mcp-eval.md) for its contract.

## Building

A fresh clone leaves the `mcp/` submodule empty, so check it out first.
`make mcp` builds elle and the `oxigraph` and `syn` plugins the server loads.

```bash
git submodule update --init mcp plugins
make mcp
elle mcp/mcp-server.lisp
```

The server keeps its graph in `.elle-mcp/store` by default, which git ignores.

## Knowledge graph schema

The server keeps a persistent RDF graph of Elle and Rust source in the
`oxigraph` plugin. Three sources fill the graph. At startup the server loads
every primitive, and the Rust sources when the `syn` plugin is present.
`analyze_file` adds an Elle file. The server writes Elle triples through
[lib/rdf/elle.lisp](../lib/rdf/elle.lisp) and Rust triples through
[lib/rdf/rust.lisp](../lib/rdf/rust.lisp); both modules are the schema's
definition. A flag is a string literal, `"true"` or `"false"`, so a query
matches it as `"true"`, never as the boolean `true`.

### Elle function analysis (`urn:elle:Fn`)

| Predicate | Description |
|-----------|-------------|
| `urn:elle:name` | Function name |
| `urn:elle:file` | Source file path |
| `urn:elle:line` | Line of the definition |
| `urn:elle:signal-silent`, `signal-yields`, `signal-io` | The flags `compile/signal` reports |
| `urn:elle:signal-bit` | One signal the function can raise (repeated) |
| `urn:elle:signal-propagates` | The index of a parameter whose signal the function raises (repeated) |
| `urn:elle:calls` | IRI of a function this calls (repeated) |
| `urn:elle:capture` | Name of a captured binding the source names (repeated) |
| `urn:elle:capture-kind` | `value`, `lbox` or `transitive` (repeated; not paired with its capture) |
| `urn:elle:stateless`, `retry-safe`, `parallelizable`, `memoizable`, `timeout-safe` | Composition properties from `std/portrait` |

**Example query: Find all I/O functions**
```sparql
SELECT ?name ?file WHERE {
  ?fn a <urn:elle:Fn> ;
      <urn:elle:name> ?name ;
      <urn:elle:file> ?file ;
      <urn:elle:signal-io> "true" .
}
```

**Example query: Functions that call a specific function**
```sparql
SELECT ?caller ?file WHERE {
  ?caller a <urn:elle:Fn> ;
          <urn:elle:calls> ?target ;
          <urn:elle:file> ?file .
  ?target <urn:elle:name> "map" .
}
```

The graph does not record which capture a function mutates. `impact` and
`compile_parallelize` read that from the analysis itself.

### Other Elle entities

| Type | Predicates |
|------|-----------|
| `urn:elle:Def` | `name`, `file` |
| `urn:elle:Macro` | `name`, `file` |
| `urn:elle:Primitive` | `name`, `category`, `arity`, `doc`, `param`, `alias`, and the signal predicates of a function |

### Rust entities (`urn:rust:` namespace)

| Type | Predicates |
|------|-----------|
| `rust:Fn` | `name`, `file`, `line`, `param`, `param-type`, `return-type`, `async`, `unsafe`, `visibility`, `attribute`, `calls` |
| `rust:Struct` | `name`, `file`, `line`, `kind`, `field`, `field-type`, `visibility`, `attribute` |
| `rust:Enum` | `name`, `file`, `line`, `variant`, `visibility`, `attribute` |
| `rust:Trait`, `rust:Const`, `rust:Static`, `rust:Type`, `rust:Mod` | `name`, `file`, `line`, `visibility`, `attribute` |
| `rust:Use` | `path`, `file`, `visibility` |

A primitive links to its Rust function through `urn:elle:implemented-by`, and
the function back through `urn:rust:implements`. lib/rdf/rust.lisp writes these
links from a `const PRIMITIVES` table in each Rust file. The primitives are now
declared with the `primitive!` macro and no such table exists, so today the
graph holds no link, and `trace` stops at the Elle calls.

## Design rationale

The MCP server exposes what the compiler already computes. Elle's compilation pipeline performs signal inference, capture analysis, and binding resolution for every file. This information exists whether or not anyone queries it — the MCP server just makes it accessible over JSON-RPC.

**Everything the analysis tools report is available to normal Elle code at runtime.** `compile/analyze`, `compile/signal`, `compile/captures`, `compile/callees` — these are regular Elle functions. The MCP server is just an Elle program (`mcp/mcp-server.lisp`) that wraps these primitives in the Model Context Protocol. You can write your own analysis tools using the same functions:

```lisp
(def my-code "(defn my-function [n] (def @total 0)
                (each i in (range n) (assign total (+ total i)))
                (println total))")
(def a (compile/analyze my-code {:file "my-code.lisp"}))

(assert (get (compile/signal a :my-function) :io))            ; it prints
(assert (not (any? (fn [c] (= :source (get c :origin)))
                   (compile/captures a :my-function))))       ; it names nothing it closes over
(assert (not (empty? (compile/callees a :my-function))))      ; it calls range, println, ...
```

See [Design Philosophy](philosophy.md) for why Elle is designed this way, and [Agent Reasoning](analysis/agent-reasoning.md) for how agents use the MCP server in practice.

The graph is a cache of the compiler's analysis, so the source wins wherever
the two disagree.
