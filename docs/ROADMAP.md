# Roadmap

Done in 0.7:
- syntax, strict checker, all errors of a phase at once, `/ERROR ... \END/` messages
- interpreter, language server, editor colors, installers, CI and release workflow

Not done yet, in the order that makes sense:

**Target: Rust's level** (safe, fast, light, frugal with memory). It is a target, not a claim: 0.7 is an interpreter.

1. **Native speed (in progress).** 0.7 compiles numbers, booleans, functions and loops to machine code. Next: texts and lists in the compiler (they need a run-time memory model), then standalone executables.

   Original note: couqs is an interpreter now. Matching Rust, C and C++ needs a compiler that turns the checked program into machine code (for example through Cranelift or LLVM, written in Rust). The strict types and the "no mixing, no mutation" rules make this easier, but it is a big step and has to be designed on its own.
2. **Open design questions** (decided by default, change if you disagree): names created inside `/if\` bodies are local to the body; function parameter names are local to their function; there is no `else`; there are no conversion commands between types.
3. A larger standard library (more math, dates, folders, ...). A first small one (math, time, random, files) is in.
4. A formatter (`chyls fmt`) that rewrites a file with exact 4-space indentation.
5. More error phases at once (today lexing, parsing and checking each stop the next phase).
