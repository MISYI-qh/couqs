#!/usr/bin/env python3
"""Builds the couqs.my.id website into website/public (plain static files).

Samples are run with the real `chyls` binary so the outputs on the site are
always what the language really prints. If the binary is not found, the
outputs cached in samples.json are used.

    python3 website/build.py            (from the repository root)
"""
import html, json, os, re, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OUT = os.path.join(HERE, "public")
# The main address. Vercel sends couqs.my.id to www.couqs.my.id, so www is the canonical host.
# If you flip that redirect in Vercel (Domains), change this line to "https://couqs.my.id".
SITE = "https://www.couqs.my.id"
GITHUB = "https://github.com/MISYI-qh/couqs"
MISYI = "https://misyi.my.id"
BORN = "2026-12-14"

sys.path.insert(0, HERE)
from content import SAMPLES, T, PAGES, SLUGS  # noqa: E402


# ---------- running samples ----------
def find_chyls():
    for p in (os.environ.get("CHYLS"), os.path.join(ROOT, "target/release/chyls"), shutil.which("chyls")):
        if p and os.path.exists(p):
            return os.path.abspath(p)
    return None


def run_samples():
    cache_path = os.path.join(HERE, "samples.json")
    cache = json.load(open(cache_path)) if os.path.exists(cache_path) else {}
    chyls = find_chyls()
    out = {}
    scratch = tempfile.mkdtemp()
    for key, s in SAMPLES.items():
        if chyls is None:
            if key not in cache:
                sys.exit("no chyls binary and no cached output for sample " + key)
            out[key] = cache[key]
            continue
        tmp = os.path.join(HERE, "_sample.cqs")
        open(tmp, "w").write(s["code"])
        args = [chyls, tmp] + (["--run"] if s["kind"] == "run" else [])
        r = subprocess.run(args, input=s.get("stdin", ""), capture_output=True, text=True, timeout=20, cwd=scratch)
        os.remove(tmp)
        text = r.stdout if s["kind"] == "run" and r.returncode == 0 else r.stderr
        text = text.replace(tmp, "program.cqs")
        out[key] = {"out": text, "code": r.returncode}
        if s["kind"] == "run" and r.returncode != 0:
            sys.exit("sample %s failed:\n%s" % (key, r.stderr))
        if s["kind"] == "check" and r.returncode == 0 and s.get("expect_error", True):
            sys.exit("sample %s should have failed" % key)
    json.dump(out, open(cache_path, "w"), indent=1)
    return out


# ---------- highlighting ----------
TOK = re.compile(r"""
  (?P<comment>'\#'.*?'\#')
 |(?P<start>';')
 |(?P<string>"[^"\n]*")
 |(?P<cmd>/[^\s\\]+\\)
 |(?P<float>-?\d+\.\d+\^\^)
 |(?P<int>-?\d+\^)
 |(?P<bool>\?[01])
 |(?P<name>`[a-z][a-z0-9_]*)
 |(?P<br>[(){}\[\]])
""", re.X)


def cmd_class(c):
    n = c[1:-1]
    if n in ("if", "loop", "drop", "out") or n.startswith(("def:", "repeat:", "each:", "fold:")):
        return "k"
    if n in ("print", "nl", "read", "list", "at", "as:int", "as:dec", "as:text",
             "len", "part", "has", "up", "low", "trim", "split", "join", "add", "abs", "pow", "sqrt", "min", "max",
             "time.now", "time.sleep", "random.int", "file.read", "file.write", "range", "shape", "kinds", "match", "none", "gives", "pick", "else", "give", "quote", "line", "next", "skip:to", "while.carry", "both", "any", "join.file") or n.startswith(("make:", "get:", "carry:", "file.each:", "file.carry:")):
        return "c"
    if n in ("+", "-", "*", "%", "=", ">>", "<<", "!"):
        return "o"
    return "f"


def hl_line(line):
    out, pos = [], 0
    for m in TOK.finditer(line):
        out.append(html.escape(line[pos:m.start()]))
        kind, text = m.lastgroup, m.group()
        cls = {"comment": "m", "start": "k", "string": "s", "float": "n", "int": "n",
               "bool": "b", "name": "v", "br": "p"}.get(kind)
        if kind == "cmd":
            cls = cmd_class(text)
        out.append('<span class="%s">%s</span>' % (cls, html.escape(text)))
        pos = m.end()
    out.append(html.escape(line[pos:]))
    return "".join(out)


def code_block(code, cap="program.cqs"):
    lines = code.strip("\n").split("\n")
    body = "".join('<span class="l">%s</span>' % (hl_line(l) or " ") for l in lines)
    return ('<div class="code"><div class="cap"><span>%s</span><span>couqs</span></div>'
            '<pre><code>%s</code></pre></div>' % (html.escape(cap), body))


