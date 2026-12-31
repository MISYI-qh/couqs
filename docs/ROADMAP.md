# Roadmap

Done in 0.16.1:
- fix: names made inside /if and match branches are free again after them
- a first small compiler written in couqs (x86-64 assembly, numbers and texts)

Done in 0.16:
- /join.file: programs in several files
- names inside bodies; a parser written in couqs that builds the same tree as the Rust one
- /both, /any, and /carry with any number of values

Done in 0.15:
- faster lists, and /drop gives back the memory of a text
- a first structure parser written in couqs (the compiler still uses the Rust one)

Done in 0.14:
- a first, simple lexer written in couqs (the compiler still uses the Rust one)
- /while.carry and /file.carry
- /skip:to and /file.each (a line at a time)
- /carry: two values through one loop
- /quote and /line, faster character access, appending to a list without copying it

Done in 0.13:
- branches that give a value (/pick, /else, /give, and /match)

Done in 0.12:
- recursion with a depth limit

Done in 0.11:
- empty lists (/none), so trees can be built

Done in 0.10:
- shapes and kinds (/shape, /make, /get, /kinds, /match)
- every program is compiled to machine code; the interpreter is removed
- syntax, strict checker, all errors of a phase at once, `/ERROR ... \END/` messages
- language server, editor colors, installers, CI and release workflow

Not done yet, in the order that makes sense:

**Target: Rust's level** (safe, fast, light, frugal with memory). It is a target, not a claim: The target is not reached yet.

1. **Native speed (in progress).** Next: texts and lists handled directly in machine code (they call the run-time library today), then standalone executables.

2. **Open design questions** (decided by default, change if you disagree): names created inside `/if\` bodies are local to the body; function parameter names are local to their function; `/if\` has no `else` (use `/pick\` and `/else\` to choose a value).
3. A larger standard library (more math, dates, folders, ...). A first small one (math, time, random, files) is in.
4. A formatter (`chyls fmt`) that rewrites a file with exact 4-space indentation.
5. More error phases at once (today lexing, parsing and checking each stop the next phase).
