// Use actual touch events and a 3x backing store. Desktop resizing alone misses both.
const {chromium} = require("playwright");
const assert = require("node:assert/strict");
const gallery = new URL("gallery/", process.argv[2] || "http://127.0.0.1:8081/Omni-GPUI/");
const phone = {viewport:{width:390,height:800},isMobile:true,hasTouch:true,deviceScaleFactor:3};
const launch = args => chromium.launch({executablePath:process.env.CHROMIUM,args});
(async()=>{
    const browser=await launch(["--use-angle=swiftshader","--enable-unsafe-swiftshader"]);
    try {
        const p = await browser.newPage(phone);
        const errors=[];
        p.on("pageerror", e=>errors.push(e.message));
        const f=p.frameLocator("#stage");
        const ready=mode=>f.locator('body[data-ready="'+mode+'"]').waitFor({timeout:30000});
        const tap = name=>f.getByRole("button",{name,exact:true}).tap({timeout:5000});
        const saved=key=>p.evaluate(k=>JSON.parse(localStorage.getItem("omni."+k)).rows,key);
        const open = async key=>{
            await p.locator('nav [href="#'+key+'"]').tap();
            await p.waitForFunction(k=>document.querySelector("iframe").contentWindow.location.pathname.endsWith("/"+k+"/"),key);
            await ready("light");
            assert(await f.locator("body").evaluate(b=>b.scrollWidth<=b.clientWidth+1),key+" overflow");
        };
        await p.goto(gallery.href);
        await ready("gpui");
        const width = await f.locator("canvas").evaluate(c=>c.width);
        assert(Math.abs(width-1170)<=1,"incorrect backing width "+width);
        await p.screenshot({path:"target/mobile-gpui.png",scale:"css"});
        await p.locator("#mode").tap();
        await ready("light");
        await tap("Decrease Start offset");
        assert.equal((await saved("gridshift"))[0].shift,-1);
        await tap("Undo");
        assert.equal((await saved("gridshift"))[0].shift,0);
        await open("parcel");
        await tap("Left"); await tap("Left ↑");
        await f.getByRole("button",{name:/^P-512/}).tap();
        await tap("Pack remainder"); await tap("Seal parcel");
        assert.equal((await saved("parcel"))[511].sealed,true);
        await tap("Queue");
        assert(await f.getByRole("button",{name:/^P-512/}).isVisible());
        await open("letterpress");
        await f.locator(".edit").first().tap();
        await f.locator("textarea").fill("A key in a winter coat.");
        await tap("Done"); await tap("Approve label");
        assert.equal((await saved("letterpress"))[0].approved,true);
        await open("relay");
        await tap("Beacon"); await tap("Run agent"); await tap("Add to backlog");
        assert.match((await saved("relay"))[0].backlog[0].author,/Beacon/);
        await open("pulse");
        await tap("Play loop");
        await tap("Bass step 1");
        assert((await saved("pulse"))[0].pattern.tracks[3].steps[0]);
        await p.waitForFunction(()=>document.querySelector("iframe").contentWindow.omniPhase()>0);
        await p.screenshot({path:"target/mobile-light.png",scale:"css"});
        await tap("Stop");
        const [download]=await Promise.all([p.waitForEvent("download",{timeout:8000}),tap("Export WAV")]);
        assert.equal(require("node:fs").statSync(await download.path()).size,106710);
        await p.locator("#mode").tap();
        await ready("gpui");
        // Tap Kick 1 in the full renderer. Its next commit must keep the Bass edit.
        await f.locator("canvas").tap({position:{x:65,y:552}});
        await p.waitForFunction(()=>!JSON.parse(localStorage.getItem("omni.pulse")).rows[0].pattern.tracks[0].steps[0],null,{timeout:4000});
        assert((await saved("pulse"))[0].pattern.tracks[3].steps[0]);
        assert.deepEqual(errors,[]);
        console.log("3x GPUI, light mode, all five touch workflows and WAV export passed");
    } finally {await browser.close();}
    const blocked=await launch(["--disable-webgl"]);
    try {
        const p=await blocked.newPage(phone);
        await p.goto(gallery.href);
        const f=p.frameLocator("#stage");
        await f.locator('body[data-ready="light"]').waitFor({timeout:30000});
        await f.getByRole("button",{name:"Decrease Start offset"}).tap();
        assert.equal(await p.evaluate(()=>JSON.parse(localStorage.getItem("omni.gridshift")).rows[0].shift),-1);
        console.log("Automatic recovery without WebGL passed");
    } finally {await blocked.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
