# Analysis

<!-- audited: 2026-12-04 -->

Meta-analysis tools: testing, CI, debugging, semantic portraits, and the reports
behind the source cap and the signal solver's engines.

| File | Content |
|------|---------|
| [README](README.md) | The three layers of code understanding: portraits, the MCP graph, agent reasoning |
| [testing](testing.md) | Test strategy, decision tree, the order `make test` gates in |
| [ci](ci.md) | CI structure, failure triage |
| [queue](queue.md) | What the merge queue runs on the merged result, and what it leaves to the pull request |
| [gate](gate.md) | Which job results the one required status check passes, and the table of skips |
| [plugins](plugins.md) | How CI compiles the plugins submodule and builds the plugins the language suite loads |
| [pages](pages.md) | How a push to main builds the documentation site and publishes it to GitHub Pages |
| [advisories](advisories.md) | How the dependency audit reports an advisory, and the floor a fixed crate then holds |
| [debugging](debugging.md) | Introspection primitives, time API |
| [portrait](portrait.md) | Semantic portraits, compile/analyze |
| [agent-reasoning](agent-reasoning.md) | Portrait and SPARQL queries in an agent's refactoring workflow |
| [budget](budget.md) | Where sources start to mix subjects, and the 2,500-token cap read off it |
| [solver-engines](solver-engines.md) | Five Datalog engines on the signal solver's rules: their speed, and whether their models agree |