def term_block(cmd, text, lang_label="output"):
    text = text.rstrip("\n")
    esc = html.escape(text)
    esc = re.sub(r"(/ERROR [A-Z0-9]+\\)", r'<span class="e">\1</span>', esc)
    esc = re.sub(r"(\\END/)", r'<span class="e">\1</span>', esc)
    esc = re.sub(r"^(WHERE|WRONG|WHY|MISSING|FIX)( *:)", r'<span class="d">\1\2</span>', esc, flags=re.M)
    return ('<div class="term"><div class="cap"><span>$ %s</span><span>%s</span></div>'
            '<pre><code>%s</code></pre></div>' % (html.escape(cmd), lang_label, esc))


def cmd_box(text, label, done, ps=False):
    return ('<div class="cmd%s"><code>%s</code><button type="button" data-done="%s">%s</button></div>'
            % (" ps" if ps else "", html.escape(text), html.escape(done), html.escape(label)))


# ---------- templating ----------
def url(lang, slug):
    base = "/id" if lang == "id" else ""
    return base + "/" + (SLUGS[slug] + "/" if SLUGS[slug] else "")


def render_body(lang, page, outs):
    body = T[lang]["pages"][page]["body"]

    def sub(m):
        kind, arg = m.group(1), m.group(2)
        if kind == "code":
            return code_block(SAMPLES[arg]["code"], SAMPLES[arg].get("cap", "program.cqs"))
        if kind == "out":
            s = SAMPLES[arg]
            cmd = "chyls " + s.get("cap", "program.cqs") + (" --run" if s["kind"] == "run" else "")
            return term_block(cmd, outs[arg]["out"], T[lang]["ui"]["output"])
        if kind == "cmd":
            c = T[lang]["cmds"][arg]
            return cmd_box(c["text"], T[lang]["ui"]["copy"], T[lang]["ui"]["copied"], c.get("ps", False))
        if kind == "u":
            return url(lang, arg)
        raise KeyError(kind)

    return re.sub(r"@@(code|out|cmd|u):([a-z0-9_]+)@@", sub, body)


QSVG = open(os.path.join(HERE, "assets", "q-logo-source.svg")).read()


def layout(lang, page, body):
    ui = T[lang]["ui"]
    meta = T[lang]["pages"][page]
    path = url(lang, page)
    other = "en" if lang == "id" else "id"
    title = meta["title"] if page == "home" else meta["title"] + " · couqs"
    canon = SITE + path
    nav = ""
    for slug in ("install", "learn", "about", "misyi"):
        cur = ' aria-current="page"' if slug == page else ""
        nav += '<a href="%s"%s>/%s\\</a>' % (url(lang, slug), cur, slug)
    langsw = ('<span class="lang"><b>%s</b> · <a href="%s" hreflang="%s" lang="%s">%s</a></span>'
              % (lang.upper(), url(other, page), other, other, other.upper()))
    foot = T[lang]["foot"]
    ld = {
        "@context": "https://schema.org", "@type": "WebSite", "name": "couqs", "url": SITE + "/",
        "description": T[lang]["pages"]["home"]["desc"], "inLanguage": lang,
        "publisher": {"@type": "Organization", "name": "Misyi", "url": MISYI},
    }
    return """<!doctype html>
<html lang="%(lang)s">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>%(title)s</title>
<meta name="description" content="%(desc)s">
<link rel="canonical" href="%(canon)s">
<link rel="alternate" hreflang="en" href="%(en)s">
<link rel="alternate" hreflang="id" href="%(id)s">
<link rel="alternate" hreflang="x-default" href="%(en)s">
<meta property="og:type" content="website">
<meta property="og:site_name" content="couqs">
<meta property="og:title" content="%(title)s">
<meta property="og:description" content="%(desc)s">
<meta property="og:url" content="%(canon)s">
<meta property="og:image" content="%(site)s/assets/og.png">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#efece4" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#121212" media="(prefers-color-scheme: dark)">
<link rel="icon" href="/assets/favicon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="/assets/apple-touch-icon.png">
<link rel="manifest" href="/site.webmanifest">
<link rel="stylesheet" href="/assets/style.css">
<script type="application/ld+json">%(ld)s</script>
</head>
<body>
<a class="skip" href="#main">%(skip)s</a>
<header class="top"><div class="wrap">
<a class="brand" href="%(home)s" aria-label="couqs">%(q)s<span>couqs.cqs</span></a>
<nav class="nav" aria-label="main">%(nav)s</nav>
%(langsw)s
</div></header>
<main id="main">
%(body)s
</main>
<footer class="foot"><div class="wrap">
<div><div class="q">%(q)s</div><p>%(tagline)s</p><p class="small">%(born)s</p><p class="small">%(copy)s</p></div>
<div><h4>%(h_site)s</h4><ul>
<li><a href="%(u_install)s">/install\\</a></li><li><a href="%(u_learn)s">/learn\\</a></li><li><a href="%(u_about)s">/about\\</a></li><li><a href="%(u_misyi)s">/misyi\\</a></li></ul></div>
<div><h4>%(h_legal)s</h4><ul>
<li><a href="%(u_privacy)s">%(l_privacy)s</a></li><li><a href="%(u_terms)s">%(l_terms)s</a></li><li><a href="/robots.txt">robots.txt</a></li><li><a href="/sitemap.xml">sitemap.xml</a></li></ul></div>
<div><h4>%(h_elsewhere)s</h4><ul>
<li><a href="%(github)s">GitHub</a></li><li><a href="%(github)s/releases">Releases</a></li><li><a href="%(github)s/issues">Issues</a></li><li><a href="%(misyi)s">misyi.my.id</a></li></ul></div>
</div></footer>
<script src="/assets/site.js" defer></script>
</body>
</html>
""" % dict(
        lang=lang, title=html.escape(title), desc=html.escape(meta["desc"]), canon=canon,
        en=SITE + url("en", page), id=SITE + url("id", page), site=SITE,
        ld=json.dumps(ld, ensure_ascii=False), skip=ui["skip"], home=url(lang, "home"),
        q=QSVG, nav=nav, langsw=langsw, body=body,
        tagline=foot["tagline"], born=foot["born"], copy=foot["copyright"], h_site=foot["site"], h_legal=foot["legal"],
        h_elsewhere=foot["elsewhere"], u_install=url(lang, "install"), u_learn=url(lang, "learn"),
        u_about=url(lang, "about"), u_misyi=url(lang, "misyi"), u_privacy=url(lang, "privacy"),
        u_terms=url(lang, "terms"), l_privacy=foot["privacy"], l_terms=foot["terms"],
        github=GITHUB, misyi=MISYI,
    )


