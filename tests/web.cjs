// Test the built GPUI canvas using the browser's actual input pipeline.
const {chromium} = require("playwright");
const fs = require("node:fs");
const assert = require("node:assert/strict");
const types = new Map([["index.html","text/html"],["omni.js","text/javascript"],["omni_bg.wasm","application/wasm"]]);
const server=require("node:http").createServer((req,res)=>{
  const inbox=req.url.startsWith("/inbox/");
  const folder=inbox?(process.env.OMNI_INBOX_WEB || "dist/inbox/web"):(process.env.OMNI_WEB || "dist/studio/web");
  const file=req.url.slice(inbox?7:1)||'index.html';
  if(!types.has(file)){res.writeHead(404);return res.end()}
  res.writeHead(200,{'Content-Type':types.get(file)});
  fs.createReadStream(folder+'/'+file).pipe(res);
});
server.listen(0,'127.0.0.1',async()=>{
  let browser;
  try {
    browser=await chromium.launch({
      executablePath:process.env.CHROMIUM,
      args:["--use-angle=swiftshader","--enable-unsafe-swiftshader"]
    });
    const errors=[];
    const page=await browser.newPage({viewport:{width:1120,height:760}});
    page.on("pageerror",e=>errors.push(e.message));
    page.on("console",msg=>{if(msg.type()==="error")errors.push(msg.text().slice(0,500))});
    const base="http://127.0.0.1:"+server.address().port+"/";
    const settle=()=>page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))));
    const capture=async name=>page.screenshot({path:"target/"+name+".png"});
    const doc=async()=>page.evaluate(()=>JSON.parse(localStorage.getItem("omni.studio")));
    const revision=async n=>page.waitForFunction(n=>JSON.parse(localStorage.getItem("omni.studio"))?.revision===n,n,{timeout:5000});
    const open=async url=>{
      await page.goto(url);
      await page.waitForSelector("canvas");
      await page.waitForFunction(()=>document.querySelector("canvas").width===innerWidth);
      await settle();
    };
    await open(base);
    await capture("studio-wide");
    await page.mouse.move(480,316);
    await page.mouse.down();
    await page.mouse.move(522,316,{steps:6});
    await settle();
    assert.equal(await doc(),null);
    await page.mouse.up();
    await revision(1);
    assert.equal((await doc()).rows[0].cutoff,82);
    await settle();
    await page.mouse.click(1080,84);
    await revision(2);
    assert.equal((await doc()).rows[0].cutoff,62);
    await page.setViewportSize({width:390,height:780});
    await settle();
    await capture("studio-compact");
    await page.mouse.click(331,375);
    await settle();
    await page.keyboard.type("45");
    await page.keyboard.press("Enter");
    await revision(3);
    assert.equal((await doc()).rows[0].cutoff,45);
    await page.reload();
    await page.waitForSelector("canvas");
    await settle();
    await page.mouse.click(349,23);
    await settle();
    await capture("studio-touch");
    await page.mouse.click(344,410);
    await revision(4);
    assert.equal((await doc()).rows[0].cutoff,46);
    await page.goto("about:blank");
    await open(base+"inbox/");
    await capture("inbox");
    await page.mouse.click(154,418);
    await settle();
    await page.keyboard.type("Hello");
    await page.setViewportSize({width:390,height:640});
    await settle();
    await page.keyboard.type(" Ada");
    await page.mouse.click(347,32);
    await page.waitForFunction(()=>JSON.parse(localStorage.getItem("omni.inbox"))?.rows[0].reply==="Hello Ada",null,{timeout:5000});
    await settle();
    await page.mouse.click(70,530);
    await page.waitForFunction(()=>JSON.parse(localStorage.getItem("omni.inbox"))?.rows[0].ready,null,{timeout:5000});
    assert.deepEqual(errors,[]);
    console.log("Browser drag, paired undo, exact entry, persistence, resize, text and command passed");
  }catch(error){
    console.error(error);
    const page=browser?.contexts()[0]?.pages()[0];
    if(page)await page.screenshot({path:"target/web-failure.png"});
    process.exitCode=1;
  }
  finally{await browser?.close();server.close()}
});
