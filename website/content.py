# -*- coding: utf-8 -*-
# Content of couqs.my.id: code samples, then English and Indonesian pages.
# Placeholders in page bodies (replaced by build.py):
#   @@code:key@@  a highlighted sample      @@out:key@@  what chyls really prints for it
#   @@cmd:key@@   a copyable command         @@u:page@@   the url of a page (language aware)

PAGES = ["home", "install", "learn", "about", "misyi", "privacy", "terms"]
SLUGS = {"home": "", "install": "install", "learn": "learn", "about": "about",
         "misyi": "misyi", "privacy": "privacy", "terms": "terms"}

SAMPLES = {
    "hello": {"kind": "run", "cap": "hello.cqs", "code": r"""
';' ( {
    "hello world"
}
    /print\
)
"""},
    "data": {"kind": "run", "code": r"""
';' (
    { 5^ } { 3^ } /+\ /print\
    { } /nl\
)
"""},
    "values": {"kind": "run", "code": r"""
';' (
    { 42^ } /print\
    { } /nl\
    { 3.14^^ } /print\
    { } /nl\
    { "text" } /print\
    { } /nl\
    { ?1 } /print\
    { } /nl\
)
"""},
    "names": {"kind": "run", "code": r"""
';' (
    { 5^ } /`age<-\
    { `age } { 3^ } /+\ /print\
    { } /nl\
    { `age } /drop\
)
"""},
    "math": {"kind": "run", "code": r"""
';' (
    { 7^ } { 2^ } /*\ /print\
    { } /nl\
    { 7^ } { 2^ } /%\ /print\
    { } /nl\
    { 7^ } { 2^ } />>\ /print\
    { } /nl\
)
"""},
    "if": {"kind": "run", "code": r"""
';' (
    { 10^ } /`n<-\
    { `n } { 5^ } />>\ /if\ (
        { "big" } /print\
        { } /nl\
    )
)
"""},
    "not": {"kind": "run", "code": r"""
';' (
    { 10^ } /`n<-\
    { `n } { 5^ } />>\ /!\ /if\ (
        { "small" } /print\
    )
    { "done" } /print\
    { } /nl\
)
"""},
    "loop": {"kind": "run", "stdin": "?1\n?1\n?0\n", "code": r"""
';' (
    { { "again? " } { ?1 } /read\ } { 5^ } /loop\ (
        { "ok" } /print\
        { } /nl\
    )
)
"""},
    "repeat": {"kind": "run", "code": open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "examples", "repeat.cqs")).read()},
    "convert": {"kind": "run", "code": open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "examples", "convert.cqs")).read()},
    "text": {"kind": "run", "code": open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "examples", "text.cqs")).read()},
    "sumrange": {"kind": "run", "code": open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "examples", "sumrange.cqs")).read()},
    "fold": {"kind": "run", "code": open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "examples", "fold.cqs")).read()},
    "stdmath": {"kind": "run", "code": open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "examples", "math.cqs")).read()},
    "world": {"kind": "run", "code": open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "examples", "world.cqs")).read()},
    "list": {"kind": "run", "code": r"""
';' (
    { 10^ 20^ 30^ } /list\ /`nums<-\
    { `nums } { 0^ } /at\ /print\
    { } /nl\
    { `nums } { 2^ } /at\ /print\
    { } /nl\
)
"""},
    "func": {"kind": "run", "code": r"""
';' (
    { `x 0^ } /def:`double\ (
        { `x } { 2^ } /*\
        { 0^ } /out\
    )
    { 21^ } /`double\ /print\
    { } /nl\
)
"""},
    "func2": {"kind": "run", "code": r"""
';' (
    { `a 0^ } { `b 0^ } /def:`sum\ (
        { `a } { `b } /+\
        { 0^ } /out\
    )
    { 2^ } { 3^ } /`sum\ /print\
    { } /nl\
)
"""},
    "read": {"kind": "run", "stdin": "Ada\n", "code": r"""
';' (
    { "Your name? " } { "" } /read\ /`name<-\
    { "Hello, " } { `name } /+\ /print\
    { } /nl\
)
"""},
    "comment": {"kind": "run", "code": r"""
';' (
    '#' print a greeting '#'
    { "hi" } /print\
    { } /nl\
)
"""},
    "err_mix": {"kind": "check", "cap": "program.cqs", "code": r"""
';' (
    { 5^ } { "a" } /+\ /print\
)
"""},
    "err_indent": {"kind": "check", "cap": "program.cqs", "code": r"""
';' (
  { "hi" } /print\
)
"""},
}

# =====================================================================
# ENGLISH
# =====================================================================
EN_HOME = r"""
<section class="hero"><div class="wrap cols">
  <div>
    <p class="tag">couqs.cqs · v0.16</p>
    <h1>Small syntax.<br><span class="red">No guessing.</span></h1>
    <p class="lead">couqs is a programming language built on Rust. The syntax is short and the rules are strict: if something does not fit, it does not run, and the error tells you why.</p>
    @@cmd:install_unix@@
    <p class="small">Linux, macOS, Android (Termux). <a href="@@u:install@@">Windows, other ways and editors</a></p>
  </div>
  <div>
    @@code:hello@@
    @@out:hello@@
  </div>
</div></section>

<section><div class="wrap">
  <p class="tag">/goal\</p>
  <h2>Strange on purpose.</h2>
  <p class="lead">couqs does not look like other languages, and that is a choice. Every odd rule serves one goal: a language as safe, as fast, as light and as frugal with memory as Rust, with a much shorter syntax.</p>
  <ul class="goals">
    <li><b>Safe</b><span>Names are born once, values never change, types never mix, loops always have a limit. Whole families of bugs simply cannot be written. And it is built on Rust.</span></li>
    <li><b>Fast</b><span>One fixed shape for every command, and nothing left to guess at run time. That is what lets a compiler turn a couqs program into machine code.</span></li>
    <li><b>Light, frugal</b><span>Values never change and every name has a clear scope, so a compiler can know how long a value lives. No garbage collector is needed.</span></li>
    <li><b>Short</b><span><code>{ 5^ } { 3^ } /+\ /print\</code>. One shape, no ceremony.</span></li>
  </ul>
  <p class="note">The target is Rust's level. Because couqs is built on Rust, that is the level we work towards. It is a target, not a claim: version 0.16 compiles every program to machine code, and the target is not reached yet.</p>
</div></section>

<section><div class="wrap">
  <p class="tag">/rules\</p>
  <h2>Five rules, no exceptions.</h2>
  <ol class="rules">
    <li><div><h3>Data first, then the command.</h3>
      <p>A command takes exactly the data blocks written right before it. Not one more, not one less.</p>
      <p class="ex"><code>{ 5^ } { 3^ } /+\ /print\</code></p></div></li>
    <li><div><h3>Four spaces, exactly.</h3>
      <p>Indentation is part of the syntax: four spaces per level. Three is an error. A tab is an error. So are spaces left at the end of a line.</p></div></li>
    <li><div><h3>Types never mix.</h3>
      <p><code>5^</code> is a whole number, <code>5.0^^</code> a decimal, <code>"5"</code> a text. Put one next to another and the program does not run. There is no automatic conversion.</p></div></li>
    <li><div><h3>A name is born once.</h3>
      <p>Values never change. A top-level name, once created, is locked for the whole program, even after you drop it.</p>
      <p class="ex"><code>{ 5^ } /`age&lt;-\</code></p></div></li>
    <li><div><h3>Errors explain themselves.</h3>
      <p>Where it is, what is wrong, why, what is missing, how to fix it. You get every error of a phase at once, and nothing runs until they are gone.</p></div></li>
  </ol>
</div></section>

<section><div class="wrap cols wide-right">
  <div>
    <p class="tag">/errors\</p>
    <h2>An error is a small manual.</h2>
    <p>This is a real error from <code>chyls</code>, not a mock-up. Five labels, always the same, always in this order. The caret points at the exact block.</p>
    <p><a href="@@u:learn@@#errors">How to read errors</a></p>
  </div>
  <div>
    @@code:err_mix@@
    @@out:err_mix@@
  </div>
</div></section>

<section><div class="wrap cols">
  <div>
    <p class="tag">/where\</p>
    <h2>Runs where you work.</h2>
    <p>Linux, macOS, Windows and Android (Termux). Not iPhone.</p>
    <p>Colors for VS Code, Acode, Neovim, Helix, Zed, Emacs and Sublime Text. Errors as you type in any editor that speaks LSP, through <code>chyls-lsp</code>.</p>
    <p><a href="@@u:install@@">Install couqs</a></p>
  </div>
  <div>
    <p class="tag">/status\</p>
    <h2>Honest about 0.16.</h2>
    <p>couqs 0.16 compiles every program to machine code before running it. The compiler and its run-time library are written in Rust. There is no interpreter.</p>
    <p>A lexer, a parser and a first checker have already been written in couqs itself. The compiler still uses its Rust versions.</p>
    <p>Commands on texts and lists still call the run-time library, so they are slower than number code. Matching Rust is the goal, not a claim.</p>
    <p><a href="@@u:about@@">About couqs</a> · <a href="@@u:learn@@">Learn the language</a></p>
  </div>
</div></section>
"""

EN_INSTALL = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/install\</p>
<h1>Install couqs.</h1>
<p>You get two programs: <code>chyls</code> (checks and runs your files) and <code>chyls-lsp</code> (live errors in editors). Pick your system.</p>

<div class="os" data-os="unix">
<h3>Linux, macOS, Android (Termux)</h3>
@@cmd:install_unix@@
<p class="small">Installs to <code>~/.local/bin</code> (in Termux: the Termux <code>bin</code> folder). Add that folder to your PATH if the script tells you to.</p>
</div>

<div class="os" data-os="windows">
<h3>Windows</h3>
@@cmd:install_win@@
<p class="small">Open PowerShell. Installs to <code>%LOCALAPPDATA%\couqs\bin</code> and adds it to your PATH. Open a new terminal afterwards.</p>
</div>

