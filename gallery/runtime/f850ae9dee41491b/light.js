// Render a checked task list with native HTML controls. All edits go to the Rust Session.
import init, {Demo} from "./compact.js";

function el(tag, cls, ...children) {
    const node = document.createElement(tag);
    node.className = cls;
    node.append(...children);
    return node;
}
const row = (...items) => el("div","row",...items);
const label = text => el("span","label",text);
const value = text => el("strong","",text);
function button(text, click, selected, disabled = false) {
    const b = el("button","",text);
    b.type = "button";
    b.disabled = disabled;
    if (selected !== undefined) b.setAttribute("aria-pressed",String(selected));
    b.onclick = () => {
        try { click(); } catch (err) { report(err); }
    };
    return b;
}
const message = el("div","message");
message.setAttribute("role","status");
function report(err) {
    message.textContent = String(err);
    message.scrollIntoView({block:"nearest"});
}
function trend({label:title,values,unit}) {
    if (!values.length) return label("No samples");
    const low = Math.min(...values), high = Math.max(...values);
    const svg = document.createElementNS("http://www.w3.org/2000/svg","svg");
    svg.setAttribute("viewBox","0 0 320 104");
    const line = document.createElementNS(svg.namespaceURI,"polyline");
    line.setAttribute("points",values.map((v,i) =>
        [2 + 316*i/Math.max(1,values.length-1),100-96*(v-low)/Math.max(1,high-low)].join(",")).join(" "));
    svg.append(line);
    return el("div","graph",row(label(title),value(low+" – "+high+" "+unit)),svg);
}

