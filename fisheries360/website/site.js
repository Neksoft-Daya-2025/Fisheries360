"use strict";
const find = selector => document.querySelector(selector);
const menu = find("#menu");
function toggleMenu(open) {
  menu.setAttribute("aria-expanded", String(open));
  find("#links").classList.toggle("open", open);
}
menu.onclick = () => toggleMenu(menu.getAttribute("aria-expanded") !== "true");
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && menu.getAttribute("aria-expanded")==="true") {
    toggleMenu(false);
    menu.focus();
  }
});
document.addEventListener("click", event => {
  if (!menu.contains(event.target)) toggleMenu(false);
});
if (location.port==="3600" && ["127.0.0.1","localhost"].includes(location.hostname)) {
  document.querySelectorAll('a[href="http://localhost:3600/#overview"]').forEach(a=>a.href="/#overview");
}

function bindStartGuide(card){
 const key="fisheries360.guide.v1";
 const systems={
  pond:["Earthen pond","Note the pond name and surface area in hectares."],
  cage:["Square cage","Give the cage a name. Measure one side and the underwater net depth. Use one pond record per cage."],
  tank:["Tank","Note the tank label and surface area. Keep each tank’s readings separate."]
 };
 const species=find("#start-fish"), next=find("#start-next"), reset=find("#start-reset");
 const methods=[...card.querySelectorAll('input[name="water-method"]')];
 const checks=[...card.querySelectorAll(".checks input")];
 const stages=[...card.querySelectorAll("[data-stage]")];
 const setupLink=find("#start-app");
 // Keep the hosted /app path or the local ERP root when opening guided setup.
 setupLink.hash="onboarding";
 let page=1, system="";
 function storageNotice(){
  find("#start-save").textContent="Browser storage is unavailable. Progress lasts until you leave this page.";
 }
 function persist(){
  try{
   if(!system){localStorage.removeItem(key);return;}
   localStorage.setItem(key,JSON.stringify({page,system,fish:species.value,sensor:methods[1].checked,
    done:checks.filter(input=>input.checked).map(input=>input.id)}));
  }catch{storageNotice();}
 }
 function progress(){
  const done=checks.filter(input=>input.checked).length;
  find("#progress").textContent=done===checks.length?"Ready for farm setup":done+" of "+checks.length+" ready";
 }
 function plan(){
  const [name,tip]=systems[system], sensor=methods[1].checked;
  const fish=species.selectedIndex<3?species.value:"your fish";
  find("#start-summary").textContent=[name,species.value,sensor?"Connected sensors":"Manual tests"].join(" · ");
  find("#prep-system").nextElementSibling.textContent=tip;
  find("#prep-fish").nextElementSibling.textContent="For "+fish+", prepare the stocking date, number of fish and average weight in grams.";
  find("#prep-water").nextElementSibling.textContent=sensor
   ?"Find your gateway model and connection type. Register it in the IoT Command Centre after adding the pond or tank."
   :"Bring a water test with the date, time and temperature. Include oxygen and pH if measured.";
  const help=find("#start-help");
  help.href=system==="cage"?"operations.html#volume":"water.html";
  help.textContent=system==="cage"?"Cage calculator ↗":"Water guide ↗";
  progress();
 }
 function show(step,focus=true){
  page=step;
  if(page===3)plan();
  stages.forEach((section,i)=>section.hidden=i!==page-1);
  find("#start-step").textContent="Step "+page+" of 3";
  find("#start-progress").value=page;
  reset.hidden=!system;
  if(focus){
   persist();
   stages[page-1].querySelector("h2").focus({preventScroll:true});
   card.scrollIntoView({block:"start"});
  }
 }
 for(const choice of card.querySelectorAll("[data-system]"))choice.onclick=()=>{
  if(system!==choice.dataset.system)find("#prep-system").checked=false;
  system=choice.dataset.system;
  show(2);
 };
 species.onchange=()=>{find("#prep-fish").checked=false;persist();};
 for(const method of methods)method.onchange=()=>{find("#prep-water").checked=false;persist();};
 for(const input of checks)input.onchange=()=>{progress();persist();};
 for(const button of card.querySelectorAll("[data-back]"))button.onclick=()=>show(page-1);
 next.onclick=()=>show(3);
 reset.onclick=()=>{
  system="";species.selectedIndex=0;methods[0].checked=true;
  checks.forEach(input=>input.checked=false);
  show(1);
 };
 try{
  const saved=JSON.parse(localStorage.getItem(key));
  if(saved&&Object.hasOwn(systems,saved.system)&&[1,2,3].includes(saved.page)&&
     [...species.options].some(o=>o.value===saved.fish)&&Array.isArray(saved.done)){
   system=saved.system;species.value=saved.fish;
   methods[saved.sensor===true?1:0].checked=true;
   checks.forEach(input=>input.checked=saved.done.includes(input.id));
   show(saved.page,false);
  }
 }catch{storageNotice();}
}
const startGuide=find("[data-start-guide]");
if(startGuide)bindStartGuide(startGuide);
const number = value => value.toLocaleString("en-IN",{maximumFractionDigits:2});
const form = find("#calculator");
if(form){
  const result = form.querySelector("output");
  function calculate(){
    const inputs=[...form.querySelectorAll("input")];
    const [a,b,c,d]=inputs.map(input=>input.valueAsNumber);
    if(inputs.some(input=>!input.validity.valid)){
      result.textContent="Check all fields for missing or invalid numbers.";
      return;
    }
    if(d===undefined){
      result.textContent=c>0?"₹"+number(a*b/c)+" per kg gained · ₹"+number(a*b)+" total feed cost":"Enter a weight gain greater than zero.";
      return;
    }
    const caught=Math.floor(a*Math.round(c*10)/1000);
    const kg=caught*b/1000;
    result.textContent=number(caught)+" fish · "+number(kg)+" kg · ₹"+number(kg*d)+" gross sales · "+number(a-caught)+" fish left";
  }
  form.oninput=calculate;
  form.onreset=()=>requestAnimationFrame(calculate);
  form.onsubmit=event=>event.preventDefault();
  calculate();
}

