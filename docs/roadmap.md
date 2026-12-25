# Roadmap

## 0.1 — shipped foundation

Native C backend, scalar type checker, control flow, timestamped diagnostics, runtime guards, local HTTP, basic automation and pinned GitHub source packages.

## Next

- Separate parser, typed IR and backend; source maps across modules.
- Stable diagnostic codes per error and exact suggested text edits.
- Ordered expression evaluation and full control-flow return analysis.
- Package namespaces, lockfile restore, transitive dependency resolution and catalog search.
- Strings, lists, records, result types and structured JSON.
- Incremental compilation and benchmark reporting.
- Windows installer and a toolchain doctor command.

## Later

HTTP routing, concurrent services, TLS integration, Windows service management, language server, formatter and a fast native development backend.

Static contracts and proof checking need a defined semantics and an explicit trusted-computing boundary. They will be researched separately from runtime assertions. No release will advertise formal verification until that machinery exists and has been independently reviewed.
