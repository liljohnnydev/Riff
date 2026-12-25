# Riff

A small, Windows-first language for native automation programs and local HTTP services.

**Experimental 0.1.0.** Riff has a working compiler and a deliberately small language. It is not a production-ready systems language, a formally verified compiler, or a replacement for Rust.

```riff
fn twice(value: int) -> int {
    return value * 2
}

task main {
    count := twice(21)
    guard count == 42
    say count
}
```

## Start on Windows

Download `riff-windows-x64.zip` from [Releases](https://github.com/liljohnnydev/Riff/releases). Put `riff.exe` on PATH. Native builds also require GCC: install MSYS2 UCRT64 GCC and add its `bin` directory to PATH.

```powershell
riff init hello
cd hello
riff check main.riff
riff run main.riff
riff build main.riff --release
```

Executables are written to `.riff/build/program.exe`. The compiler itself is Rust with no third-party crate dependencies. Generated programs compile through C11 and use the platform C runtime; Windows networking uses Winsock.

## Implemented

- Inferred local variables; explicit function parameters and return types.
- Signed 64-bit integers, booleans and immutable strings.
- Functions, recursion, lexical scopes, assignment, arithmetic, comparisons, if/else and while.
- Checked integer arithmetic and runtime `guard` contracts.
- File writing, existence checks, environment lookup, shell commands, sleep and a basic local HTTP server.
- Timestamped source diagnostics and `riff check file.riff --json` for agents.
- GitHub libraries installed at exact commits. See the [library store](store/README.md).

Semicolons are optional. Indentation is for readability. Declare functions before calling them. Non-void functions must end with a return statement.

## Standard functions

| Function | Result | Purpose |
|---|---|---|
| `len(str)` | int | String length in UTF-8 bytes |
| `exists(str)` | bool | Whether a file can be opened for reading |
| `write(path, text)` | void | Replace a file with text |
| `env(name)` | str | Environment variable, or empty string |
| `shell(command)` | int | Run a command through the system shell |
| `sleep(milliseconds)` | void | Pause the current thread |
| `serve(port, body)` | void | Serve a fixed text response on loopback |

`shell` executes the string as a command. Do not construct it from untrusted input. The HTTP server is a sequential development server with socket timeouts, GET responses and loopback binding. It has no TLS, routing, concurrency or production hardening.

## Diagnostics

```text
14:32:08.417 UTC · error R100 · Assignment does not match a declared variable.
main.riff:3:5

3 |     count = "twelve"
        ^

Declare the variable first and keep its type consistent.
```

The clock is UTC. JSON diagnostics include code, time, file, line, column, message and recommendation. Runtime errors identify a source line. Imported source is currently expanded before checking, so its line numbers refer to the expanded program.

## Build the compiler

```powershell
cargo build --release
cargo test
target/release/riff run examples/hello.riff
```

See [the language specification](docs/language.md), [roadmap](docs/roadmap.md) and [agent guide](AGENTS.md). CI builds on Windows and Linux.

## Scope and performance

The current frontend checks in memory, then emits C and invokes GCC. There is no incremental cache or custom machine-code backend yet. Build speed depends on GCC and the program; no claim of being faster than established compilers is made. Arrays, structures, mutable strings, imports with namespaces, concurrency, a language server and static proof checking are future work. Runtime guards are assertions, not mathematical proofs.
