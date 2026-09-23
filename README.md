# gmatch-cli

Match paths against glob patterns with brace expansion, straight from the shell.

```
$ cargo run --quiet -- 'src/*.rs' --root .
src/glob.rs
src/lib.rs
src/main.rs
```

`gmatch` walks a root directory, builds relative paths, and prints the ones that match any pattern. Exit code is 0 when something matched, 1 when nothing did, 2 on a bad flag or pattern.

## How it works

Patterns are expanded first, then compiled, then matched.

1. Brace expansion turns `{a,b}` into separate patterns, nested up to 8 levels.
2. Each pattern splits on `/`. A `**` segment matches zero or more directories.
3. The remaining segments compile to tokens: `*` (zero or more characters), `?` (exactly one), `[a-z]`, `[!0-9]`, and `\` escapes.

Matching backtracks over characters, so `*.rs` never matches `src/main.rs` — a star stops at the separator.

## Options

| Flag | Meaning |
| --- | --- |
| `--root <dir>`, `-C` | Directory to walk. Defaults to `.` |
| `--null`, `-0` | Separate results with NUL, for `xargs -0` |
| `--help`, `-h` | Print usage and exit |

| Code | Meaning |
| --- | --- |
| 0 | At least one path matched |
| 1 | No matches |
| 2 | Usage error, unknown flag, or invalid pattern |

## Examples

Two extensions, one brace group:

```
$ gmatch '**/*.{toml,md}' --root .
Cargo.toml
README.md
```

Feed a build step:

```
$ gmatch 'tests/**/*.rs' --root . --null | xargs -0 wc -l
```

## Project layout

```
Cargo.toml
src/glob.rs         expansion, compilation, matching
src/lib.rs          public re-exports
src/main.rs         flag parsing, printing
tests/glob_test.rs
```

## Pattern rules

- `**` must be a whole segment; `a**b` compiles to two stars.
- Hidden files and directories are skipped during the walk.
- An unclosed `{`, an unclosed `[`, or a trailing `\` fails before any walking happens.
- Errors are a single `GlobError` enum: `Empty`, `UnclosedBrace`, `UnclosedBracket`, `InvalidEscape`, `TooDeep`, `Io`.

## Development

```
cargo test
cargo fmt --check
```

`src/glob.rs` holds expansion, compilation, and matching. `src/main.rs` only parses flags and prints results.