export async function start(key) {
    const css = el("link","");
    css.rel = "stylesheet";
    css.href = new URL("light.css",import.meta.url).href;
    const loaded = new Promise((ok,fail) => {css.onload = ok;css.onerror = () => fail(Error("Styles failed to load"));});
    document.head.append(css);
    await Promise.all([init(),loaded]);
    const app = new Demo(key);
    const root = el("main","light");
    let tab = 0, model, order = 1, descending = false, page = 0, follow = true;
    let playing = null, frame, firstStep = 0;

    function apply(action) {
        app.apply(JSON.stringify(action));
        if (action.op === "select") stop();
        else if (playing) play(playing,window.omniPhase());
        follow = true;
        render();
    }
    function select(id,open) {
        if (open) tab = model.tabs.findIndex(t => t[0] === open);
        firstStep = 0;
        apply({op:"select",id});
        if (open) window.scrollTo(0,0);
    }
    function stop() {
        playing = null;
        cancelAnimationFrame(frame);
        window.omniStop();
    }
    function play(field,phase = 0) {
        const samples = app.samples(field);
        const offset = Math.floor(phase * samples.length);
        const data = new Float32Array(samples.length);
        data.set(samples.subarray(offset));
        data.set(samples.subarray(0,offset),samples.length - offset);
        window.omniPlay(data,24000,phase);
        playing = field;
        cancelAnimationFrame(frame);
        let last = -1;
        function tick() {
            const pos = Math.floor(window.omniPhase()*16);
            if (last !== pos) {
                for (const cell of root.querySelectorAll("[data-step]"))
                    cell.classList.toggle("now",Number(cell.dataset.step) === pos);
                const indicator = root.querySelector(".phase");
                if (indicator) indicator.textContent = (pos+1)+" / 16";
                last = pos;
            }
            frame = requestAnimationFrame(tick);
        }
        frame = requestAnimationFrame(tick);
    }
    function sequence(t) {
        const edit = change => apply({op:"pattern",field:t.key,change});
        const transport = row(button(playing ? "Stop" : "Play loop",()=>{
            if (playing) stop(); else play(t.key);
            render();
        }), button("Export WAV",()=>window.omniDownload(app.wav(t.key))),
        button("Clear",()=>edit("Clear")),el("span","phase",playing ? "" : "16 steps"));
        const bar = el("div","sequence",transport,row(...[0,4,8,12].map(start =>
            button((start+1)+"–"+(start+4),()=>{ firstStep = start; render(); }, firstStep === start))));
        t.tracks.forEach((track,i) => {
            const cells = el("div","steps");
            for (let n=firstStep;n<firstStep+4;n++) {
                const b = button(String(n+1),()=>edit({Hit:[i,n]}),track.steps[n]);
                b.dataset.step = String(n);
                b.setAttribute("aria-label",track.name+" step "+(n+1));
                cells.append(b);
            }
            bar.append(row(value(track.name),button("Mute",()=>edit({Mute:i}),track.mute),
                button("Solo",()=>edit({Solo:i}),track.solo),
                button("−",()=>edit({Level:[i,-5]}),undefined,!track.level),
                label(track.level+"%"),button("+",()=>edit({Level:[i,5]}),undefined,track.level===100)),cells);
        });
        return bar;
    }
    function lookup(t) {
        const names = ["Name",...t.columns.map(c=>c[0])];
        const controls = row(...names.map((name,index) => button(
            name+(order===index+1 ? (descending?" ↓":" ↑"):""),()=>{
                descending = order===index+1 && !descending;
                order=index+1; page=0; render();
            },order===index+1)));
        const rows = t.rows.sort((a,b)=>{
            const cmp = a[order] < b[order] ? -1 : a[order] > b[order] ? 1 : 0;
            return (descending ? -cmp : cmp) || Number(a[0])-Number(b[0]);
        });
        const last = Math.max(0,Math.ceil(rows.length/12)-1);
        if (follow) {
            page = Math.max(0,Math.floor(rows.findIndex(r=>r[0]===model.id)/12));
            follow = false;
        }
        const go = i => {page=i; render();};
        const list = el("div","list",controls,row(button("First",()=>go(0),undefined,!page),
            button("Prev",()=>go(page-1),undefined,!page),label((page+1)+" / "+(last+1)),
            button("Next",()=>go(page+1),undefined,page===last),button("Last",()=>go(last),undefined,page===last)));
        for (const [id,name,...fields] of rows.slice(page*12,page*12+12)) {
            const b = button(name,()=>select(id,t.open),id===model.id);
            b.append(label(fields.map((v,i)=>names[i+1]+" · "+v+" "+t.columns[i][1]).join("   ")));
            list.append(b);
        }
        return list;
    }
    function task(t) {
        const field=t.key;
        const compose = next => apply({op:"compose",field,original:t.value,value:next});
        switch(t.kind) {
            case "browse": return row(...t.rows.map(([id,name])=>button(name,()=>select(id),id===model.id)));
            case "lookup": return lookup(t);
            case "compare": return el("div","list",...t.rows.map(([id,name,v])=>
                button(name+"    "+v+" "+t.unit,()=>select(id,t.open),id===model.id)));
            case "inspect": return row(label(t.label),value(t.value+" "+t.unit));
            case "adjust": {
                const change = v => apply({op:"set",field,value:v});
                const input = el("input","");
                Object.assign(input,{type:"number",min:t.min,max:t.max,step:t.step,value:t.value});
                input.setAttribute("aria-label",t.label);
                const commit = () => {
                    if (!input.value || !input.reportValidity()) return;
                    try {change(input.valueAsNumber);} catch(err) {report(err);}
                };
                input.onkeydown = e=>{if(e.key==="Enter") commit();};
                const save = button("Set",commit);
                save.hidden=true;
                input.oninput=()=>save.hidden=false;
                const minus=button("−",()=>change(t.value-t.step),undefined,t.value<=t.min);
                const plus=button("+",()=>change(t.value+t.step),undefined,t.value>=t.max);
                minus.setAttribute("aria-label","Decrease "+t.label);
                plus.setAttribute("aria-label","Increase "+t.label);
                return row(label(t.label),minus,input,label(t.unit),plus,save);
            }
            case "passage": return el("div","passage",label(t.label),el("div","copy",t.value));
            case "choose": return el("div","",label(t.label),row(...t.options.map(o=>button(o,()=>compose(o),t.value===o))));
            case "compose": {
                const b=button(t.value||"Enter text…",()=>{
                    const box=el("textarea","");
                    box.value=t.value;
                    box.setAttribute("aria-label",t.label);
                    const dialog=el("dialog","",value(t.label),box,row(
                        button("Cancel",()=>dialog.close()),button("Done",()=>{
                            dialog.close();
                            compose(box.value);
                        })));
                    dialog.onclose=()=>dialog.remove();
                    root.append(dialog);
                    dialog.showModal();
                    box.focus();
                });
                b.className="edit";
                return el("div","",label(t.label),b);
            }
            case "invoke": return row(button(t.label,()=>apply({op:"invoke",command:field}),undefined,!!t.reason),label(t.reason||""));
            case "history": return el("div","events",...(t.events.length ? t.events.slice().reverse().map(e=>
                el("div","copy",value(e.author),el("div","",e.body))) : [label("No activity yet")]));
            case "trend": return trend(t);
            case "sequence": return sequence(t);
            default: throw Error("Unknown task: "+t.kind);
        }
    }
    function render() {
        model=JSON.parse(app.view(tab));
        message.textContent="";
        const status=model.temporary ? "Session only" : model.status;
        const top=row(value(model.title),label("Light · "+status),button("Undo",()=>apply({op:"undo"}),undefined,!model.undo));
        if (model.status==="Failed") top.append(button("Retry",()=>apply({op:"retry"})));
        if (model.status==="Conflict") message.textContent="Another window saved first. Your changes are only in this tab.";
        const tabs=row(...model.tabs.map(([,name],i)=>button(name,()=>{
            stop();tab=i;render();window.scrollTo(0,0);
        },tab===i)));
        if (!model.groups.some(g=>g.tasks.some(t=>t.kind==="browse"))) tabs.append(value(model.name));
        root.replaceChildren(top,tabs,message,...model.groups.map(g=>
            el("section","",el("h2","",g.label),...g.tasks.map(task))));
    }
    render();
    document.body.classList.add("compact");
    document.body.replaceChildren(root);
    window.addEventListener("pagehide",stop);
    document.addEventListener("visibilitychange",()=>{if(document.hidden && playing){stop();render();}});
}
