const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync(require.resolve('../monitoring.js'),'utf8');
const noop=()=>{};
const pen=new Proxy({createRadialGradient:()=>({addColorStop:noop})},{get:(o,k)=>o[k]??noop});
const controls=Object.fromEntries(['record','toggle','expand','trails','compact','info','zoom'].map(id=>['#radar-'+id,{}]));
controls["#radar-compact"].setAttribute=noop;
const root={classList:{toggle:noop},querySelectorAll:()=>[],isConnected:true,querySelector:id=>id==='canvas'?{style:{},getContext:()=>pen}:controls[id]};
let allowed=true,scheduled=false;
const motion={matches:false,addEventListener:noop,removeEventListener:noop};
const data={demo:true,ponds:[{id:'a',name:'North'},{id:'b',name:'East'}],fishObservations:[
 {pondId:'a',date:'2026-01-02',estimatedCount:42,depth:0.5,zone:'Inlet'},
 {pondId:'a',date:'2026-01-01',estimatedCount:14},
 {pondId:'b',date:'2026-01-03',estimatedCount:0}
]};
const slot={innerHTML:"",querySelector(){return this.innerHTML?root:null},replaceChildren(){this.innerHTML=""}};
const play={focus:noop},stop={},body={},device={value:"a",options:[{value:"a"},{value:"b"}]};
const preview={isConnected:true,querySelector:id=>({"#preview-play":play,"#preview-stop":stop,"#preview-body":body,"#preview-device":device})[id]};
let page="overview";
const storage=new Map();
const sessionStorage={getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)};
const ctx=vm.createContext({sessionStorage,data,user:{id:1},selectedFarm:1,hasPermission:()=>allowed,current:()=>page,
 list:k=>data[k],esc:String,num:String,measurementTime:r=>Date.parse(r.date),readingTime:noop,
 window:{matchMedia:()=>motion},document:{querySelector:id=>id==="#preview-radar"?slot:preview,addEventListener:noop,removeEventListener:noop},
 api:async(_,method,{deviceId})=>({simulated:true,pondId:deviceId,frames:[{},{},{}]}),
 drawWaterPreview:noop,stepWaterPreview:noop,setInterval:()=>1,clearInterval:noop,toast:msg=>assert.fail(msg),
 requestAnimationFrame:()=>{scheduled=true;return 1},cancelAnimationFrame:()=>{scheduled=false}});
const run=code=>vm.runInContext(code,ctx);
run(source.slice(source.indexOf('let stopRadar='),source.indexOf('function iotContent()')));
run(source.slice(source.indexOf('let waterPreview ='),source.indexOf('function waterPreviewPanel()')));
run(source.slice(source.indexOf('function stepWaterPreview(')));
assert(!source.slice(source.indexOf('function iotContent()'),source.indexOf('let simulatorSelection')).includes("fishRadarPanel"));
async function check(){
 run("bindWaterPreview()");
 assert.equal(run('fishRadarPanel()'),'');
 await play.onclick();
 assert(scheduled);
 assert.match(slot.innerHTML,/Simulation/);
 controls["#radar-compact"].onclick();
 assert.equal(controls["#radar-compact"].textContent,"Show details");
 controls["#radar-compact"].onclick();
 controls["#radar-zoom"].value="1.5";
 controls["#radar-zoom"].onchange();
 assert.equal(run("waterPreview.radar.zoom"),1.5);
 assert.match(controls["#radar-info"].textContent,/of 36/);
 assert.match(controls['#radar-record'].innerHTML,/42/);
 allowed=false;assert.equal(run('fishRadarPanel()'),'');allowed=true;
 play.onclick();assert(!scheduled);
 run("bindWaterPreview()");assert(!scheduled);
 play.onclick();assert(scheduled);
 device.value="b";await device.onchange();
 assert.match(controls['#radar-record'].innerHTML,/East/);
 assert.match(controls['#radar-record'].innerHTML,/<dd>0<\/dd>/);
 controls['#radar-toggle'].onclick();assert(!scheduled);
 stop.onclick();assert.equal(slot.innerHTML,"");assert(body.hidden);
 motion.matches=true;await play.onclick();assert(!scheduled);
 controls['#radar-toggle'].onclick();assert(scheduled);
 ctx.selectedFarm=2;run("bindWaterPreview()");assert(!scheduled);assert.equal(slot.innerHTML,"");
 motion.matches=false;await play.onclick();assert(scheduled);
 page="iot";run("bindWaterPreview()");assert(!scheduled);assert.equal(slot.innerHTML,"");
 assert(run("waterPreview!==null"));
 run("waterPreview.startedAt-=3600000");
 page="overview";ctx.user={id:1};run("bindWaterPreview()");
 assert(scheduled);assert.equal(run("waterPreview.history.length"),15);
 assert(run("waterPreview.tick>=1800"));
 play.onclick();assert(!scheduled);
 run("detachPreviewRadar();waterPreview=null");
 await run("bindWaterPreview()");
 assert(run("waterPreview.paused"));assert(!scheduled);
 play.onclick();assert(scheduled);
 stop.onclick();assert(run("waterPreview===null"));assert(!scheduled);
 assert.equal(storage.size,0);
 for(let i=0;i<36;i++)for(let t=0;t<400;t+=.5)assert(Math.hypot(...ctx.radarPosition(i,t,1.7))<1);
 console.log('Radar checks passed');
}
check().catch(e=>{console.error(e);process.exitCode=1});
