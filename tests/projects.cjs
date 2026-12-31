// Run with scripts/showcase.py on localhost. Every run uses a clean browser context.
const {chromium} = require("playwright");
const assert = require("node:assert/strict");

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
  });
  const p = await browser.newPage({viewport:{width:1120,height:800}});
  const base = process.env.OMNI_GALLERY_URL || "http://127.0.0.1:8765/";
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  const settle = () => p.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  const shot = name => p.screenshot({path:"target/" + name + ".png"});
  const click = async (x,y) => {await p.mouse.click(x,y); await settle()};
  let key;
  const open = async name => {
    key = "omni." + name;
    await p.goto(base + name + "/");
    await p.waitForFunction(() => document.querySelector("canvas")?.width === innerWidth);
    await settle();
    await shot("field-" + name);
  };
  const doc = () => p.evaluate(k => JSON.parse(localStorage.getItem(k)),key);
  const revision = async n => {
    await p.waitForFunction(([k,v]) => JSON.parse(localStorage.getItem(k))?.revision === v,[key,n],{timeout:6000});
    await settle();
    return (await doc()).rows;
  };
  try {
    await open("gridshift");
    await p.mouse.move(950,308);
    await p.mouse.down();
    await p.mouse.move(837,308,{steps:6});
    await settle();
    assert.equal(await doc(),null);
    await p.mouse.up();
    assert.equal((await revision(1))[0].shift,-7);
    await click(774,512);
    assert.equal((await revision(2))[0].locked,true);
    await click(100,84);
    await shot("field-fleet");
    await click(1070,84);
    assert.equal((await revision(3))[0].locked,false);
    console.log("Gridshift preview, signed adjustment, acceptance and undo passed");

    await open("parcel");
    await click(600,206);
    await click(600,206);
    await click(70,242);
    await click(780,546);
    assert.equal((await revision(1))[511].packed,96);
    await click(770,591);
    assert.equal((await revision(2))[511].sealed,true);
    await shot("field-reordered");
    // The same order should now be last on the 43rd page.
    await click(70,494);
    await click(1048,447);
    await p.keyboard.press("Control+a");
    await p.keyboard.type("95");
    await p.keyboard.press("Enter");
    const parcel=(await revision(3))[511];
    assert.equal(parcel.packed,95);
    assert.equal(parcel.sealed,false);
    console.log("Parcel sorting, seal, page relocation and reopening by stable ID passed");

    await open("letterpress");
    await click(525,540);
    assert.equal(await doc(),null);
    await click(600,320);
    await p.keyboard.press("Control+a");
    await p.keyboard.type("The lost key");
    await p.setViewportSize({width:390,height:780});
    await settle();
    await p.keyboard.type(" came home.");
    await shot("field-edit");
    await click(350,33);
    assert.equal((await revision(1))[0].caption,"The lost key came home.");
    await p.setViewportSize({width:1120,height:800});
    await settle();
    await click(523,459);
    assert.equal((await revision(2))[0].approved,true);
    await click(97,83);
    await shot("field-queue");
    console.log("Letterpress approval guard, resize mid-edit and revision checks passed");

    await open("relay");
    await click(74,402);
    assert.equal((await revision(1))[0].pending[0],"Atlas");
    await shot("field-proposal");
    await click(936,289);
    assert.equal((await revision(2))[0].provider,"Scout");
    await click(899,171);
    await click(74,402);
    assert.equal((await revision(3))[1].pending[0],"Beacon");
    await click(816,171);
    await click(84,677);
    const projects = await revision(4);
    assert.match(projects[0].backlog[0].author,/Atlas/);
    assert.equal(projects[1].backlog.length,0);
    assert.equal(projects[1].pending[0],"Beacon");
    await click(148,85);
    await shot("field-backlog");
    console.log("Relay project switching and approval after provider change passed");

    await open("pulse");
    const phase = () => p.evaluate(()=>window.omniPhase());
    await click(71,253);
    await p.waitForFunction(()=>window.omniPhase()>0);
    const before = await phase();
    assert.equal(await doc(),null);
    await click(307,508);
    assert.equal((await revision(1))[0].pattern.tracks[3].steps[0],true);
    await p.waitForTimeout(240);
    assert.notEqual(await phase(),before);
    await shot("field-playing");
    await click(71,253);
    assert.equal(await phase(),0);
    const [download] = await Promise.all([p.waitForEvent("download",{timeout:6000}),click(177,253)]);
    const wav = require("node:fs").readFileSync(await download.path());
    assert.equal(wav.toString("ascii",0,4),"RIFF");
    assert.equal(wav.readUInt32LE(24),24000);
    assert.equal(wav.length,44+2*Math.floor(24000*240/108));
    assert(wav.subarray(44).some(byte=>byte!==0));
    await p.setViewportSize({width:390,height:790});
    await settle();
    await click(351,24);
    await click(100,410);
    await click(65,552);
    assert.equal((await revision(2))[0].pattern.tracks[0].steps[4],true);
    await shot("field-steps");
    console.log("Pulse play, edit, stop, PCM export and narrow step paging passed");

    await p.setViewportSize({width:1162,height:900});
    await p.goto(base);
    for(const name of ["gridshift","parcel","letterpress","relay","pulse"]) {
      await p.locator('nav a[href="#'+name+'"]').click();
      const frame=await p.waitForEvent("framenavigated",{predicate:f=>f.url()===base+name+"/",timeout:1000}).catch(()=>p.frame({url:base+name+"/"}));
      await frame.waitForFunction(()=>document.querySelector("canvas")?.width===1120);
      await settle();
      await shot("gallery-"+name);
      await p.locator("#size").click();
      await frame.waitForFunction(()=>document.querySelector("canvas")?.width===390);
      await settle();
      await p.locator("#size").click();
    }
    assert.deepEqual(errors,[]);
    console.log("Gallery switching and narrow reflow passed");
  } catch(e) {
    console.error(key,e);
    await shot("field-failure");
    process.exitCode=1;
  } finally {await browser.close()}
})();
