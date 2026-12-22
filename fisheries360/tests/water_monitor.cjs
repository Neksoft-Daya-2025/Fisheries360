const assert=require("node:assert/strict");
const fs=require("node:fs"),vm=require("node:vm");
const src=fs.readFileSync(require.resolve("../monitoring.js"),"utf8");
const time=new Date().toISOString(),p={id:"p1",oxygenMin:5};
const data={devices:[{id:"A",pondId:p.id}],monitoringProfiles:[],readings:[
 {id:"1",pondId:p.id,deviceId:"A",measuredAt:time,oxygen:4.2},
 {id:"2",pondId:p.id,deviceId:"A",measuredAt:time,oxygen:7,demo:true},
 {id:"3",pondId:p.id,measuredAt:time,oxygen:6},
 {id:"4",pondId:"p2",measuredAt:time,oxygen:1}
]};
const ctx=vm.createContext({list:key=>data[key],waterMetrics:[["oxygen","Dissolved oxygen","mg/L"]],p});
const run=code=>vm.runInContext(code,ctx);
run(src.slice(src.indexOf("function measurementTime"),src.indexOf("function waterAlerts"))+
 src.slice(src.indexOf("const monitorGroups"),src.indexOf("function monitoringContent")));
run("waterView.mode='Recorded'");
assert.equal(run("waterSeries(p,0).rows.length"),3);
run("waterView.mode='Live IoT'");
assert.equal(run("waterSeries(p,0).rows.length"),1);
assert.equal(run("waterSeries(p,0).problem"),"Below limit");
assert.equal(run("waterSeries(p,0).tone"),"risk");
data.readings[0].measuredAt="2020-01-01T00:00:00Z";
assert.equal(run("waterSeries(p,0).tone"),"old");
assert.equal(run("waterSeries(p,0).problem"),"Below limit");
run("waterView.hours=24");
assert.equal(run("waterWindow(p,'oxygen').length"),0);
data.devices=[];
assert.equal(run("waterSeries(p,0).tone"),"missing");
console.log("Water monitor source, threshold, freshness and period checks passed");