if(find("#meters")){
  const series=[
    ["Temperature","°C",[26,26.2,26.3,26.5,26.7,26.8,27,27.2,27,26.9,26.7,26.5,26.3,26.1]],
    ["Oxygen","mg/L",[6.4,5.9,5.2,4.6,4.1,3.5,3.1,4.2,5.3,5.6,6,6.2,6.3,6.4]],
    ["pH","",[7.4,7.4,7.3,7.3,7.3,7.2,7.1,7,7.1,7.2,7.2,7.3,7.4,7.4]],
    ["Turbidity","NTU",[18,19,22,24,30,39,56,81,95,72,52,32,23,20]]
  ];
  const cageSeries=series.map(([label,unit,values],i)=>[label,unit,
    values.map(v=>Number((v+[0.5,-0.2,0.1,-3][i]).toFixed(1)))]);
  let selected=cageSeries;
  document.querySelectorAll("[data-location]").forEach(button=>button.onclick=()=>{
    selected=button.dataset.location==="pond"?series:cageSeries;
    find("#station-name").textContent=selected===series?"North pond · Rohu":"Cage A1 · Rohu";
    document.querySelectorAll("[data-location]").forEach(b=>b.setAttribute("aria-pressed",String(b===button)));
    step=0;
    schedule();
  });
  let step=0,paused=window.matchMedia("(prefers-reduced-motion: reduce)").matches,stopped=false;
  let startedAt=Date.now(),timer;
  function draw(trace=false){
    const alerts=[];
    find("#meters").innerHTML=selected.map(([name,unit,values],i)=>{
      const value=values[step];
      const issue=i===1&&value<5?"Low oxygen":i===3&&value>40?"High turbidity":"";
      if(issue)alerts.push(issue);
      const low=Math.min(...values), spread=Math.max(...values)-low;
      const points=Array.from({length:10},(_,n)=>{
        const v=values[Math.max(0,step-9+n)];
        return (n*22+1)+","+(59-(v-low)*52/spread);
      }).join(" ");
      return `<article class="${issue?"alarm":""}${trace?" trace":""}"><span>${name}</span><strong>${value} <small>${unit}</small></strong>
       <svg viewBox="0 0 205 68" aria-hidden="true"><polyline pathLength="1" points="${points}" fill="none" stroke="currentColor" stroke-width="2.5"/><circle cx="199" cy="${59-(value-low)*52/spread}" r="4" fill="currentColor"/></svg>
       <small>${issue||"Within demo limits"}</small></article>`;
    }).join("");
    const message=alerts.join(" · ")||(step>=11?"Both alerts cleared":"No active alerts");
    if(find("#status").textContent!==message)find("#status").textContent=message;
    find("#clock").textContent=stopped?"Stopped":(paused?"Paused":"Running")+" · "+step*2+" s into cycle";
    find("#pause").textContent=stopped?"Start":paused?"Play":"Pause";
    find("#stop").disabled=stopped;
    document.querySelectorAll("[data-step]").forEach(b=>b.setAttribute("aria-pressed",String(+b.dataset.step===step)));
  }
  function schedule(trace=true,resetClock=true){
    clearInterval(timer);
    if(resetClock)startedAt=Date.now()-step*2000;
    function update(){
      step=Math.floor(Math.max(0,Date.now()-startedAt)/2000)%selected[0][2].length;
      draw();
    }
    if(!resetClock&&!paused&&!document.hidden)update();
    else draw(trace);
    if(!paused&&!document.hidden)timer=setInterval(update,2000);
  }
  find("#pause").onclick=()=>{stopped=false;paused=!paused;schedule(false)};
  find("#stop").onclick=()=>{step=0;stopped=paused=true;schedule(false)};
  find("#restart").onclick=()=>{step=0;stopped=paused=false;schedule()};
  document.querySelectorAll("[data-step]").forEach(b=>b.onclick=()=>{
    step=Number(b.dataset.step);stopped=false;schedule();
  });
  document.addEventListener("visibilitychange",()=>schedule(false,false));
  schedule();
}

