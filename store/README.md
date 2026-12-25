# Riff library store

The store is a GitHub catalog of source libraries. Riff 0.1 installs a GitHub repository at an exact commit; it does not run installation scripts.

## Install

```powershell
riff add OWNER/REPOSITORY FULL_40_CHARACTER_COMMIT
```

Run this in your project directory. The repository must contain a root-level `lib.riff`. Import it before the functions that use it:

```riff
import "REPOSITORY"

task main {
    say library_function(12)
}
```

Dependencies are recorded in `riff.lock`. Commit that file. This release does not yet restore dependencies from the lock file automatically, resolve versions, or support transitive imports. Package names must use letters, digits, hyphens or underscores.

Review a library before compiling it. A package can call the same file, process and networking operations as your program. GitHub hosting and a pinned revision do not make a library trustworthy.

## Publish a library

Create a GitHub repository with `lib.riff`, an explicit license, documentation and examples. Functions currently share a namespace, so prefix exported names with your library name. Keep the library free of `task main`.

The initial catalog includes [riff-math](https://github.com/liljohnnydev/riff-math), an MIT-licensed library with integer minimum, maximum and clamp helpers. Install the reviewed initial revision:

```powershell
riff add liljohnnydev/riff-math aa6fd7553301c79ed942e212dc292d06b6e8cad6
```

Submit an issue with the repository URL, commit, license, supported Riff version and examples to propose an entry. Machine-readable entries are in catalog.json.
