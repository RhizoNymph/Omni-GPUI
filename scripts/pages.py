"""Generate the project site from Markdown and the shared browser runtimes."""
from hashlib import sha256
from html import escape
from pathlib import Path
import re
import shutil
import tempfile

from markdown_it import MarkdownIt

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
RUNTIME = ROOT / "target/pages-runtime/web"
OUTPUT = ROOT / "target/pages/Omni-GPUI"
REPO = "https://github.com/RhizoNymph/Omni-GPUI"
PUBLIC = "https://rhizonymph.github.io/Omni-GPUI/"
PAGES = {
    "index": "Overview",
    "first-app": "Your first app",
    "gallery": "Five guided demos",
    "reference": "Tasks and layouts",
    "connectors": "Data and persistence",
    "build": "Build and run",
    "verification": "Verification",
    "publishing": "Publish the site",
    "proposal": "Original proposal",
}
DEMOS = ("gridshift", "parcel", "letterpress", "relay", "pulse")
md = MarkdownIt("commonmark", {"html": False}).enable("table")


def link(url):
    if url.startswith(PUBLIC):
        return url.removeprefix(PUBLIC) or "./"
    if url.startswith(("https://", "http://", "#")):
        return url
    name, sep, anchor = url.partition("#")
    if not (DOCS / name).is_file():
        raise ValueError(f"Missing documentation target {url}")
    if name.startswith("../"):
        return REPO + "/blob/main/" + url[3:]
    if name.endswith(".md"):
        if name[:-3] not in PAGES:
            raise ValueError(f"Unlisted page {name}")
        return name[:-3] + ".html" + sep + anchor
    return url


def article(key):
    tokens = md.parse((DOCS / (key + ".md")).read_text())
    outline = []
    for i, token in enumerate(tokens):
        if token.type == "heading_open" and token.tag in ("h2", "h3"):
            name = tokens[i + 1].content
            slug = re.sub(r"[^\w\s-]", "", name.lower()).replace(" ", "-")
            token.attrSet("id", slug)
            if token.tag == "h2":
                outline.append(f'<a href="#{slug}">{escape(name)}</a>')
        for child in token.children or []:
            if child.type == "link_open":
                child.attrSet("href", link(child.attrGet("href")))
            if child.type == "image":
                child.attrSet("src", link(child.attrGet("src")))
                child.attrSet("loading", "lazy")
    html = md.renderer.render(tokens, md.options, {})
    html = html.replace("<table>", '<div class="table"><table>').replace("</table>", "</table></div>")
    if key == "index":
        html = html.replace("<h2", '<div class="actions"><a href="gallery/">Open live gallery ↗</a>'
                            '<a href="first-app.html">Build your first app →</a></div><h2', 1)
    return html, "".join(outline)


def render(key):
    body, outline = article(key)
    nav = ""
    for page, name in PAGES.items():
        if page in ("index", "reference", "build", "proposal"):
            nav += f'<b>{dict(index="Start",reference="Authoring",build="Development",proposal="Archive")[page]}</b>'
        active = ' aria-current="page"' if page == key else ""
        nav += f'<a href="{page}.html"{active}>{name}</a>'
    pages = list(PAGES)
    next_page = pages[(pages.index(key) + 1) % len(pages)]
    return f"""<!doctype html>
<html lang="en">
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{PAGES[key]} · Omni GPUI</title>
<link rel="icon" href="mark.svg"><link rel="stylesheet" href="style.css">
<a href="#main" class="skip">Skip to content</a>
<header><div><a class="brand" href="./"><img src="mark.svg" alt="" width="30" height="30">Omni GPUI</a>
<a href="gallery/">Gallery ↗</a><a href="{REPO}">GitHub ↗</a></div></header>
<div class="page">
<nav aria-label="Documentation">{nav}</nav>
<details><summary>Documentation · {PAGES[key]}</summary><nav>{nav}</nav></details>
<main id="main">{body}
<footer><a href="{REPO}/blob/main/docs/{key}.md">Page source</a>
<a href="{next_page}.html">{PAGES[next_page]} →</a></footer></main>
<aside><b>On this page</b>{outline}</aside>
</div></html>"""


def gallery(out):
    runtime = ("omni.js", "omni_bg.wasm", "compact.js", "compact_bg.wasm", "light.js", "light.css", "plex.txt")
    digest = sha256()
    for name in runtime:
        digest.update((RUNTIME / name).read_bytes())
    version = digest.hexdigest()[:16]
    dest = out / "runtime" / version
    dest.mkdir(parents=True)
    for name in runtime:
        shutil.copyfile(RUNTIME / name, dest / name)
    shell = (RUNTIME / "index.html").read_text().replace("./omni.js", f"../runtime/{version}/omni.js")
    shell = shell.replace('data-light=""', f'data-light="../runtime/{version}/light.js"')
    launcher = (ROOT / "projects/index.html").read_text()
    launcher = launcher.replace('<span id="hint">', '<a href="../">← Docs</a><span id="hint">')
    launcher = launcher.replace('id="mode" hidden', 'id="mode"')
    (out / "index.html").write_text(launcher)
    for key in DEMOS:
        assert f'href="#{key}"' in launcher
        (out / key).mkdir()
        (out / key / "index.html").write_text(shell.replace("<title>Omni", f"<title>{key.title()} · Omni"))


def main():
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUTPUT.parent) as tmp:
        out = Path(tmp) / "site"
        out.mkdir()
        (out / ".nojekyll").touch()
        for key in PAGES:
            (out / (key + ".html")).write_text(render(key))
        shutil.copytree(DOCS / "screenshots", out / "screenshots")
        for name in ("style.css", "mark.svg"):
            shutil.copyfile(DOCS / name, out / name)
        for name in ("IBMPlexSans-Regular.ttf", "IBMPlexSans-SemiBold.ttf", "licenses/plex.txt"):
            shutil.copy(ROOT / "assets" / name, out)
        gallery(out / "gallery")
        if OUTPUT.exists():
            if not (OUTPUT / ".nojekyll").is_file() or (OUTPUT / ".git").exists():
                raise RuntimeError("Expected a generated site directory")
            OUTPUT.rename(Path(tmp) / "previous")
        out.rename(OUTPUT)
    print(f"Built {len(PAGES)} pages and {len(DEMOS)} demos in {OUTPUT}")


if __name__ == "__main__":
    main()
