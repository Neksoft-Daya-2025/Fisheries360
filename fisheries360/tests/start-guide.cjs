const assert=require("node:assert/strict");
const fs=require("node:fs");
const vm=require("node:vm");
const js=fs.readFileSync(require.resolve("../website/site.js"),"utf8");

const storage=new Map();
function mount(dutch=false){
  const html=fs.readFileSync(require.resolve("../website/"+(dutch?"nl-":"")+"guide.html"),"utf8");
  const nodes={};
  for(const [,id] of html.matchAll(/id="([^"]+)"/g))nodes["#"+id]={id,nextElementSibling:{}};
  const find=id=>nodes[id];
  const fish=find("#start-fish");
  fish.options=[...html.matchAll(/<option(?: value="([^"]+)")?>([^<]+)<\/option>/g)].map(m=>({value:m[1]||m[2],text:m[2]}));
  fish.selectedIndex=0;
  Object.defineProperty(fish,"selectedOptions",{get(){return [fish.options[fish.selectedIndex]]}});
  Object.defineProperty(fish,"value",{get(){return fish.options[fish.selectedIndex].value},set(v){fish.selectedIndex=fish.options.findIndex(o=>o.value===v)}});
  const steps=[1,2,3].map(()=>({querySelector:()=>({focus(){}})}));
  const choices=[...html.matchAll(/data-system="(\w+)"/g)].map(m=>({dataset:{system:m[1]}}));
  const checks=Object.values(nodes).filter(n=>n.id.startsWith("prep-"));
  const methods=[{checked:true},{checked:false}],back={};
  const lists={"[data-stage]":steps,"[data-system]":choices,"[data-back]":[back],".checks input":checks,'input[name="water-method"]':methods};
  const card={scrollIntoView(){},querySelectorAll:s=>lists[s]};
  nodes["#start-app"]=new URL("https://www.fisheries360.com/app#overview");
  const localStorage={getItem:k=>storage.get(k)??null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)};
  vm.runInNewContext(js.slice(js.indexOf("const copy ="),js.indexOf('document.querySelectorAll(".languages'))+js.slice(js.indexOf("function bindStartGuide"),js.indexOf("const startGuide="))+"bindStartGuide(card)",{find,card,localStorage,dutch});
  return {find,choices,checks,methods,steps,back};
}
for(const [index,system] of ["Earthen pond","Square cage","Tank"].entries()){
  const page=mount();
  page.choices[index].onclick();
  assert(!page.steps[1].hidden);
  page.methods[1].checked=true;
  page.methods[1].onchange();
  page.find("#start-next").onclick();
  assert.match(page.find("#start-summary").textContent,new RegExp(system));
  assert.match(page.find("#prep-water").nextElementSibling.textContent,/gateway/);
  assert.equal(page.find("#start-app").pathname+page.find("#start-app").hash,"/app#onboarding");
  for(const box of page.checks){box.checked=true;box.onchange();}
  const localized=mount(true);
  assert.equal(localized.find("#progress").textContent,"Klaar om de kwekerij in te richten");
  assert.match(localized.find("#start-help").href,/^nl-/);
  const resumed=mount();
  assert(!resumed.steps[2].hidden);
  assert.equal(resumed.find("#progress").textContent,"Ready for farm setup");
  resumed.back.onclick();
  resumed.methods[1].checked=false;
  resumed.methods[0].onchange();
  resumed.find("#start-next").onclick();
  assert.match(resumed.find("#prep-water").nextElementSibling.textContent,/water test/);
  assert.equal(resumed.find("#prep-water").checked,false);
  resumed.find("#start-reset").onclick();
  assert.equal(storage.size,0);
}
console.log("Passed farm choices, sensor and manual plans, app link, resume, back and reset.");
