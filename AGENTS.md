# Working on Riff

Riff is experimental. Read README.md and docs/language.md before generating Riff code. Do not invent syntax or APIs from planned features.

Use cargo test and compile the examples after compiler changes. Error cases must fail during checking. Keep the Rust compiler free of external crates unless a dependency solves a concrete problem.

Never describe guard as formal proof. Never claim compilation proves a program correct. Keep documented limitations synchronized with the implementation.

Use riff check FILE --json for structured diagnostics. Native programs can access files, run shell commands and listen on loopback; run untrusted source only in an appropriate sandbox.