<div class="os">
<h3>From source</h3>
@@cmd:src_clone@@
@@cmd:src_build@@
<p class="small">Needs Rust. The program is <code>target/release/chyls</code>. Cargo downloads the Cranelift libraries it uses.</p>
</div>

<h2>Check that it works</h2>
@@cmd:version@@
<p>Then save the hello world from the <a href="@@u:home@@">home page</a> as <code>hello.cqs</code> and run it:</p>
@@cmd:run@@

<h2>Downloads</h2>
<p>Every file is on the <a href="https://github.com/MISYI-qh/couqs/releases/latest">latest release</a> page.</p>
<div class="tablewrap"><table>
<tr><th>File</th><th>For</th></tr>
<tr><td>couqs-x86_64-unknown-linux-gnu.tar.gz</td><td>Linux (64-bit)</td></tr>
<tr><td>couqs-aarch64-apple-darwin.tar.gz</td><td>macOS, Apple silicon</td></tr>
<tr><td>couqs-x86_64-apple-darwin.tar.gz</td><td>macOS, Intel</td></tr>
<tr><td>couqs-x86_64-pc-windows-msvc.zip</td><td>Windows (64-bit)</td></tr>
<tr><td>couqs-aarch64-linux-android.tar.gz</td><td>Android (Termux, 64-bit ARM)</td></tr>
</table></div>
<p class="small">iPhone is not supported.</p>

<h2>Editors</h2>
<div class="tablewrap"><table>
<tr><th>Editor</th><th>What you get</th><th>How</th></tr>
<tr><td>VS Code</td><td>Colors, logo icon, 4-space settings, live errors</td><td>Install <code>couqs-vscode.vsix</code> from the release (Extensions, Install from VSIX)</td></tr>
<tr><td>Acode</td><td>Colors and the couqs logo as the <code>.cqs</code> file icon</td><td>Install <code>couqs-acode.zip</code> as a plugin zip, then pick Icon theme: couqs in the settings</td></tr>
<tr><td>Sublime Text, TextMate</td><td>Colors</td><td>Use <code>couqs.tmLanguage.json</code> from the release</td></tr>
<tr><td>Neovim, Helix, Emacs, Zed, Kate</td><td>Colors and live errors</td><td>Point the editor at the command <code>chyls-lsp</code>. Settings for each editor are in <a href="https://github.com/MISYI-qh/couqs/blob/main/docs/EDITORS.md">docs/EDITORS.md</a></td></tr>
</table></div>

