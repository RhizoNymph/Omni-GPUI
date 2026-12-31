# Publish the site

The [documentation](https://rhizonymph.github.io/Omni-GPUI/) and [gallery](https://rhizonymph.github.io/Omni-GPUI/gallery/) are one static GitHub Pages site. Source lives on `main`. A separate `gh-pages` branch contains generated files. A push to `main` alone leaves the published site unchanged.

## Prepare a preview

Install the [web build prerequisites](build.md#webassembly) and Python 3.10 or newer. From the workspace root, run the following commands.

```sh
python3 -m venv target/docs-env
source target/docs-env/bin/activate
python3 -m pip install -r docs/requirements.txt
scripts/pages.sh
python3 -m http.server 8081 --bind 127.0.0.1 --directory target/pages
```

Open [the preview](http://127.0.0.1:8081/Omni-GPUI/). This serves only the generated site directory and preserves the GitHub project prefix. For Markdown or CSS edits, run `python3 scripts/pages.py` to reuse the compiled runtime. Reload after each rebuild.

## What to edit

- Change the text in `docs/*.md`. The page order and navigation labels live in [the site builder](../scripts/pages.py). Relative links to Rust source become GitHub links.
- Edit [style.css](style.css) to change the docs theme. The site uses bundled IBM Plex fonts and includes the font license.
- Edit [the gallery launcher](../projects/index.html) to change the exercise prompts. Keep its demo keys aligned with the registry and the site builder.
- To change an app, edit its declaration and rebuild. All five demo routes share the GPUI WebAssembly module. Light mode uses a separate, smaller [Rust host](../crates/gallery-web/src/lib.rs) and [browser controls](../web/light.js). The browser can reuse the module when you switch examples. A content hash in the asset path changes when the compiled code changes.

## Check and deploy

Run the checks in [Verification](verification.md), then inspect the preview on a phone-sized and wide viewport. With Playwright and Chromium available, `node tests/pages.cjs` checks the preview site and its five canvases. Run `node tests/mobile.cjs` for high-density touch input, light mode, saved data across renderers and automatic recovery without WebGL.

Commit and push the source to `main` first. From a clean checkout with push access to `origin`, run the publication command.

```sh
scripts/publish-pages.sh
```

The script verifies that local HEAD matches the remote main branch. It builds the site, creates a separate Git index for the generated files and pushes a normal commit to `gh-pages`. It skips identical output. The deployment source in GitHub Pages settings is the root of that branch.

After the Pages deployment finishes, run `node tests/pages.cjs https://rhizonymph.github.io/Omni-GPUI/`. A cached older page may take a few minutes to refresh. If a preview works locally but fails on Pages, check the deployed commit and the module request in the browser network panel.