const volume=find("#volume-form");
if(volume){
  const calculate=()=>{
    const inputs=[...volume.querySelectorAll("input")];
    const [side,depth,count]=inputs.map(input=>input.valueAsNumber);
    const fmt=n=>n.toLocaleString("en-IN",{maximumFractionDigits:6});
    const area=side*side, size=area*depth;
    volume.querySelector("output").textContent=inputs.every(input=>input.validity.valid)
      ?fmt(area)+" m² footprint · "+fmt(area/10000)+" ha per cage · "+fmt(size)+" m³ per cage · "+fmt(size*count)+" m³ total"
      :"Enter positive dimensions and a whole number of cages.";
  };
  volume.oninput=calculate;
  volume.onreset=()=>requestAnimationFrame(calculate);
  volume.onsubmit=e=>e.preventDefault();
  calculate();
}

// Content stays fully visible without JavaScript or IntersectionObserver.
const motionButton=find("#motion-toggle");
const reducedMotion=window.matchMedia("(prefers-reduced-motion: reduce)");
let motionPaused=false;
let syncMotion=()=>{};
if(motionButton){
  try{motionPaused=sessionStorage.getItem("f360-motion")==="paused"}catch{}
  function applyMotion(){
    const label=motionPaused?"Resume page animations":"Pause page animations";
    document.documentElement.classList.toggle("motion-off",motionPaused);
    motionButton.hidden=reducedMotion.matches;
    motionButton.title=label;
    motionButton.setAttribute("aria-label",label);
    syncMotion();
  }
  motionButton.onclick=()=>{
    motionPaused=!motionPaused;
    try{sessionStorage.setItem("f360-motion",motionPaused?"paused":"playing")}catch{}
    applyMotion();
  };
  reducedMotion.addEventListener("change",applyMotion);
  applyMotion();
}

if("IntersectionObserver" in window){
  const reveal=new IntersectionObserver(entries=>{
    let order=0;
    for(const entry of entries){
      if(!entry.isIntersecting)continue;
      const element=entry.target;
      reveal.unobserve(element);
      if(motionPaused||reducedMotion.matches||entry.boundingClientRect.top<0)continue;
      element.style.setProperty("--delay",Math.min(order++,3)*65+"ms");
      element.classList.add("enter-surface");
    }
  });
  document.querySelectorAll([
    ".fish-story figure",".statement",".overview",".kit",".instruments article",
    ".feature-list a",".steps a",".finale",".field-example h2",".field-example dl>div",".rows article",
    ".tool>div",".tool form",".checks label","details",".instruments-detail img",
    ".paths>div",".explain>div",".end .wrap"
  ].join(",")).forEach(element=>reveal.observe(element));
}