<h2>Remove it</h2>
<p>Delete <code>chyls</code> and <code>chyls-lsp</code> from the folder they were installed to. Nothing else was changed on your computer, except the PATH entry on Windows.</p>
</div></div></div>
"""

EN_LEARN = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/learn\</p>
<h1>How to use couqs.</h1>
<p>Every program below was run with the real <code>chyls</code>; the output you see is what it printed. Save any of them as a <code>.cqs</code> file and run <code>chyls file.cqs --run</code>.</p>
<nav class="toc" aria-label="contents"><ol>
<li><a href="#first">Your first program</a></li><li><a href="#data">Data, then command</a></li><li><a href="#values">Values</a></li>
<li><a href="#names">Names</a></li><li><a href="#math">Math and comparing</a></li><li><a href="#convert">Changing types</a></li><li><a href="#if">Deciding</a></li>
<li><a href="#loop">Repeating</a></li><li><a href="#repeat">Counting</a></li><li><a href="#text">Text</a></li><li><a href="#lists">Lists</a></li><li><a href="#fold">Folding</a></li><li><a href="#library">Library</a></li><li><a href="#functions">Functions</a></li>
<li><a href="#io">Input and output</a></li><li><a href="#format">Comments and layout</a></li><li><a href="#shapes">Shapes and kinds</a></li><li><a href="#speed">Speed</a></li><li><a href="#errors">Errors</a></li><li><a href="#reference">Reference</a></li></ol></nav>

<h2 id="first">Your first program</h2>
@@code:hello@@
@@out:hello@@
<ul>
<li><code>';'</code> starts every file. Quotes included.</li>
<li><code>( ... )</code> holds the whole program.</li>
<li><code>{ "hello world" }</code> is a block of data.</li>
<li><code>/print\</code> is a command. It prints the data right before it, with no new line.</li>
</ul>
<p>Indentation is four spaces per level. A line that opens several brackets counts once: <code>';' ( {</code> opens one level, so the text below it is indented four spaces.</p>

<h2 id="data">Data, then command</h2>
<p>Data goes in <code>{ }</code>. A command comes after it and takes exactly the blocks written right before it. The result of a command becomes data for the next one.</p>
@@code:data@@
@@out:data@@
<p>A block, or a result, that nothing uses is an error. <code>{ } /nl\</code> prints a new line: even that command needs its (empty) block.</p>

<h2 id="values">Values</h2>
@@code:values@@
@@out:values@@
<div class="tablewrap"><table>
<tr><th>Write</th><th>It is</th></tr>
<tr><td>5^</td><td>a whole number</td></tr>
<tr><td>5.0^^</td><td>a decimal number</td></tr>
<tr><td>"text"</td><td>a text (no double quote inside)</td></tr>
<tr><td>?1 and ?0</td><td>true and false</td></tr>
</table></div>
<p>The mark after a number is not optional: <code>5</code> alone is an error. Types are never mixed and never converted for you.</p>

<h2 id="names">Names</h2>
@@code:names@@
@@out:names@@
<ul>
<li><code>{ 5^ } /`age&lt;-\</code> stores a value under a name. <code>{ `age }</code> reads it.</li>
<li>A name starts with a backtick, then a lowercase letter, then lowercase letters, digits or <code>_</code>.</li>
<li>Values never change. To "change" one, create a new name.</li>
<li>A top-level name can be created only once. <code>/drop\</code> removes it, but it stays locked.</li>
<li>A name created inside a <code>( ... )</code> body exists only in that body. Names cannot be created inside a <code>{ }</code> block.</li>
</ul>

<h2 id="math">Math and comparing</h2>
@@code:math@@
@@out:math@@
<p><code>/%\</code> is division. Whole numbers divide to whole numbers: 7 divided by 2 is 3. <code>/+\</code> also joins two texts. <code>/=\</code> compares for equality. <code>/!\</code> flips a boolean. Both sides of an operation must have the same type.</p>

<h2 id="convert">Changing types</h2>
@@code:convert@@
@@out:convert@@
<p>Types never change by themselves, so you ask for it: <code>/as:int\</code>, <code>/as:dec\</code> and <code>/as:text\</code> turn a value into a whole number, a decimal or a text. A decimal becomes a whole number by dropping everything after the point (3.9 becomes 3). couqs has no rounding: if you need it, do it yourself, for example by adding 0.7 first. A text becomes a number only if it is one: <code>"abc"</code> stops the program with an error. A boolean can only become a text, and a list cannot be converted.</p>

<h2 id="if">Deciding</h2>
@@code:if@@
@@out:if@@
<p><code>/if\</code> has no "else". When you need the opposite, flip the condition with <code>/!\</code>:</p>
@@code:not@@
@@out:not@@

<h2 id="loop">Repeating</h2>
@@code:loop@@
@@out:loop@@
<p><code>{ condition } { maximum } /loop\ ( ... )</code>. The condition block is evaluated again on every round, so it can contain commands, like the <code>/read\</code> above. The maximum is required: a loop that could run forever does not exist in couqs. Here the third answer was <code>?0</code>, so it stopped. The body of a loop only runs commands; it cannot create names.</p>

<h2 id="repeat">Counting and walking a list</h2>
@@code:repeat@@
@@out:repeat@@
<p><code>{ 3^ } /repeat:`i\ ( ... )</code> runs the body that many times, and <code>`i</code> holds the round number, starting at 0. <code>{ `nums } /each:`x\ ( ... )</code> runs the body once per item, and <code>`x</code> holds the item. A loop name exists only inside its body, can only be read, and does not lock the name. It cannot hide a name that already exists, so nested loops need different names.</p>

<h2 id="text">Working with text</h2>
@@code:text@@
@@out:text@@
<ul>
<li><code>/len\</code> counts the characters of a text, or the items of a list. <code>{ text } { start } { count } /part\</code> takes a part. Positions start at 0 and the part must stay inside, otherwise the program stops with an error.</li>
<li><code>/has\</code> tells whether a text contains another one (<code>?1</code> or <code>?0</code>). <code>/up\</code>, <code>/low\</code> and <code>/trim\</code> change the letter case or remove the spaces around a text.</li>
<li><code>{ text } { separator } /split\</code> cuts a text into a list of texts. <code>{ list } { separator } /join\</code> glues a list of texts back into one text.</li>
<li>Lists never change, so <code>{ list } { value } /add\</code> gives a new list with the value at the end. <code>/len\</code> and <code>/part\</code> work on lists too.</li>
</ul>

<h2 id="lists">Lists</h2>
@@code:list@@
@@out:list@@
<p>All values in a list have the same type. Positions start at 0. A position outside the list is an error when the program runs.</p>

<h2 id="fold">Carrying a result through a list</h2>
@@code:fold@@
@@out:fold@@
<p><code>{ list } { start } /fold:`acc:`x\ ( ... )</code> goes through a list. Before each round, <code>`acc</code> holds the running result (the start value at first) and <code>`x</code> holds the current item. The body ends with <code>{ new value } { example } /out\</code>, and that value becomes the next <code>`acc</code>. When the list is finished the fold gives back the last result, so you can print it or use it in the next command. The result always has the type of the start value. Like other loop names, <code>`acc</code> and <code>`x</code> exist only inside the body and can only be read.</p>

<p><code>{ 1^ } { 5^ } /range\</code> builds the list of whole numbers from the first to the second, both included: <code>[1 2 3 4 5]</code>. Going through a range with /each, /fold or /carry has no size limit. A range stored as a list holds at most 10 million numbers.</p>
@@code:sumrange@@
@@out:sumrange@@
<p>A function can take a list. In the parameter block, write an example of one item inside square brackets: <code>{ `xs [0^] }</code> is a list of whole numbers, <code>{ `names [""] }</code> a list of texts. The same <code>[0^]</code> form can be used after <code>/out\</code>, when a function or a fold gives back a list. It is only a type: it cannot be used as a value anywhere else.</p>

<h2 id="library">Math, time, random and files</h2>
@@code:stdmath@@
@@out:stdmath@@
<p><code>/abs\</code> is the absolute value, <code>/pow\</code> raises to a power (whole numbers need an exponent of 0 or more), <code>/sqrt\</code> is the square root (it takes a decimal, and a negative number stops the program with an error), <code>/min\</code> and <code>/max\</code> pick the smaller or the bigger one. Both sides of <code>/pow\ /min\ /max\</code> must have the same type.</p>
@@code:world@@
@@out:world@@
<p>Commands that touch the world outside the program carry a prefix, so you always see them: <code>{ path } /file.read\</code> gives the text of a file, <code>{ path } { text } /file.write\</code> writes a text into a file, <code>{ } /time.now\</code> gives the seconds since 1 January 1970, <code>{ 500^ } /time.sleep\</code> waits that many milliseconds, and <code>{ 1^ } { 6^ } /random.int\</code> gives a random whole number from the first to the second, both included.</p>

<h2 id="functions">Functions</h2>
@@code:func@@
@@out:func@@
<p>Each parameter is a block with a name and an example value that gives its type: <code>{ `x 0^ }</code>. The last line of a function is <code>{ value } { example } /out\</code>: the result and its type. Call a function like any command, with its data first.</p>
@@code:func2@@
@@out:func2@@
<p>Functions are defined at the top level and can use functions defined above them. A function may call itself only if it states a depth limit (see Shapes and kinds). Inside a function only the parameters have names.</p>

<h2 id="io">Input and output</h2>
@@code:read@@
@@out:read@@
<p><code>/read\</code> takes the prompt, then an example value that decides the type of the answer. If the person types something of another type, the program stops with an error.</p>

<h2 id="format">Comments and layout</h2>
@@code:comment@@
@@out:comment@@
<p>A comment starts with <code>'#'</code> and ends with the next <code>'#'</code>. It can span lines. Layout rules: four spaces per level, no tabs, no spaces at the end of a line, and a closing bracket lines up with the line that opened it.</p>

<h2 id="shapes">Shapes and kinds</h2>
<p>A shape is a value with named parts: <code>{ `node } /shape\ ( { `value 0^ } { `kids [/node\] } )</code>. Make one with <code>/make:`node\</code>, one block per part, and read a part with <code>{ `n } /get:`value\</code>.</p>
<p>Kinds hold exactly one of several types: <code>{ `item } /kinds\ ( { `num 0^ } { `word "" } )</code>. Make one with <code>/make:`item.num\</code> and handle it with <code>/match\</code>. Every kind needs its own branch.</p>
<p><code>{ `text } /drop\</code> at the top level also gives back the memory of a text that no other name uses.</p>
<p><code>/carry:`x\</code> can carry any number of values; <code>/carry:`x>`b\</code> gives <code>`b</code> after the loop. <code>{ a } { b } /both\</code> is "and", <code>/any\</code> is "or".</p>
<p><code>{ "other.cqs" } /join.file\</code> at the top level brings in the functions, shapes and kinds of another file. A joined file may only hold definitions, must be inside the folder of the main file, and files may not join each other in a circle.</p>
<p>An empty list is written with its type: <code>{ [/node\] } /none\</code>. A leaf of a tree has one.</p>
<p>A function may call itself if it states a depth limit, <code>/def:`sum:100^\</code>, and starts with its result type, <code>{ 0^ } /gives\</code>. Going past the limit stops the program with an error. The limit is at most 10000.</p>
<p>A branch can give a value: <code>{ condition } /pick\ ( { a } /give\ ) /else\ ( { b } /give\ )</code>. Both sides are required and give the same type. <code>/match\</code> branches can give a value in the same way.</p>
<p>A text cannot hold a quote or a line break, so two commands give them: <code>{ } /quote\</code> and <code>{ } /line\</code>.</p>
<p><code>{ text } { from } { set } /skip:to\</code> gives the first position at or after <code>from</code> that holds a character of the set, or the length of the text. <code>{ "a.txt" } /file.each:`line\ ( ... )</code> reads a file one line at a time.</p>
<p><code>{ condition } { `a 0^ } { `b [0^] } /while.carry\</code> repeats while the condition is <code>?1</code>, at most a billion rounds. <code>{ "a.txt" } { `a 0^ } { `b [0^] } /file.carry:`line\</code> carries two values through the lines of a file.</p>
<p>Two values can travel through a list: <code>{ list } { `a 0^ } { `b [0^] } /carry:`x\</code>. The body ends with <code>{ new a } { new b } /next\</code>, and the result is the second value.</p>

<h2 id="speed">Speed: the compiler</h2>
<p><code>chyls file.cqs --run</code> checks the program, compiles all of it to machine code, then runs it. There is no interpreter.</p>

<h2 id="errors">Errors</h2>
<p>couqs shows every error it finds in a phase at once, and runs nothing until the file is clean. The phases are: characters and indentation, then structure, then types and names.</p>
@@code:err_indent@@
@@out:err_indent@@
<p>Every error has the same five labels: <code>WHERE</code> (line and column), <code>WRONG</code> (what is there), <code>WHY</code> (the rule it breaks), <code>MISSING</code> (what should be there) and <code>FIX</code> (what to do).</p>

<h2 id="reference">Reference</h2>
<div class="tablewrap"><table>
<tr><th>Command</th><th>Takes</th><th>Does</th></tr>
<tr><td>/print\</td><td>1 block</td><td>prints the value</td></tr>
<tr><td>{ } /nl\</td><td>an empty block</td><td>prints a new line</td></tr>
<tr><td>/read\</td><td>prompt, example</td><td>reads a line; the example sets the type</td></tr>
<tr><td>/+\ /-\ /*\ /%\</td><td>2 blocks</td><td>add, subtract, multiply, divide (+ joins texts)</td></tr>
<tr><td>/=\ />>\ /&lt;&lt;\</td><td>2 blocks</td><td>equal, greater, smaller: gives ?1 or ?0</td></tr>
<tr><td>/!\</td><td>1 block</td><td>flips ?1 and ?0</td></tr>
<tr><td>/as:int\ /as:dec\ /as:text\</td><td>1 block</td><td>converts to a whole number (decimals are cut: 3.9 becomes 3), a decimal or a text</td></tr>
<tr><td>/list\</td><td>1 block, values</td><td>makes a list</td></tr>
<tr><td>/at\</td><td>list, position</td><td>item at a position (from 0)</td></tr>
<tr><td>/len\</td><td>text or list</td><td>number of characters or items</td></tr>
<tr><td>/part\</td><td>text or list, start, count</td><td>a part of it (positions from 0)</td></tr>
<tr><td>/has\</td><td>text, text</td><td>?1 if the first contains the second</td></tr>
<tr><td>/up\ /low\ /trim\</td><td>1 text</td><td>upper case, lower case, spaces around removed</td></tr>
<tr><td>/split\</td><td>text, separator</td><td>a list of texts</td></tr>
<tr><td>/join\</td><td>list of texts, separator</td><td>one text</td></tr>
<tr><td>/add\</td><td>list, value</td><td>a new list with the value at the end</td></tr>
<tr><td>/range\</td><td>first, last</td><td>the list of whole numbers from first to last</td></tr>
<tr><td>/abs\ /sqrt\</td><td>1 number (sqrt: a decimal)</td><td>absolute value, square root</td></tr>
<tr><td>/pow\ /min\ /max\</td><td>2 numbers, same type</td><td>power, smaller, bigger</td></tr>
<tr><td>{ } /time.now\</td><td>an empty block</td><td>seconds since 1 January 1970</td></tr>
<tr><td>/time.sleep\</td><td>milliseconds</td><td>waits</td></tr>
<tr><td>/random.int\</td><td>first, last</td><td>a random whole number, both ends included</td></tr>
<tr><td>/file.read\</td><td>a path</td><td>the text of the file</td></tr>
<tr><td>/file.write\</td><td>a path, a text</td><td>writes the text into the file</td></tr>
<tr><td>/`name&lt;-\</td><td>1 block</td><td>stores a value under a new name</td></tr>
<tr><td>/drop\</td><td>a name</td><td>removes a name (top level only)</td></tr>
<tr><td>/if\ ( ... )</td><td>1 block, ?1 or ?0</td><td>runs the body when true</td></tr>
<tr><td>/loop\ ( ... )</td><td>condition, maximum</td><td>repeats while true, at most maximum rounds</td></tr>
<tr><td>/repeat:`i\ ( ... )</td><td>a whole number</td><td>runs the body that many times; `i is the round, from 0</td></tr>
<tr><td>/each:`x\ ( ... )</td><td>a list</td><td>runs the body once per item; `x is the item</td></tr>
<tr><td>/fold:`acc:`x\ ( ... )</td><td>a list, a start value</td><td>goes through the list carrying a result in `acc; the body ends with /out\; gives the last result</td></tr>
<tr><td>/def:`name\ ( ... )</td><td>parameter blocks</td><td>defines a function</td></tr>
<tr><td>/out\</td><td>value, example</td><td>ends a function with its result</td></tr>
<tr><td>/`name\</td><td>its arguments</td><td>calls a function</td></tr>
</table></div>
</div></div></div>
"""

EN_ABOUT = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/about\</p>
<h1>About couqs.</h1>
<p><span class="stamp">born 14 December 2026</span><span class="stamp">v0.16</span><span class="stamp">built on Rust</span></p>
<p class="lead">couqs was born on 14 December 2026, from one idea: a language whose syntax is short, but which insists.</p>

<h2>Why</h2>
<p>Most languages let you write almost anything and tell you, later, that it was wrong. couqs goes the other way. If a piece of code does not fit, it does not run. The price is strictness. The gain is that what runs is what you meant.</p>

