// Check the published project path with a fresh browser profile.
const {chromium} = require("playwright");
const assert = require("node:assert/strict");
const base = new URL(process.argv[2] || "http://127.0.0.1:8081/Omni-GPUI/");
assert(base.pathname.endsWith("/"));
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
  });
  try {
    const p = await browser.newPage({viewport:{width:1360,height:920}});
    const errors = [];
    const modules = new Set();
    p.on("pageerror", e => errors.push(e.message));
    p.on("response", r => {
      if (r.status() >= 400) errors.push(r.status() + " " + r.url());
      if (new URL(r.url()).pathname.endsWith(".wasm")) modules.add(r.url());
    });
    const visit = async url => {
      const response = await p.goto(url, {timeout:60000});
      assert(response.ok(), response.status() + " " + url);
      await p.evaluate(() => document.fonts.ready);
    };
    await visit(base.href);
    const pages = await p.locator(".page > nav a").evaluateAll(items => items.map(a => a.href));
    assert(pages.length >= 9);
    const links = new Set();
    const anchors = new Set();
    for (const url of pages) {
      await visit(url);
      assert.equal(await p.locator("main h1").count(), 1);
      const result = await p.evaluate(() => ({
        links: Array.from(document.links, a => a.href),
        ids: Array.from(document.querySelectorAll("[id]"), e => e.id)
      }));
      for (const a of result.links) if (a.startsWith(base.href)) links.add(a);
      for (const id of result.ids) anchors.add(url + "#" + id);
      if (url.endsWith("index.html")) await p.screenshot({path:"target/docs-wide.png"});
      await p.setViewportSize({width:375,height:790});
      assert(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), url);
      if (url.endsWith("index.html")) await p.screenshot({path:"target/docs-narrow.png"});
      await p.setViewportSize({width:1360,height:920});
    }
    for (const url of links) {
      const dest = new URL(url);
      if (dest.pathname.endsWith(".html") && dest.hash) assert(anchors.has(url), url);
      if (!dest.hash && !pages.includes(url) && url !== base.href) {
        assert((await p.request.get(url)).ok(), url);
      }
    }
    console.log(pages.length, "docs pages and", links.size, "internal links passed");
    await p.setViewportSize({width:1162,height:900});
    await visit(new URL("gallery/#parcel",base).href);
    for (const name of ["parcel","gridshift","letterpress","relay","pulse"]) {
      await p.locator('nav a[href="#'+name+'"]').click();
      const f = p.frameLocator("#stage");
      await p.waitForFunction(key => document.querySelector("iframe").contentWindow.location.pathname.endsWith("/" + key + "/"), name);
      await f.locator("canvas").waitFor({state:"visible",timeout:60000});
      await p.waitForTimeout(300);
      assert.equal(await f.locator("canvas").evaluate(c => c.width),1120);
      await p.screenshot({path:"target/site-"+name+".png"});
      await p.locator("#size").click();
      await p.waitForFunction(()=>document.querySelector("iframe").contentDocument.querySelector("canvas")?.width===390);
      await p.locator("#size").click();
    }
    assert.equal(modules.size, 1);
    assert.deepEqual(errors,[]);
    console.log("All five GPUI canvases share one module and reflow on resize");
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode=1; });
