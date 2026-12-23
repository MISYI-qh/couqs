# couqs.cqs

A strict programming language with a small syntax. The syntax is strange on purpose: the goal is a language as safe, fast, light and memory-frugal as Rust, with a shorter syntax. Website: https://couqs.my.id

Written in Rust, std only (no dependencies).

> Status: early version (0.8). The interpreter, the checker and the language server compile and pass the tests on Linux (Rust 1.75). It is an interpreter for now, not a native compiler yet (see `docs/ROADMAP.md`).

## Install

Linux, macOS, Android (Termux):

```
curl -fsSL https://raw.githubusercontent.com/MISYI-qh/couqs/main/scripts/install.sh | sh
```

Windows (PowerShell):

```
irm https://raw.githubusercontent.com/MISYI-qh/couqs/main/scripts/install.ps1 | iex
```

Both download the latest GitHub release (push a `v0.1.0` tag to create one). Or build from source:

```
cargo build --release
./target/release/chyls examples/hello.cqs --run
```

Termux (Android): `pkg install rust`, then the same commands.

`chyls file.cqs` only checks the file. `chyls file.cqs --run` checks, then runs.

## Hello world

```
';' ( {
    "hello world"
}
    /print\
)
```

## The rules

- A file starts with `';'` followed by the whole program in `( ... )`.
- **Data first, then the command**: `{ data } /command\`. A command takes exactly the data blocks written right before it.
- Results chain: `{ 5^ } { 3^ } /+\ /print\` prints `8`. A block or result that nothing uses is an error.
- Indentation is exactly 4 spaces per level (a line that opens several brackets counts once). Closing brackets line up with the line that opened them. No tabs. No trailing spaces.
- Comments: `'#' text '#'` (can span lines).
- Errors are all shown at once (per phase) and the program does not run until there are none.

## Values

| Syntax | Type |
| --- | --- |
| `5^` | whole number |
| `5.0^^` | decimal number |
| `"text"` | text (no double quote inside) |
| `?1` / `?0` | true / false |
| `{ 1^ 2^ 3^ } /list\` | list (all the same type) |

Types are never mixed and never converted automatically.

## Names

- `{ 5^ } /`age<-\` stores a value. Names start with a backtick: `` `age ``.
- Values never change. A name can be created once, ever.
- `{ `age } /drop\` removes a name; it stays locked and cannot be reused.
- Names cannot be created inside loops or function bodies.

## Commands

| Command | Meaning |
| --- | --- |
| `/print\` | print (no newline) |
| `{ } /nl\` | new line |
| `{ "Age?" } { 0^ } /read\` | read input; second block gives the type |
| `/+\ /-\ /*\ /%\` | add, subtract, multiply, divide (`+` also joins texts) |
| `/=\ />>\ /<<\` | equal, greater, smaller |
| `/!\` | flip a boolean |
| `{ `nums } { 0^ } /at\` | item of a list (positions start at 0) |
| `/len\ /part\ /has\ /up\ /low\ /trim\ /split\ /join\ /add\` | text and list operations (see the website) |
| `/abs\ /pow\ /sqrt\ /min\ /max\ /time.now\ /time.sleep\ /random.int\ /file.read\ /file.write\` | math, time, random numbers and files (see the website) |
| `{ 1^ } { 5^ } /range\` | the list of whole numbers from the first to the last |
| `{ cond } /if\ ( ... )` | run the body if true (no else branch) |
| `{ cond } { 100^ } /loop\ ( ... )` | repeat while the condition holds, at most the given number of rounds |
| `{ 3^ } /repeat:`i\ ( ... )` | repeat 3 times; `i is the round (from 0), only inside the body |
| `{ `nums } /each:`x\ ( ... )` | run the body for each item of a list; `x is the item |
| `{ `nums } { 0^ } /fold:`acc:`x\ ( ... )` | go through a list carrying a result in `acc; the body ends with `/out\` |
| `{ `x 0^ } /def:`twice\ ( ... )` | define a function |
| `{ value } { 0^ } /out\` | last line of a function: result and its type |
| `{ 4^ } /`twice\` | call a function |

The condition block of `/loop\` is re-evaluated on every round, so it can contain commands, for example `{ { "go on? " } { ?1 } /read\ }`.

## Errors

```
/ERROR E033\ examples/error.cqs 2:12
  2 |     { 5^ } { "a" } /+\ /print\
                 ^^^^^
WHERE   : line 2, column 12
WRONG   : ...
WHY     : ...
MISSING : ...
FIX     : ...
\END/
```

## Speed

`chyls file.cqs --run` picks an engine by itself: programs made of numbers, booleans, texts, functions and loops are compiled to machine code (Cranelift); everything else runs in the interpreter. `--jit` and `--interp` force one. A loop of 3 million rounds: about 8 ms compiled, 1.3 s interpreted. Texts are compiled too (join, compare, print, `/len\`, `/has\`, `/up\`, `/low\`, `/trim\`, `/as:text\`); lists, `/part\`, `/split\` and `/join\` are not compiled yet.

## Editors

Colors for VS Code, Acode, Neovim, Helix, Zed, Emacs, Sublime Text and more, plus live error checking through `chyls-lsp`. See `docs/EDITORS.md`.

## Layout

```
src/lexer.rs            characters -> tokens, tab/space rules, indentation
src/parser.rs           tokens -> syntax tree
src/checker.rs          types, names, arity, unused results (all errors of a phase at once)
src/interp.rs           runs a checked program
src/error.rs            error type and the /ERROR ... \END/ format
src/bin/chyls-lsp.rs      language server (live errors in editors)
editors/vscode          VS Code extension (colors + language server client)
editors/acode           Acode plugin (colors)
editors/tree-sitter-couqs  Tree-sitter grammar (Neovim, Helix, Zed, Emacs)
scripts/                install.sh, install.ps1
tests/                  automatic tests
```

## License

Apache License 2.0. Copyright 2026 Faqih Musyaffa (Misyi), https://misyi.my.id, https://couqs.my.id. See `LICENSE` and `NOTICE`.