<h2>What guides it</h2>
<ul>
<li><b>Short, but exact.</b> One shape for every command: data first, then <code>/command\</code>.</li>
<li><b>Strict, not forgiving.</b> Exact indentation, no mixed types, no names reused, no loops without a limit.</li>
<li><b>Errors are part of the language.</b> Every error says where, what, why, what is missing and how to fix it.</li>
<li><b>Small core, grown slowly.</b> Things are added when the language needs them, not before.</li>
<li><b>Built on Rust, aiming at Rust's level.</b> The checker, the compiler and the language server are written in Rust. The compiler uses the Cranelift library. The goal is a language as safe, fast, light and memory-frugal as Rust, with a shorter syntax.</li>
</ul>

<h2>What it is not, yet</h2>
<p>couqs is not as fast as Rust, C or C++ today. Version 0.16 compiles every program to machine code, but commands on texts and lists still call a run-time library. Reaching that speed is the direction, not something we have done. The plan is on the <a href="https://github.com/MISYI-qh/couqs/blob/main/docs/ROADMAP.md">roadmap</a>.</p>

<h2>Open source</h2>
<p>The code is on GitHub: <a href="https://github.com/MISYI-qh/couqs">MISYI-qh/couqs</a>. Bugs, questions and ideas go in <a href="https://github.com/MISYI-qh/couqs/issues">Issues</a>.</p>

<h2>Who makes it</h2>
<p>couqs is made by Misyi. <a href="@@u:misyi@@">More about Misyi</a>.</p>
</div></div></div>
"""

EN_MISYI = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/misyi\</p>
<h1>Made by Misyi.</h1>
<p class="lead">couqs is a Misyi project.</p>
<p>Misyi is the company behind couqs. Its website is <a href="https://misyi.my.id">misyi.my.id</a>.</p>
<h2>Founder</h2>
<p>Misyi was founded by <b>Faqih Musyaffa</b>.</p>
<h2>In the open</h2>
<p>couqs is developed in public on GitHub, under the account <a href="https://github.com/MISYI-qh">MISYI-qh</a>: <a href="https://github.com/MISYI-qh/couqs">github.com/MISYI-qh/couqs</a>.</p>
<p><a href="@@u:about@@">About couqs</a></p>
</div></div></div>
"""

EN_PRIVACY = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/privacy\</p>
<h1>Privacy.</h1>
<p class="small">Last updated 14 December 2026.</p>
<p class="lead">The short version: couqs.my.id has no cookies, no analytics, no ads and no accounts. The couqs programs run on your computer and send nothing anywhere.</p>

<h2>This website</h2>
<p>couqs.my.id is a set of plain pages. We do not collect personal information through it, and we do not run trackers. The only script on the pages makes the "copy" buttons work and highlights your system on the install page. It stores nothing.</p>
<p>The company that hosts the site may keep ordinary server logs (such as IP address, time and page requested) to run and protect the service. Those logs are theirs, and their own policy applies.</p>

<h2>The programs</h2>
<p><code>chyls</code>, <code>chyls-lsp</code> and the editor plugins run locally. They do not connect to the internet and have no telemetry. Your <code>.cqs</code> files stay on your computer.</p>
<p>The install scripts download files from GitHub Releases. When you use them, GitHub sees the download, under GitHub's own policies.</p>

<h2>Links to other sites</h2>
<p>We link to GitHub and to misyi.my.id. We are not responsible for what those sites do.</p>

<h2>Changes</h2>
<p>If this policy changes, the new version is posted here with a new date.</p>

<h2>Contact</h2>
<p>Questions: open an issue at <a href="https://github.com/MISYI-qh/couqs/issues">github.com/MISYI-qh/couqs/issues</a> or visit <a href="https://misyi.my.id">misyi.my.id</a>.</p>
</div></div></div>
"""

EN_TERMS = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/terms\</p>
<h1>Terms.</h1>
<p class="small">Last updated 14 December 2026.</p>

<h2>Use</h2>
<p>You may use couqs.my.id and the couqs programs for anything lawful. The programs and this website are provided "as is", without any warranty. Use them at your own risk.</p>

<h2>An early version</h2>
<p>couqs is at version 0.16. Syntax, commands and error messages can change between versions, and things may break.</p>

<h2>Source code</h2>
<p>The source code is published on GitHub at <a href="https://github.com/MISYI-qh/couqs">MISYI-qh/couqs</a>. It is released under the <a href="https://www.apache.org/licenses/LICENSE-2.0">Apache License 2.0</a>; the full text is in the <code>LICENSE</code> file of the repository. Copyright 2026 Faqih Musyaffa.</p>

<h2>Name and logo</h2>
<p>The name couqs and the couqs logo belong to Faqih Musyaffa (Misyi). Please do not present a modified version as the official couqs.</p>

<h2>Liability</h2>
<p>To the extent the law allows, Misyi is not liable for damage or loss that comes from using the website or the programs.</p>

<h2>Contact</h2>
<p>Questions: <a href="https://github.com/MISYI-qh/couqs/issues">GitHub Issues</a> or <a href="https://misyi.my.id">misyi.my.id</a>.</p>
</div></div></div>
"""

EN_404 = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/404\</p>
<h1>No such page.</h1>
<p class="lead">Nothing was found at this address. In couqs this would be an error, too.</p>
<p><a href="/">Back to the home page</a></p>
</div></div></div>
"""

EN_LLMS = """# couqs