document.querySelectorAll("form output").forEach(output=>{
  let update;
  const highlight=()=>{
    clearTimeout(update);
    output.classList.remove("changed");
    if(!reducedMotion.matches&&!motionPaused)
      update=setTimeout(()=>output.classList.add("changed"),140);
  };
  output.form.addEventListener("input",highlight);
  output.form.addEventListener("reset",highlight);
});

const shoal=find("#shoal");
if(shoal){
  let visible=true;
  syncMotion=()=>shoal.contentWindow?.postMessage({
    compact:true,visible,paused:motionPaused,width:shoal.clientWidth,height:shoal.clientHeight,
    stops:[],y:0,night:0,fade:0
  },"*");
  window.addEventListener("message",event=>{
    if(event.source===shoal.contentWindow&&event.data==="fisheries-koi-ready")
      shoal.parentElement.classList.add("ready");
  });
  shoal.addEventListener("load",syncMotion);
  if("ResizeObserver" in window)new ResizeObserver(syncMotion).observe(shoal);
  else window.addEventListener("resize",syncMotion);
  if("IntersectionObserver" in window){
    new IntersectionObserver(([entry])=>{
      visible=entry.isIntersecting;
      syncMotion();
    }).observe(shoal);
  }
  syncMotion();
}

const frame=find("#surface");
if(frame){
  const stock=[
    ["Rohu",3200,750,5.9,26.5],["Catla",2400,820,6.3,26.2],["Rohu",9976,420,5.4,27.1]
  ];
  const units=[...document.querySelectorAll("[data-unit]")];
  units.forEach(button=>button.onclick=()=>{
    units.forEach(b=>b.setAttribute("aria-pressed",String(b===button)));
    const [species,count,grams,oxygen,temp]=stock[+button.dataset.unit];
    const values=[["Stock · "+species,number(count),"fish"],["Avg. per fish",grams,"g"],["Est. total weight",number(count*grams/1000),"kg"],["Oxygen",oxygen,"mg/L"],["Temperature",temp,"°C"]];
    find("#stock").innerHTML=values.map(([label,value,unit])=>`<div><span>${label}</span><b>${value} <small>${unit}</small></b></div>`).join("");
    const half=count/2;
    find("#catch-example").textContent=button.textContent+" · Catching half would mean "+
      number(half)+" fish × "+grams+" g each ≈ "+number(half*grams/1000)+" kg. "+
      number(count-half)+" fish would remain.";
  });
  units[0].click();
  let pond=false, pointer=null, pending=false;
  const sections=[".hero","#rounds","#units","#equipment","#work","#night"].map(find);
  const clamp=x=>Math.min(1,Math.max(0,x));
  function sync(){
    pending=false;
    const h=innerHeight, y=scrollY;
    const stops=sections.map((el,i)=>{
      const r=el.getBoundingClientRect();
      return Math.min(document.documentElement.scrollHeight-h,y+r.top+(i===2?r.height/2-h*.5:i===0?0:-h*.24));
    });
    stops[0]=0;
    const fade=clamp((y/h-.08)/.66);
    find("#scene").style.opacity=String(1-fade);
    frame.contentWindow?.postMessage({paused:motionPaused,width:frame.clientWidth,height:frame.clientHeight,pond,pointer,y,stops,fade,night:clamp(1-find("#night").getBoundingClientRect().top/h)},"*");
  }
  function enqueue(){if(!pending){pending=true;requestAnimationFrame(sync)}}
  syncMotion=enqueue;
  frame.addEventListener("load",enqueue);
  window.addEventListener("load",enqueue);
  window.addEventListener("scroll",enqueue,{passive:true});
  window.addEventListener("resize",enqueue);
  window.addEventListener("pointermove",e=>{if(motionPaused||reducedMotion.matches)return;pointer=[e.clientX/innerWidth,1-e.clientY/innerHeight];enqueue()});
  document.documentElement.addEventListener("pointerleave",()=>{pointer=null;enqueue()});
  const views=[...document.querySelectorAll("[data-view]")];
  views.forEach(button=>button.onclick=()=>{
    views.forEach(b=>b.setAttribute("aria-pressed",String(b===button)));
    pond=button.dataset.view==="pond";
    find("#scene").src=pond?"ponds.webp":"cages.webp";
    document.body.classList.toggle("pond-view",pond);
    enqueue();
  });
  enqueue();
}