def write(path, text, binary=False):
    full = os.path.join(OUT, path.lstrip("/"))
    os.makedirs(os.path.dirname(full), exist_ok=True)
    open(full, "wb" if binary else "w", **({} if binary else {"encoding": "utf-8"})).write(text)


def main():
    outs = run_samples()
    if os.path.exists(OUT):
        shutil.rmtree(OUT)
    os.makedirs(OUT)
    shutil.copytree(os.path.join(HERE, "assets"), os.path.join(OUT, "assets"),
                    ignore=shutil.ignore_patterns("q-logo-source.svg"))
    urls = []
    for lang in ("en", "id"):
        for page in PAGES:
            body = render_body(lang, page, outs)
            p = url(lang, page)
            write(p + "index.html", layout(lang, page, body))
            urls.append(SITE + p)
    # 404 (english, root-relative assets)
    nf = T["en"]["notfound"]
    write("404.html", layout("en", "home", nf).replace("<title>couqs", "<title>404 · couqs", 1))
    # robots, sitemap, llms, manifest
    write("robots.txt", "User-agent: *\nAllow: /\n\nSitemap: %s/sitemap.xml\n" % SITE)
    sm = ['<?xml version="1.0" encoding="UTF-8"?>',
          '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">']
    for page in PAGES:
        sm.append("<url><loc>%s%s</loc><lastmod>%s</lastmod>" % (SITE, url("en", page), BORN))
        sm.append('<xhtml:link rel="alternate" hreflang="en" href="%s%s"/>' % (SITE, url("en", page)))
        sm.append('<xhtml:link rel="alternate" hreflang="id" href="%s%s"/></url>' % (SITE, url("id", page)))
        sm.append("<url><loc>%s%s</loc><lastmod>%s</lastmod></url>" % (SITE, url("id", page), BORN))
    sm.append("</urlset>")
    write("sitemap.xml", "\n".join(sm) + "\n")
    write("llms.txt", T["en"]["llms"])
    write("site.webmanifest", json.dumps({
        "name": "couqs", "short_name": "couqs", "start_url": "/", "display": "browser",
        "background_color": "#efece4", "theme_color": "#141414",
        "icons": [{"src": "/assets/icon-192.png", "sizes": "192x192", "type": "image/png"},
                  {"src": "/assets/icon-512.png", "sizes": "512x512", "type": "image/png"}]}, indent=1))
    write("vercel.json", json.dumps({
        "headers": [{"source": "/(.*)", "headers": [
            {"key": "X-Content-Type-Options", "value": "nosniff"},
            {"key": "Referrer-Policy", "value": "strict-origin-when-cross-origin"},
            {"key": "X-Frame-Options", "value": "DENY"}]},
            {"source": "/assets/(.*)", "headers": [
                {"key": "Cache-Control", "value": "public, max-age=31536000, immutable"}]}]}, indent=1))
    print("built %d pages into %s" % (len(urls) + 1, OUT))


if __name__ == "__main__":
    main()
