const fs = require("node:fs");
const assert = require("node:assert/strict");
const vm = require("node:vm");
const path = require("node:path");
const root = path.join(__dirname,"..","website");
const read = file => fs.readFileSync(path.join(root,file),"utf8");
const pages = fs.readdirSync(root).filter(file=>file.endsWith(".html") && file!=="cages.html");
assert.equal(pages.length,20);
assert(read("cages.html").includes('content="0; url=operations.html#volume"'));
for(const page of pages){
  const html=read(page);
  const nl=page.startsWith("nl-");
  const counterpart=nl?page.slice(3):"nl-"+page;
  assert(html.includes('href="'+(nl?"nl-":"")+'features.html"'));
  assert(html.includes('hreflang="'+(nl?"en":"nl")+'" href="'+counterpart+'"'));
  assert(html.includes('Neksoft Consultancy B.V.') && html.includes('tel:+31648217892'));
  assert(!html.includes('href="cages.html'));
  assert(fs.readFileSync(path.join(root,"..","src","website.rs"),"utf8").includes('include_bytes!("../website/'+page+'")'));
  assert.equal(html.match(/<h1>/g)?.length,1);
  for(const [,target] of html.matchAll(/(?:href|src)="([^"]+)"/g)){
    if(target==="/app#overview"||target==="tel:+31648217892")continue;
    const [file,fragment]=target.split("#");
    assert(fs.existsSync(path.join(root,file||page)),page+" links to "+target);
    if(fragment)assert(read(file||page).includes('id="'+fragment+'"'),target);
  }
}
for(const [,file] of read("site.css").matchAll(/url\("([^"]+)"\)/g))assert(fs.existsSync(path.join(root,file)));
function mount(page,selected="#calculator"){
  const html=read(page+".html");
  const elements={};
  for(const [,id] of html.matchAll(/ id="([^"]+)"/g))elements["#"+id]={};
  const units=Array.from(html.matchAll(/data-unit="(\d+)"[^>]*>([^<]+)/g),match=>({
    dataset:{unit:match[1]},textContent:match[2],setAttribute(){},click(){this.onclick()}
  }));
  const section={getBoundingClientRect:()=>({top:700,height:450})};
  if(elements["#surface"]){
    elements[".hero"]=section;
    for(const id of ["#rounds","#units","#equipment","#work","#night"])Object.assign(elements[id],section);
    elements["#scene"].style={};
  }
  let fields,output;
  for(const [,id,body] of html.matchAll(/<form id="([^"]+)">([\s\S]*?)<\/form>/g)){
    const inputs=Array.from(body.matchAll(/type="number" required[^>]*?value="([^"]+)"/g),m=>({valueAsNumber:Number(m[1]),validity:{valid:true}}));
    const result={};
    Object.assign(elements["#"+id],{querySelector:()=>result,querySelectorAll:()=>inputs});
    if("#"+id===selected){fields=inputs;output=result;}
  }
  const messages=[];
  const flags=new Set();
  const toggle=elements["#motion-toggle"];
  toggle.setAttribute=(key,value)=>toggle[key]=value;
  const scene=elements["#shoal"]||elements["#surface"];
  Object.assign(scene,{
    contentWindow:{postMessage:payload=>messages.push(payload)},
    clientWidth:320,clientHeight:160,style:{},dataset:{src:"scene.htm"},
    hasAttribute(key){return key in this},
    addEventListener(type,fn){if(type==="load")this.load=fn}
  });
  const scenes=[{dataset:{step:"3"},setAttribute(){}}];
  const locations=["cage","pond"].map(location=>({dataset:{location},setAttribute(){}}));
  let now=0;
  const ctx={
    Date:class extends Date {static now(){return now;}},
    innerHeight:800,scrollY:0,requestAnimationFrame:fn=>fn(),
    document:{documentElement:{lang:page.startsWith("nl-")?"nl":"en",scrollHeight:4800,addEventListener(){},classList:{toggle(key,on){if(on)flags.add(key);else flags.delete(key)}}},querySelector:k=>elements[k],querySelectorAll:key=>key==="[data-step]"?scenes:key==="[data-location]"?locations:key==="[data-unit]"?units:[],addEventListener(){}},
    location:{},window:{matchMedia:()=>({matches:false,addEventListener(){}}),addEventListener(type,fn){if(type==="scroll")ctx.syncAfterScroll=fn}},
    clearInterval(){ctx.tick=null},setInterval(fn,ms){ctx.tick=()=>{now+=ms;fn();}}
  };
  vm.runInNewContext(read("site.js"),ctx);
  if(elements["#surface"]){
    assert.equal(scene.src,undefined);
    ctx.scrollY=420;
    ctx.syncAfterScroll();
  }
  assert.equal(scene.src,"scene.htm");
  scene.load();
  return {elements,output,fields,ctx,scenes,locations,messages,flags,units};
}
for(const page of pages){
  const {elements,messages,flags}=mount(page.slice(0,-5));
  const toggle=elements["#motion-toggle"];
  assert.equal(!!messages.at(-1).compact,!page.endsWith("index.html"));
  assert.equal(messages.at(-1).paused,false);
  toggle.onclick();
  assert.equal(messages.at(-1).paused,true);
  assert(flags.has("motion-off"));
  toggle.onclick();
  assert.equal(messages.at(-1).paused,false);
  assert(!flags.has("motion-off"));
}
assert.match(mount("nl-operations").output.textContent,/1.600 vissen · 1.200 kg · ₹210.000 bruto-omzet/);
assert.match(mount("nl-business").output.textContent,/₹63 per kg groei/);
assert.match(mount("nl-operations","#volume-form").output.textContent,/0,0036 ha per kooi/);
const dutchDemo=mount("nl-demo");
dutchDemo.scenes[0].onclick();
assert.equal(dutchDemo.elements["#status"].textContent,"Weinig zuurstof");
const home=mount("index");
assert.match(home.elements["#catch-example"].textContent,/1,200 kg/);
home.units[1].click();
assert.match(home.elements["#catch-example"].textContent,/984 kg/);
home.units[2].click();
assert.match(home.elements["#catch-example"].textContent,/2,094.96 kg/);
const cages=mount("operations","#volume-form");
assert.match(cages.output.textContent,/144 m³ per cage · 576 m³ total/);
cages.fields[0].valueAsNumber=5;
cages.elements["#volume-form"].oninput();
assert.match(cages.output.textContent,/100 m³ per cage · 400 m³ total/);
const calc=mount("operations");
assert.match(calc.output.textContent,/1,600 fish · 1,200 kg · ₹2,10,000 gross sales/);
calc.fields[2].valueAsNumber=100;
calc.elements["#calculator"].oninput();
assert.match(calc.output.textContent,/0 fish left$/);
const feed=mount("business");
assert.match(feed.output.textContent,/₹63 per kg gained/);
feed.fields[2].valueAsNumber=0;
feed.elements["#calculator"].oninput();
assert.match(feed.output.textContent,/weight gain greater than zero/);
const {ctx,elements,locations,scenes}=mount("demo");
const expected={0:"No active alerts",3:"Low oxygen",6:"Low oxygen · High turbidity",8:"High turbidity",11:"Both alerts cleared",14:"No active alerts"};
for(const location of locations){
  location.onclick();
  assert.equal(elements["#station-name"].textContent,location.dataset.location==="pond"?"North pond · Rohu":"Cage A1 · Rohu");
  for(let i=0;i<=14;i++){
    if(expected[i])assert.equal(elements["#status"].textContent,expected[i]);
    ctx.tick();
  }
}
scenes[0].onclick();
assert.equal(elements["#status"].textContent,"Low oxygen");
for(let i=0;i<14*150+8;i++)ctx.tick();
assert.equal(elements["#status"].textContent,"Both alerts cleared");
elements["#stop"].onclick();
assert.equal(ctx.tick,null);
assert.equal(elements["#clock"].textContent,"Stopped");
elements["#pause"].onclick();ctx.tick();
assert.match(elements["#clock"].textContent,/Running/);
console.log("Passed "+pages.length+" page motion controls, links, assets, catch examples, three calculators and both 28-second demo cycles.");