> couqs (files end in .cqs) is a strict programming language with a small syntax, built on Rust. Born 14 December 2026. Made by Misyi (https://misyi.my.id), founded by Faqih Musyaffa. Copyright 2026 Faqih Musyaffa, Apache License 2.0.

couqs 0.16 compiles every program to machine code. Every command takes data first, then the command: `{ 5^ } { 3^ } /+\\ /print\\`. Indentation is exactly 4 spaces. Types never mix. A name can be created once. Errors say where, what, why, what is missing and how to fix it.

- [Install](https://www.couqs.my.id/install/): install scripts, downloads, editor plugins
- [Learn](https://www.couqs.my.id/learn/): how to use the language, with a command reference
- [About](https://www.couqs.my.id/about/): why couqs exists
- [Misyi](https://www.couqs.my.id/misyi/): who makes it
- [Source code](https://github.com/MISYI-qh/couqs) (Apache License 2.0)
- [Privacy](https://www.couqs.my.id/privacy/) and [Terms](https://www.couqs.my.id/terms/)
"""

# =====================================================================
# INDONESIAN
# =====================================================================
ID_HOME = r"""
<section class="hero"><div class="wrap cols">
  <div>
    <p class="tag">couqs.cqs · v0.16</p>
    <h1>Sintaks kecil.<br><span class="red">Tanpa menebak.</span></h1>
    <p class="lead">couqs adalah bahasa pemrograman yang dibangun di atas Rust. Sintaksnya pendek dan aturannya ketat: kalau tidak cocok, tidak jalan, dan error-nya memberi tahu kenapa.</p>
    @@cmd:install_unix@@
    <p class="small">Linux, macOS, Android (Termux). <a href="@@u:install@@">Windows, cara lain, dan editor</a></p>
  </div>
  <div>
    @@code:hello@@
    @@out:hello@@
  </div>
</div></section>

<section><div class="wrap">
  <p class="tag">/tujuan\</p>
  <h2>Aneh dengan sengaja.</h2>
  <p class="lead">couqs tidak mirip bahasa lain, dan itu pilihan. Setiap aturan yang aneh melayani satu tujuan: bahasa yang seaman, secepat, seringan, dan sehemat memori seperti Rust, dengan sintaks yang jauh lebih singkat.</p>
  <ul class="goals">
    <li><b>Aman</b><span>Nama lahir sekali, nilai tidak berubah, tipe tidak dicampur, loop selalu ada batasnya. Banyak jenis bug sama sekali tidak bisa ditulis. Dan dibangun di atas Rust.</span></li>
    <li><b>Cepat</b><span>Satu bentuk tetap untuk setiap perintah, dan tidak ada yang perlu ditebak saat program berjalan. Itulah yang memungkinkan kompiler mengubah program couqs menjadi kode mesin.</span></li>
    <li><b>Ringan, hemat</b><span>Nilai tidak berubah dan setiap nama punya cakupan yang jelas, jadi kompiler bisa tahu berapa lama suatu nilai hidup. Tidak perlu garbage collector.</span></li>
    <li><b>Singkat</b><span><code>{ 5^ } { 3^ } /+\ /print\</code>. Satu bentuk, tanpa basa-basi.</span></li>
  </ul>
  <p class="note">Targetnya setara Rust. Karena couqs dibangun di atas Rust, level itulah yang kami kejar. Ini target, bukan klaim: versi 0.16 mengompilasi semua program menjadi kode mesin, dan target itu belum tercapai.</p>
</div></section>

<section><div class="wrap">
  <p class="tag">/aturan\</p>
  <h2>Lima aturan, tanpa pengecualian.</h2>
  <ol class="rules">
    <li><div><h3>Data dulu, baru perintah.</h3>
      <p>Sebuah perintah mengambil tepat blok data yang ditulis tepat sebelum dirinya. Tidak lebih, tidak kurang.</p>
      <p class="ex"><code>{ 5^ } { 3^ } /+\ /print\</code></p></div></li>
    <li><div><h3>Empat spasi, tepat.</h3>
      <p>Indentasi adalah bagian dari sintaks: empat spasi per tingkat. Tiga spasi itu error. Tab itu error. Spasi sisa di akhir baris juga error.</p></div></li>
    <li><div><h3>Tipe tidak pernah dicampur.</h3>
      <p><code>5^</code> adalah bilangan bulat, <code>5.0^^</code> desimal, <code>"5"</code> teks. Menyandingkannya membuat program tidak jalan. Tidak ada konversi otomatis.</p></div></li>
    <li><div><h3>Sebuah nama lahir sekali.</h3>
      <p>Nilai tidak pernah berubah. Nama di tingkat paling atas, sekali dibuat, terkunci selama program berjalan, bahkan setelah kamu menghapusnya.</p>
      <p class="ex"><code>{ 5^ } /`age&lt;-\</code></p></div></li>
    <li><div><h3>Error menjelaskan dirinya sendiri.</h3>
      <p>Letaknya di mana, apa yang salah, kenapa, apa yang kurang, cara memperbaikinya. Semua error satu tahap muncul sekaligus, dan tidak ada yang jalan sampai semuanya beres.</p></div></li>
  </ol>
</div></section>

<section><div class="wrap cols wide-right">
  <div>
    <p class="tag">/error\</p>
    <h2>Error itu buku panduan kecil.</h2>
    <p>Ini error asli dari <code>chyls</code>, bukan contoh karangan. Lima label, selalu sama, selalu berurutan. Tanda panah menunjuk blok yang tepat. Pesan error couqs memakai bahasa Inggris.</p>
    <p><a href="@@u:learn@@#errors">Cara membaca error</a></p>
  </div>
  <div>
    @@code:err_mix@@
    @@out:err_mix@@
  </div>
</div></section>

<section><div class="wrap cols">
  <div>
    <p class="tag">/dimana\</p>
    <h2>Jalan di tempat kamu bekerja.</h2>
    <p>Linux, macOS, Windows, dan Android (Termux). iPhone belum.</p>
    <p>Warna untuk VS Code, Acode, Neovim, Helix, Zed, Emacs, dan Sublime Text. Error saat mengetik di editor mana pun yang mendukung LSP, lewat <code>chyls-lsp</code>.</p>
    <p><a href="@@u:install@@">Pasang couqs</a></p>
  </div>
  <div>
    <p class="tag">/status\</p>
    <h2>Jujur soal 0.16.</h2>
    <p>couqs 0.16 mengompilasi semua program menjadi kode mesin sebelum menjalankannya. Kompiler dan pustaka jalannya ditulis dengan Rust. Tidak ada penerjemah lagi.</p>
    <p>Lexer, parser, dan pemeriksa pertama sudah dibuat dengan bahasa couqs sendiri. Kompiler masih memakai versi Rust-nya.</p>
    <p>Perintah teks dan daftar masih memanggil pustaka jalan, jadi lebih lambat daripada kode angka. Setara Rust adalah tujuan, bukan klaim.</p>
    <p><a href="@@u:about@@">Tentang couqs</a> · <a href="@@u:learn@@">Belajar bahasanya</a></p>
  </div>
</div></section>
"""

ID_INSTALL = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/install\</p>
<h1>Pasang couqs.</h1>
<p>Kamu mendapat dua program: <code>chyls</code> (memeriksa dan menjalankan filemu) dan <code>chyls-lsp</code> (error langsung di editor). Pilih sistemmu.</p>

<div class="os" data-os="unix">
<h3>Linux, macOS, Android (Termux)</h3>
@@cmd:install_unix@@
<p class="small">Terpasang di <code>~/.local/bin</code> (di Termux: folder <code>bin</code> Termux). Tambahkan folder itu ke PATH kalau skripnya memintanya.</p>
</div>

<div class="os" data-os="windows">
<h3>Windows</h3>
@@cmd:install_win@@
<p class="small">Buka PowerShell. Terpasang di <code>%LOCALAPPDATA%\couqs\bin</code> dan ditambahkan ke PATH. Buka terminal baru setelahnya.</p>
</div>

<div class="os">
<h3>Dari kode sumber</h3>
@@cmd:src_clone@@
@@cmd:src_build@@
<p class="small">Perlu Rust. Programnya ada di <code>target/release/chyls</code>. Cargo mengunduh library Cranelift yang dipakai.</p>
</div>

<h2>Cek apakah berhasil</h2>
@@cmd:version@@
<p>Lalu simpan hello world dari <a href="@@u:home@@">halaman utama</a> sebagai <code>hello.cqs</code> dan jalankan:</p>
@@cmd:run@@

<h2>Unduhan</h2>
<p>Semua file ada di halaman <a href="https://github.com/MISYI-qh/couqs/releases/latest">rilis terbaru</a>.</p>
<div class="tablewrap"><table>
<tr><th>File</th><th>Untuk</th></tr>
<tr><td>couqs-x86_64-unknown-linux-gnu.tar.gz</td><td>Linux (64-bit)</td></tr>
<tr><td>couqs-aarch64-apple-darwin.tar.gz</td><td>macOS, Apple silicon</td></tr>
<tr><td>couqs-x86_64-apple-darwin.tar.gz</td><td>macOS, Intel</td></tr>
<tr><td>couqs-x86_64-pc-windows-msvc.zip</td><td>Windows (64-bit)</td></tr>
<tr><td>couqs-aarch64-linux-android.tar.gz</td><td>Android (Termux, ARM 64-bit)</td></tr>
</table></div>
<p class="small">iPhone belum didukung.</p>

<h2>Editor</h2>
<div class="tablewrap"><table>
<tr><th>Editor</th><th>Yang didapat</th><th>Caranya</th></tr>
<tr><td>VS Code</td><td>Warna, ikon logo, pengaturan 4 spasi, error langsung</td><td>Pasang <code>couqs-vscode.vsix</code> dari rilis (Extensions, Install from VSIX)</td></tr>
<tr><td>Acode</td><td>Warna dan logo couqs sebagai ikon file <code>.cqs</code></td><td>Pasang <code>couqs-acode.zip</code> sebagai plugin zip, lalu pilih Icon theme: couqs di pengaturan</td></tr>
<tr><td>Sublime Text, TextMate</td><td>Warna</td><td>Pakai <code>couqs.tmLanguage.json</code> dari rilis</td></tr>
<tr><td>Neovim, Helix, Emacs, Zed, Kate</td><td>Warna dan error langsung</td><td>Arahkan editor ke perintah <code>chyls-lsp</code>. Pengaturan tiap editor ada di <a href="https://github.com/MISYI-qh/couqs/blob/main/docs/EDITORS.md">docs/EDITORS.md</a></td></tr>
</table></div>

<h2>Menghapus</h2>
<p>Hapus <code>chyls</code> dan <code>chyls-lsp</code> dari folder tempat keduanya dipasang. Tidak ada hal lain yang diubah di komputermu, selain entri PATH di Windows.</p>
</div></div></div>
"""

ID_LEARN = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/belajar\</p>
<h1>Cara memakai couqs.</h1>
<p>Semua program di bawah dijalankan dengan <code>chyls</code> yang asli; keluaran yang kamu lihat adalah hasil cetaknya. Simpan salah satunya sebagai file <code>.cqs</code> lalu jalankan <code>chyls file.cqs --run</code>.</p>
<nav class="toc" aria-label="daftar isi"><ol>
<li><a href="#first">Program pertama</a></li><li><a href="#data">Data, lalu perintah</a></li><li><a href="#values">Nilai</a></li>
<li><a href="#names">Nama</a></li><li><a href="#math">Hitung dan banding</a></li><li><a href="#convert">Mengubah tipe</a></li><li><a href="#if">Memutuskan</a></li>
<li><a href="#loop">Mengulang</a></li><li><a href="#repeat">Menghitung</a></li><li><a href="#text">Teks</a></li><li><a href="#lists">Daftar</a></li><li><a href="#fold">Melipat</a></li><li><a href="#library">Pustaka</a></li><li><a href="#functions">Fungsi</a></li>
<li><a href="#io">Masukan dan keluaran</a></li><li><a href="#format">Komentar dan tata letak</a></li><li><a href="#shapes">Bentuk dan jenis</a></li><li><a href="#speed">Kecepatan</a></li><li><a href="#errors">Error</a></li><li><a href="#reference">Referensi</a></li></ol></nav>

<h2 id="first">Program pertama</h2>
@@code:hello@@
@@out:hello@@
<ul>
<li><code>';'</code> membuka setiap file. Tanda kutipnya ikut ditulis.</li>
<li><code>( ... )</code> berisi seluruh program.</li>
<li><code>{ "hello world" }</code> adalah satu blok data.</li>
<li><code>/print\</code> adalah perintah. Ia mencetak data tepat sebelumnya, tanpa baris baru.</li>
</ul>
<p>Indentasi empat spasi per tingkat. Baris yang membuka beberapa kurung dihitung sekali: <code>';' ( {</code> membuka satu tingkat, jadi teks di bawahnya menjorok empat spasi.</p>

<h2 id="data">Data, lalu perintah</h2>
<p>Data ditulis di dalam <code>{ }</code>. Perintah datang sesudahnya dan mengambil tepat blok yang ditulis tepat sebelum dirinya. Hasil sebuah perintah menjadi data untuk perintah berikutnya.</p>
@@code:data@@
@@out:data@@
<p>Blok, atau hasil, yang tidak dipakai siapa pun adalah error. <code>{ } /nl\</code> mencetak baris baru: perintah itu pun butuh blok (kosong).</p>

<h2 id="values">Nilai</h2>
@@code:values@@
@@out:values@@
<div class="tablewrap"><table>
<tr><th>Tulis</th><th>Artinya</th></tr>
<tr><td>5^</td><td>bilangan bulat</td></tr>
<tr><td>5.0^^</td><td>bilangan desimal</td></tr>
<tr><td>"text"</td><td>teks (tanpa tanda kutip ganda di dalamnya)</td></tr>
<tr><td>?1 dan ?0</td><td>benar dan salah</td></tr>
</table></div>
<p>Tanda setelah angka wajib: <code>5</code> saja itu error. Tipe tidak pernah dicampur dan tidak pernah diubah otomatis.</p>

<h2 id="names">Nama</h2>
@@code:names@@
@@out:names@@
<ul>
<li><code>{ 5^ } /`age&lt;-\</code> menyimpan nilai dengan sebuah nama. <code>{ `age }</code> membacanya.</li>
<li>Nama diawali backtick, lalu huruf kecil, lalu huruf kecil, angka, atau <code>_</code>.</li>
<li>Nilai tidak pernah berubah. Untuk "mengubah", buat nama baru.</li>
<li>Nama di tingkat paling atas hanya bisa dibuat sekali. <code>/drop\</code> menghapusnya, tapi namanya tetap terkunci.</li>
<li>Nama yang dibuat di dalam badan <code>( ... )</code> hanya ada di badan itu. Nama tidak boleh dibuat di dalam blok <code>{ }</code>.</li>
</ul>

<h2 id="math">Hitung dan banding</h2>
@@code:math@@
@@out:math@@
<p><code>/%\</code> adalah pembagian. Bilangan bulat dibagi menghasilkan bilangan bulat: 7 dibagi 2 adalah 3. <code>/+\</code> juga menyambung dua teks. <code>/=\</code> membandingkan kesamaan. <code>/!\</code> membalik benar dan salah. Kedua sisi sebuah operasi harus bertipe sama.</p>

<h2 id="convert">Mengubah tipe</h2>
@@code:convert@@
@@out:convert@@
<p>Tipe tidak pernah berubah sendiri, jadi kamu memintanya: <code>/as:int\</code>, <code>/as:dec\</code>, dan <code>/as:text\</code> mengubah nilai menjadi bilangan bulat, desimal, atau teks. Desimal menjadi bilangan bulat dengan membuang semua yang ada di belakang koma (3.9 menjadi 3). couqs tidak punya pembulatan: kalau butuh, hitung sendiri, misalnya tambahkan 0.7 dulu. Teks menjadi angka hanya kalau memang berisi angka: <code>"abc"</code> menghentikan program dengan error. Benar/salah hanya bisa menjadi teks, dan daftar tidak bisa diubah.</p>

<h2 id="if">Memutuskan</h2>
@@code:if@@
@@out:if@@
<p><code>/if\</code> tidak punya "else" (untuk memilih satu dari dua nilai ada <code>/pick\</code> dengan <code>/else\</code>). Kalau butuh kebalikannya, balik kondisinya dengan <code>/!\</code>:</p>
@@code:not@@
@@out:not@@

<h2 id="loop">Mengulang</h2>
@@code:loop@@
@@out:loop@@
<p><code>{ kondisi } { maksimum } /loop\ ( ... )</code>. Blok kondisi dihitung ulang di setiap putaran, jadi boleh berisi perintah, seperti <code>/read\</code> di atas. Maksimum wajib ada: loop yang bisa berjalan selamanya tidak ada di couqs. Di sini jawaban ketiga adalah <code>?0</code>, jadi berhenti. Isi loop hanya menjalankan perintah; tidak boleh membuat nama.</p>

<h2 id="repeat">Menghitung dan menelusuri daftar</h2>
@@code:repeat@@
@@out:repeat@@
<p><code>{ 3^ } /repeat:`i\ ( ... )</code> menjalankan isinya sebanyak itu, dan <code>`i</code> berisi nomor putaran, mulai dari 0. <code>{ `nums } /each:`x\ ( ... )</code> menjalankan isinya sekali untuk tiap isi daftar, dan <code>`x</code> berisi isi itu. Nama loop hanya ada di dalam isi loop, hanya bisa dibaca, dan tidak mengunci nama. Nama itu tidak boleh menutupi nama yang sudah ada, jadi loop bersarang harus memakai nama berbeda.</p>

<h2 id="text">Bekerja dengan teks</h2>
@@code:text@@
@@out:text@@
<ul>
<li><code>/len\</code> menghitung jumlah huruf sebuah teks, atau jumlah isi sebuah daftar. <code>{ teks } { mulai } { jumlah } /part\</code> mengambil sebagian. Posisi mulai dari 0 dan bagiannya harus tetap di dalam, kalau tidak program berhenti dengan error.</li>
<li><code>/has\</code> memberi tahu apakah sebuah teks memuat teks lain (<code>?1</code> atau <code>?0</code>). <code>/up\</code>, <code>/low\</code>, dan <code>/trim\</code> mengubah huruf jadi besar, kecil, atau membuang spasi di sekitar teks.</li>
<li><code>{ teks } { pemisah } /split\</code> memotong teks menjadi daftar teks. <code>{ daftar } { pemisah } /join\</code> menggabungkan daftar teks kembali menjadi satu teks.</li>
<li>Daftar tidak pernah berubah, jadi <code>{ daftar } { nilai } /add\</code> menghasilkan daftar baru dengan nilai itu di akhir. <code>/len\</code> dan <code>/part\</code> juga bekerja pada daftar.</li>
</ul>

<h2 id="lists">Daftar</h2>
@@code:list@@
@@out:list@@
<p>Semua nilai dalam daftar bertipe sama. Urutan mulai dari 0. Posisi di luar daftar menjadi error saat program berjalan.</p>

<h2 id="fold">Membawa hasil melewati sebuah daftar</h2>
@@code:fold@@
@@out:fold@@
<p><code>{ daftar } { awal } /fold:`acc:`x\ ( ... )</code> menelusuri sebuah daftar. Sebelum tiap putaran, <code>`acc</code> berisi hasil sementara (mula-mula nilai awal) dan <code>`x</code> berisi isi daftar saat itu. Isi fold diakhiri dengan <code>{ nilai baru } { contoh } /out\</code>, dan nilai itu menjadi <code>`acc</code> berikutnya. Setelah daftar habis, fold memberikan hasil terakhir, jadi bisa dicetak atau dipakai perintah berikutnya. Hasilnya selalu bertipe sama dengan nilai awal. Seperti nama loop lainnya, <code>`acc</code> dan <code>`x</code> hanya ada di dalam isi dan hanya bisa dibaca.</p>

<p><code>{ 1^ } { 5^ } /range\</code> membuat daftar bilangan bulat dari yang pertama sampai yang kedua, keduanya termasuk: <code>[1 2 3 4 5]</code>. Menelusuri range dengan /each, /fold, atau /carry tidak dibatasi. Range yang disimpan sebagai daftar paling banyak berisi 10 juta angka.</p>
@@code:sumrange@@
@@out:sumrange@@
<p>Fungsi boleh menerima daftar. Di blok parameter, tulis contoh satu isi di dalam kurung siku: <code>{ `xs [0^] }</code> adalah daftar bilangan bulat, <code>{ `names [""] }</code> daftar teks. Bentuk <code>[0^]</code> yang sama bisa dipakai setelah <code>/out\</code>, ketika fungsi atau fold memberikan hasil berupa daftar. Itu hanya tipe: tidak bisa dipakai sebagai nilai di tempat lain.</p>

<h2 id="library">Matematika, waktu, acak, dan file</h2>
@@code:stdmath@@
@@out:stdmath@@
<p><code>/abs\</code> nilai mutlak, <code>/pow\</code> pangkat (bilangan bulat butuh pangkat 0 atau lebih), <code>/sqrt\</code> akar kuadrat (menerima desimal, dan angka negatif menghentikan program dengan error), <code>/min\</code> dan <code>/max\</code> memilih yang lebih kecil atau lebih besar. Kedua sisi <code>/pow\ /min\ /max\</code> harus bertipe sama.</p>
@@code:world@@
@@out:world@@
<p>Perintah yang menyentuh dunia di luar program diberi awalan, supaya selalu terlihat: <code>{ lokasi } /file.read\</code> memberi isi sebuah file, <code>{ lokasi } { teks } /file.write\</code> menulis teks ke file, <code>{ } /time.now\</code> memberi jumlah detik sejak 1 Januari 1970, <code>{ 500^ } /time.sleep\</code> menunggu sekian milidetik, dan <code>{ 1^ } { 6^ } /random.int\</code> memberi bilangan bulat acak dari yang pertama sampai yang kedua, keduanya termasuk.</p>

<h2 id="functions">Fungsi</h2>
@@code:func@@
@@out:func@@
<p>Tiap parameter adalah blok berisi nama dan nilai contoh yang menentukan tipenya: <code>{ `x 0^ }</code>. Baris terakhir fungsi adalah <code>{ nilai } { contoh } /out\</code>: hasil dan tipenya. Panggil fungsi seperti perintah lain, dengan datanya lebih dulu.</p>
@@code:func2@@
@@out:func2@@
<p>Fungsi didefinisikan di tingkat paling atas, boleh memakai fungsi di atasnya. Fungsi hanya boleh memanggil dirinya sendiri kalau menulis batas kedalaman (lihat Bentuk dan jenis). Di dalam fungsi hanya parameter yang punya nama.</p>

<h2 id="io">Masukan dan keluaran</h2>
@@code:read@@
@@out:read@@
<p><code>/read\</code> menerima teks pertanyaan, lalu nilai contoh yang menentukan tipe jawabannya. Kalau yang diketik orang bertipe lain, program berhenti dengan error.</p>

<h2 id="format">Komentar dan tata letak</h2>
@@code:comment@@
@@out:comment@@
<p>Komentar dimulai dengan <code>'#'</code> dan berakhir di <code>'#'</code> berikutnya. Boleh lebih dari satu baris. Aturan tata letak: empat spasi per tingkat, tanpa tab, tanpa spasi di akhir baris, dan kurung penutup sejajar dengan baris yang membukanya.</p>

<h2 id="shapes">Bentuk dan jenis</h2>
<p>Bentuk adalah nilai dengan bagian bernama: <code>{ `node } /shape\ ( { `value 0^ } { `kids [/node\] } )</code>. Buat isinya dengan <code>/make:`node\</code>, satu blok per bagian, dan ambil bagiannya dengan <code>{ `n } /get:`value\</code>.</p>
<p>Jenis berisi tepat satu dari beberapa tipe: <code>{ `item } /kinds\ ( { `num 0^ } { `word "" } )</code>. Buat dengan <code>/make:`item.num\</code> dan tangani dengan <code>/match\</code>. Setiap jenis wajib punya cabang.</p>
<p><code>{ `teks } /drop\</code> di tingkat paling atas juga melepas memori teks yang tidak dipakai nama lain.</p>
<p><code>/carry:`x\</code> bisa membawa berapa pun nilai; <code>/carry:`x>`b\</code> menghasilkan <code>`b</code> setelah loop. <code>{ a } { b } /both\</code> berarti "dan", <code>/any\</code> berarti "atau".</p>
<p><code>{ "lain.cqs" } /join.file\</code> di tingkat paling atas membawa fungsi, bentuk, dan jenis dari file lain. File yang dibawa hanya boleh berisi definisi, harus berada di dalam folder file utama, dan file tidak boleh saling memanggil melingkar.</p>
<p>Daftar kosong ditulis bersama tipenya: <code>{ [/node\] } /none\</code>. Daun sebuah pohon memakainya.</p>
<p>Fungsi boleh memanggil dirinya sendiri kalau menulis batas kedalaman, <code>/def:`sum:100^\</code>, dan diawali tipe hasilnya, <code>{ 0^ } /gives\</code>. Melewati batas menghentikan program dengan error. Batasnya paling besar 10000.</p>
<p>Cabang bisa menghasilkan nilai: <code>{ kondisi } /pick\ ( { a } /give\ ) /else\ ( { b } /give\ )</code>. Kedua sisi wajib ada dan tipenya sama. Cabang <code>/match\</code> bisa menghasilkan nilai dengan cara yang sama.</p>
<p>Teks tidak bisa memuat tanda kutip atau baris baru, jadi ada dua perintah: <code>{ } /quote\</code> dan <code>{ } /line\</code>.</p>
<p><code>{ teks } { dari } { himpunan } /skip:to\</code> memberi posisi pertama mulai <code>dari</code> yang berisi salah satu karakter himpunan, atau panjang teks. <code>{ "a.txt" } /file.each:`line\ ( ... )</code> membaca file baris demi baris.</p>
<p><code>{ kondisi } { `a 0^ } { `b [0^] } /while.carry\</code> berulang selama kondisinya <code>?1</code>, paling banyak satu miliar putaran. <code>{ "a.txt" } { `a 0^ } { `b [0^] } /file.carry:`line\</code> membawa dua nilai menelusuri baris file.</p>
<p>Dua nilai bisa dibawa menelusuri daftar: <code>{ daftar } { `a 0^ } { `b [0^] } /carry:`x\</code>. Badannya diakhiri <code>{ a baru } { b baru } /next\</code>, dan hasilnya adalah nilai kedua.</p>

<h2 id="speed">Kecepatan: kompiler</h2>
<p><code>chyls file.cqs --run</code> memeriksa program, mengompilasi seluruhnya menjadi kode mesin, lalu menjalankannya. Tidak ada penerjemah.</p>

<h2 id="errors">Error</h2>
<p>couqs menampilkan semua error yang ditemukan dalam satu tahap sekaligus, dan tidak menjalankan apa pun sampai filenya bersih. Tahapnya: karakter dan indentasi, lalu struktur, lalu tipe dan nama.</p>
@@code:err_indent@@
@@out:err_indent@@
<p>Setiap error punya lima label yang sama: <code>WHERE</code> (baris dan kolom), <code>WRONG</code> (apa yang ada), <code>WHY</code> (aturan yang dilanggar), <code>MISSING</code> (apa yang seharusnya ada), dan <code>FIX</code> (apa yang harus dilakukan). Pesannya berbahasa Inggris.</p>

<h2 id="reference">Referensi</h2>
<div class="tablewrap"><table>
<tr><th>Perintah</th><th>Menerima</th><th>Fungsi</th></tr>
<tr><td>/print\</td><td>1 blok</td><td>mencetak nilai</td></tr>
<tr><td>{ } /nl\</td><td>blok kosong</td><td>mencetak baris baru</td></tr>
<tr><td>/read\</td><td>pertanyaan, contoh</td><td>membaca satu baris; contoh menentukan tipe</td></tr>
<tr><td>/+\ /-\ /*\ /%\</td><td>2 blok</td><td>tambah, kurang, kali, bagi (+ menyambung teks)</td></tr>
<tr><td>/=\ />>\ /&lt;&lt;\</td><td>2 blok</td><td>sama, lebih besar, lebih kecil: hasilnya ?1 atau ?0</td></tr>
<tr><td>/!\</td><td>1 blok</td><td>membalik ?1 dan ?0</td></tr>
<tr><td>/as:int\ /as:dec\ /as:text\</td><td>1 blok</td><td>mengubah menjadi bilangan bulat (desimal dipotong: 3.9 menjadi 3), desimal, atau teks</td></tr>
<tr><td>/list\</td><td>1 blok, nilai</td><td>membuat daftar</td></tr>
<tr><td>/at\</td><td>daftar, posisi</td><td>isi pada sebuah posisi (mulai dari 0)</td></tr>
<tr><td>/len\</td><td>teks atau daftar</td><td>jumlah huruf atau isi</td></tr>
<tr><td>/part\</td><td>teks atau daftar, mulai, jumlah</td><td>sebagiannya (posisi mulai dari 0)</td></tr>
<tr><td>/has\</td><td>teks, teks</td><td>?1 kalau yang pertama memuat yang kedua</td></tr>
<tr><td>/up\ /low\ /trim\</td><td>1 teks</td><td>huruf besar, huruf kecil, spasi di sekitar dibuang</td></tr>
<tr><td>/split\</td><td>teks, pemisah</td><td>daftar teks</td></tr>
<tr><td>/join\</td><td>daftar teks, pemisah</td><td>satu teks</td></tr>
<tr><td>/add\</td><td>daftar, nilai</td><td>daftar baru dengan nilai itu di akhir</td></tr>
<tr><td>/range\</td><td>awal, akhir</td><td>daftar bilangan bulat dari awal sampai akhir</td></tr>
<tr><td>/abs\ /sqrt\</td><td>1 angka (sqrt: desimal)</td><td>nilai mutlak, akar kuadrat</td></tr>
<tr><td>/pow\ /min\ /max\</td><td>2 angka, tipe sama</td><td>pangkat, yang lebih kecil, yang lebih besar</td></tr>
<tr><td>{ } /time.now\</td><td>blok kosong</td><td>detik sejak 1 Januari 1970</td></tr>
<tr><td>/time.sleep\</td><td>milidetik</td><td>menunggu</td></tr>
<tr><td>/random.int\</td><td>awal, akhir</td><td>bilangan bulat acak, kedua ujung termasuk</td></tr>
<tr><td>/file.read\</td><td>lokasi file</td><td>isi teks file</td></tr>
<tr><td>/file.write\</td><td>lokasi file, teks</td><td>menulis teks ke file</td></tr>
<tr><td>/`name&lt;-\</td><td>1 blok</td><td>menyimpan nilai dengan nama baru</td></tr>
<tr><td>/drop\</td><td>sebuah nama</td><td>menghapus nama (hanya di tingkat atas)</td></tr>
<tr><td>/if\ ( ... )</td><td>1 blok, ?1 atau ?0</td><td>menjalankan isinya kalau benar</td></tr>
<tr><td>/loop\ ( ... )</td><td>kondisi, maksimum</td><td>mengulang selama benar, paling banyak maksimum putaran</td></tr>
<tr><td>/repeat:`i\ ( ... )</td><td>bilangan bulat</td><td>menjalankan isinya sebanyak itu; `i adalah nomor putaran, mulai dari 0</td></tr>
<tr><td>/each:`x\ ( ... )</td><td>sebuah daftar</td><td>menjalankan isinya sekali per isi daftar; `x adalah isinya</td></tr>
<tr><td>/fold:`acc:`x\ ( ... )</td><td>sebuah daftar, nilai awal</td><td>menelusuri daftar sambil membawa hasil di `acc; isinya diakhiri /out\; memberi hasil terakhir</td></tr>
<tr><td>/def:`name\ ( ... )</td><td>blok parameter</td><td>mendefinisikan fungsi</td></tr>
<tr><td>/out\</td><td>nilai, contoh</td><td>mengakhiri fungsi dengan hasilnya</td></tr>
<tr><td>/`name\</td><td>argumennya</td><td>memanggil fungsi</td></tr>
</table></div>
</div></div></div>
"""

ID_ABOUT = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/tentang\</p>
<h1>Tentang couqs.</h1>
<p><span class="stamp">lahir 14 Desember 2026</span><span class="stamp">v0.16</span><span class="stamp">dibangun di atas Rust</span></p>
<p class="lead">couqs lahir pada 14 Desember 2026, dari satu gagasan: bahasa yang sintaksnya pendek, tapi tegas.</p>

<h2>Kenapa</h2>
<p>Kebanyakan bahasa membiarkan kamu menulis hampir apa saja dan baru belakangan bilang bahwa itu salah. couqs sebaliknya. Kalau sepotong kode tidak cocok, ia tidak jalan. Harganya adalah ketegasan. Hasilnya, yang berjalan adalah yang kamu maksud.</p>

<h2>Yang menjadi pegangan</h2>
<ul>
<li><b>Pendek, tapi tepat.</b> Satu bentuk untuk setiap perintah: data dulu, baru <code>/perintah\</code>.</li>
<li><b>Ketat, bukan memaklumi.</b> Indentasi tepat, tipe tidak dicampur, nama tidak dipakai ulang, tidak ada loop tanpa batas.</li>
<li><b>Error adalah bagian dari bahasa.</b> Setiap error menyebut di mana, apa, kenapa, apa yang kurang, dan cara memperbaikinya.</li>
<li><b>Inti kecil, tumbuh pelan.</b> Sesuatu ditambahkan ketika bahasanya membutuhkan, bukan sebelumnya.</li>
<li><b>Dibangun di atas Rust, menargetkan level Rust.</b> Pemeriksa, kompiler, dan language server ditulis dengan Rust. Kompilernya memakai library Cranelift. Tujuannya bahasa yang seaman, secepat, seringan, dan sehemat memori seperti Rust, dengan sintaks yang lebih singkat.</li>
</ul>

<h2>Yang belum</h2>
<p>couqs belum secepat Rust, C, atau C++. Versi 0.16 mengompilasi semua program menjadi kode mesin, tapi perintah teks dan daftar masih memanggil pustaka jalan. Mencapai kecepatan itu adalah arah kami, belum sesuatu yang sudah tercapai. Rencananya ada di <a href="https://github.com/MISYI-qh/couqs/blob/main/docs/ROADMAP.md">roadmap</a>.</p>

<h2>Sumber terbuka</h2>
<p>Kodenya ada di GitHub: <a href="https://github.com/MISYI-qh/couqs">MISYI-qh/couqs</a>. Bug, pertanyaan, dan gagasan ditulis di <a href="https://github.com/MISYI-qh/couqs/issues">Issues</a>.</p>

<h2>Siapa yang membuat</h2>
<p>couqs dibuat oleh Misyi. <a href="@@u:misyi@@">Selengkapnya tentang Misyi</a>.</p>
</div></div></div>
"""

ID_MISYI = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/misyi\</p>
<h1>Dibuat oleh Misyi.</h1>
<p class="lead">couqs adalah proyek Misyi.</p>
<p>Misyi adalah perusahaan di balik couqs. Situsnya <a href="https://misyi.my.id">misyi.my.id</a>.</p>
<h2>Pendiri</h2>
<p>Misyi didirikan oleh <b>Faqih Musyaffa</b>.</p>
<h2>Terbuka</h2>
<p>couqs dikembangkan secara terbuka di GitHub, di bawah akun <a href="https://github.com/MISYI-qh">MISYI-qh</a>: <a href="https://github.com/MISYI-qh/couqs">github.com/MISYI-qh/couqs</a>.</p>
<p><a href="@@u:about@@">Tentang couqs</a></p>
</div></div></div>
"""

ID_PRIVACY = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/privasi\</p>
<h1>Kebijakan privasi.</h1>
<p class="small">Terakhir diperbarui 14 Desember 2026.</p>
<p class="lead">Singkatnya: couqs.my.id tidak memakai cookie, analitik, iklan, atau akun. Program couqs berjalan di komputermu dan tidak mengirim apa pun ke mana pun.</p>

<h2>Situs ini</h2>
<p>couqs.my.id adalah kumpulan halaman biasa. Kami tidak mengumpulkan data pribadi lewat situs ini, dan kami tidak memasang pelacak. Satu-satunya skrip di halaman hanya membuat tombol "salin" berfungsi dan menandai sistem yang kamu pakai di halaman instalasi. Skrip itu tidak menyimpan apa pun.</p>
<p>Perusahaan penyedia hosting situs ini mungkin menyimpan log server biasa (seperti alamat IP, waktu, dan halaman yang diminta) untuk menjalankan dan melindungi layanannya. Log itu milik mereka, dan kebijakan mereka yang berlaku.</p>

<h2>Program-programnya</h2>
<p><code>chyls</code>, <code>chyls-lsp</code>, dan plugin editor berjalan secara lokal. Semuanya tidak terhubung ke internet dan tidak punya telemetri. File <code>.cqs</code>-mu tetap di komputermu.</p>
<p>Skrip instalasi mengunduh file dari GitHub Releases. Saat kamu memakainya, GitHub melihat unduhan itu, sesuai kebijakan GitHub sendiri.</p>

<h2>Tautan ke situs lain</h2>
<p>Kami menautkan ke GitHub dan misyi.my.id. Kami tidak bertanggung jawab atas apa yang dilakukan situs-situs itu.</p>

<h2>Perubahan</h2>
<p>Kalau kebijakan ini berubah, versi baru dipasang di sini dengan tanggal baru.</p>

<h2>Kontak</h2>
<p>Pertanyaan: buka issue di <a href="https://github.com/MISYI-qh/couqs/issues">github.com/MISYI-qh/couqs/issues</a> atau kunjungi <a href="https://misyi.my.id">misyi.my.id</a>.</p>
</div></div></div>
"""

ID_TERMS = r"""
<div class="page"><div class="wrap"><div class="prose">
<p class="tag">/ketentuan\</p>
<h1>Ketentuan.</h1>
<p class="small">Terakhir diperbarui 14 Desember 2026.</p>

<h2>Penggunaan</h2>
<p>Kamu boleh memakai couqs.my.id dan program couqs untuk keperluan apa pun yang sah. Program dan situs ini disediakan "apa adanya", tanpa jaminan apa pun. Pakailah dengan risiko sendiri.</p>

<h2>Versi awal</h2>
<p>couqs masih versi 0.16. Sintaks, perintah, dan pesan error bisa berubah antarversi, dan sesuatu bisa rusak.</p>

<h2>Kode sumber</h2>
<p>Kode sumbernya diterbitkan di GitHub: <a href="https://github.com/MISYI-qh/couqs">MISYI-qh/couqs</a>. Kode itu dirilis dengan <a href="https://www.apache.org/licenses/LICENSE-2.0">Apache License 2.0</a>; teks lengkapnya ada di file <code>LICENSE</code> di repositori. Hak cipta 2026 Faqih Musyaffa.</p>

<h2>Nama dan logo</h2>
<p>Nama couqs dan logo couqs milik Faqih Musyaffa (Misyi). Mohon jangan menampilkan versi yang sudah diubah sebagai couqs yang resmi.</p>

<h2>Tanggung jawab</h2>
<p>Sejauh diizinkan hukum, Misyi tidak bertanggung jawab atas kerugian atau kehilangan yang timbul dari penggunaan situs atau program ini.</p>

<h2>Kontak</h2>
<p>Pertanyaan: <a href="https://github.com/MISYI-qh/couqs/issues">GitHub Issues</a> atau <a href="https://misyi.my.id">misyi.my.id</a>.</p>
</div></div></div>
"""

T = {
    "en": {
        "ui": {"skip": "Skip to content", "output": "output", "copy": "copy", "copied": "copied"},
        "cmds": {
            "install_unix": {"text": "curl -fsSL https://raw.githubusercontent.com/MISYI-qh/couqs/main/scripts/install.sh | sh"},
            "install_win": {"text": "irm https://raw.githubusercontent.com/MISYI-qh/couqs/main/scripts/install.ps1 | iex", "ps": True},
            "src_clone": {"text": "git clone https://github.com/MISYI-qh/couqs && cd couqs"},
            "src_build": {"text": "cargo build --release"},
            "version": {"text": "chyls --version"},
            "run": {"text": "chyls hello.cqs --run"},
        },
        "foot": {
            "tagline": "A strict language with a small syntax, built on Rust.",
            "born": "Born 14 December 2026 · made by Misyi",
            "copyright": "Copyright 2026 Faqih Musyaffa · Apache License 2.0",
            "site": "site", "legal": "legal", "elsewhere": "elsewhere",
            "privacy": "/privacy\\", "terms": "/terms\\",
        },
        "pages": {
            "home": {"title": "couqs: small syntax, no guessing", "desc": "couqs is a strict programming language with a small syntax, built on Rust. If something does not fit, it does not run, and the error tells you why.", "body": EN_HOME},
            "install": {"title": "Install", "desc": "Install couqs on Linux, macOS, Windows and Android, and set up your editor.", "body": EN_INSTALL},
            "learn": {"title": "Learn", "desc": "How to use couqs: data and commands, names, math, if, loops, lists, functions, input, and errors, with a command reference.", "body": EN_LEARN},
            "about": {"title": "About", "desc": "couqs was born on 14 December 2026: a language with a short syntax that insists. Why it exists and where it is going.", "body": EN_ABOUT},
            "misyi": {"title": "Made by Misyi", "desc": "couqs is made by Misyi, founded by Faqih Musyaffa.", "body": EN_MISYI},
            "privacy": {"title": "Privacy", "desc": "couqs.my.id has no cookies, no analytics and no accounts. The couqs programs run locally and send nothing.", "body": EN_PRIVACY},
            "terms": {"title": "Terms", "desc": "Terms for using couqs.my.id and the couqs programs.", "body": EN_TERMS},
        },
        "notfound": EN_404,
        "llms": EN_LLMS,
    },
    "id": {
        "ui": {"skip": "Lompat ke isi", "output": "keluaran", "copy": "salin", "copied": "tersalin"},
        "cmds": None,  # filled below (same commands)
        "foot": {
            "tagline": "Bahasa yang ketat dengan sintaks kecil, dibangun di atas Rust.",
            "born": "Lahir 14 Desember 2026 · dibuat oleh Misyi",
            "copyright": "Hak cipta 2026 Faqih Musyaffa · Apache License 2.0",
            "site": "situs", "legal": "legal", "elsewhere": "tempat lain",
            "privacy": "/privasi\\", "terms": "/ketentuan\\",
        },
        "pages": {
            "home": {"title": "couqs: sintaks kecil, tanpa menebak", "desc": "couqs adalah bahasa pemrograman yang ketat dengan sintaks kecil, dibangun di atas Rust. Kalau tidak cocok, tidak jalan, dan error-nya memberi tahu kenapa.", "body": ID_HOME},
            "install": {"title": "Pasang", "desc": "Pasang couqs di Linux, macOS, Windows, dan Android, lalu atur editormu.", "body": ID_INSTALL},
            "learn": {"title": "Belajar", "desc": "Cara memakai couqs: data dan perintah, nama, hitungan, if, loop, daftar, fungsi, masukan, dan error, lengkap dengan referensi perintah.", "body": ID_LEARN},
            "about": {"title": "Tentang", "desc": "couqs lahir pada 14 Desember 2026: bahasa dengan sintaks pendek yang tegas. Kenapa ia ada dan ke mana arahnya.", "body": ID_ABOUT},
            "misyi": {"title": "Dibuat oleh Misyi", "desc": "couqs dibuat oleh Misyi, didirikan oleh Faqih Musyaffa.", "body": ID_MISYI},
            "privacy": {"title": "Privasi", "desc": "couqs.my.id tanpa cookie, analitik, dan akun. Program couqs berjalan lokal dan tidak mengirim apa pun.", "body": ID_PRIVACY},
            "terms": {"title": "Ketentuan", "desc": "Ketentuan memakai couqs.my.id dan program couqs.", "body": ID_TERMS},
        },
    },
}
T["id"]["cmds"] = T["en"]["cmds"]
# Indonesian slugs stay the same as English ones (/id/install/, /id/learn/ ...), so links stay simple.
