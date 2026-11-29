# Web Server + Load Generator

<!-- audited: 2026-11-29 -->

A demo HTTP server, a concurrent load generator and two benchmarks, written in
Elle on `std/http`.

The demo speaks plain HTTP. The server and the load generator need nothing
beyond Elle, and [bench.lisp](bench.lisp) needs the `plugin/plotters` plugin.

## Quick start

```bash
# Start the server (default port 8080)
elle demos/webserver/server.lisp

# In another terminal, run the load generator
elle demos/webserver/loadgen.lisp http://127.0.0.1:8080/ 1000 50
```

## Server

[server.lisp](server.lisp) routes six endpoints and answers 404 for any other:

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/` | GET | Welcome text |
| `/health` | GET | `{"status":"ok"}` JSON |
| `/echo` | POST | Echoes the request body |
| `/delay/:ms` | GET | Responds after sleeping for `:ms` milliseconds |
| `/counter` | GET | The number of requests the server has served, this one included |
| `/stats` | GET | JSON with server uptime and the same request count |

The port defaults to 8080. Pass another as the first argument:

```bash
elle demos/webserver/server.lisp 9090
```

## Load generator

[loadgen.lisp](loadgen.lisp) fires concurrent HTTP requests through
`ev/map-limited`, and reports throughput, latency percentiles and status codes.
It has two modes:

- **fresh** (default): a new TCP connection per request, the baseline for
  independent clients
- **keepalive**: one persistent connection per worker, reused across requests

```bash
elle demos/webserver/loadgen.lisp [url] [requests] [concurrency] [keepalive]
```

| # | Parameter | Default |
|---|-----------|---------|
| 1 | Target URL | `http://127.0.0.1:8080/` |
| 2 | Total requests | 1000 |
| 3 | Concurrency | 50 |
| 4 | `keepalive` (literal) | fresh connections |

## Benchmarks

[bench.lisp](bench.lisp) sweeps concurrency levels against a running server
and writes three SVG charts beside itself through `plugin/plotters`:

```bash
elle demos/webserver/bench.lisp http://127.0.0.1:8080/
```

| Chart | What it plots |
|-------|---------------|
| ![throughput](throughput.svg) | Requests per second at each concurrency level |
| ![latency](latency.svg) | p50, p95 and p99 latency at each concurrency level |
| ![histogram](histogram.svg) | The latency distribution at the highest concurrency level |

The committed charts are one run's output, and a new run overwrites them.

[bench-fiber.lisp](bench-fiber.lisp) starts its own line-echo server and times
each round trip under four fiber nestings: a flat loop, `protect` per I/O,
`defer` around the loop, and both. An I/O signal crosses every fiber level on
its way to the scheduler and back, so the four rows show what each level costs.

```bash
elle demos/webserver/bench-fiber.lisp [iterations]
```
