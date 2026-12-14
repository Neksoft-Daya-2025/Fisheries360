//! Cost reclassification from posted expenses, with immutable source provenance.
use super::*;
pub const KINDS:&[&str]=&["biologicalPolicies","batchCostAllocations","harvestCostTransfers","saleCostReleases"];
fn total(d:&Value,k:&str,link:&str,id:&str)->i64{rows(d,k).iter().filter(|r|r["reversed"]!=true&&r[link]==id).map(|r|r["amountPaise"].as_i64().unwrap_or(0)).sum()}
fn source_account(k:&str,r:&Value)->Result<String>{Ok(match k{"feed"=>"Feed expense".into(),"treatments"=>"Treatment expense".into(),"expenses"=>format!("{} expense",r["category"].as_str().ok_or("Expense category missing.")?),_=>return Err("Allocate posted feed, treatment or operating expenses only.".into())})}
pub fn apply(d:&mut Value,k:&str,v:&Value,rid:&str)->Result<Value>{
 let on=date(v,"date")?;
 if k=="biologicalPolicies"{let from=date(v,"effectiveFrom")?;let until=date(v,"effectiveTo")?;if until<from{return Err("Policy end precedes its start.".into())}return Ok(json!({"date":on,"name":s(v,"name")?,"effectiveFrom":from,"effectiveTo":until,"reference":s(v,"reference")?,"basis":choice(v,"basis",&["Reviewed actual cost"])?}))}
 let amount=paise(v,"amount")?;let reason=s(v,"reason")?;
 match k{
 "batchCostAllocations"=>{
 let policy=reference(d,"biologicalPolicies",v,"policyId")?;after(&on,&policy)?;if on.as_str()<policy["effectiveFrom"].as_str().unwrap()||on.as_str()>policy["effectiveTo"].as_str().unwrap(){return Err("Allocation is outside the policy's effective dates.".into())}
 let batch=reference(d,"batches",v,"batchId")?;after(&on,&batch)?;let source_kind=choice(v,"sourceKind",&["feed","treatments","expenses"])?;let source=reference(d,&source_kind,v,"sourceId")?;after(&on,&source)?;
 if source_kind!="expenses"&&source["batchId"]!=batch["id"]{return Err("Consumption must be allocated to its original batch.".into())}
 let already:i64=rows(d,k).iter().filter(|r|r["reversed"]!=true&&r["sourceKind"]==source_kind&&r["sourceId"]==source["id"]).map(|r|r["amountPaise"].as_i64().unwrap_or(0)).sum();
 let cost=source[if source_kind=="expenses"{"amountPaise"}else{"costPaise"}].as_i64().ok_or("Source has no posted cost.")?;
 if amount>cost-already{return Err("Allocation exceeds the unallocated posted source cost.".into())}
 post(d,rid,&on,"Biological work in progress",&source_account(&source_kind,&source)?,amount);
 Ok(json!({"date":on,"policyId":policy["id"],"batchId":batch["id"],"sourceKind":source_kind,"sourceId":source["id"],"amountPaise":amount,"reason":reason}))
 },
 "harvestCostTransfers"=>{
 let harvest=reference(d,"harvests",v,"harvestId")?;after(&on,&harvest)?;let batch=harvest["batchId"].as_str().ok_or("Harvest batch missing.")?;
 if rows(d,"batchCostAllocations").iter().any(|r|r["reversed"]!=true&&r["batchId"]==batch&&r["date"].as_str().unwrap_or("")>on.as_str()){return Err("Transfer date precedes a batch allocation.".into())}
 let available=total(d,"batchCostAllocations","batchId",batch)-total(d,k,"batchId",batch);if amount>available{return Err("Transfer exceeds untransferred batch WIP.".into())}
 post(d,rid,&on,"Harvest inventory", "Biological work in progress",amount);Ok(json!({"date":on,"harvestId":harvest["id"],"batchId":batch,"amountPaise":amount,"reason":reason}))
 },
 "saleCostReleases"=>{
 let sale=reference(d,"sales",v,"saleId")?;after(&on,&sale)?;let harvest=sale["harvestId"].as_str().ok_or("Sale harvest missing.")?;
 if rows(d,"customerCreditNotes").iter().any(|r|r["reversed"]!=true&&r["saleId"]==sale["id"]&&r["type"]=="Return"){return Err("Reverse produce returns before releasing sale cost.".into())}
 if rows(d,"harvestCostTransfers").iter().any(|r|r["reversed"]!=true&&r["harvestId"]==harvest&&r["date"].as_str().unwrap_or("")>on.as_str()){return Err("Cost release precedes a harvest transfer.".into())}
 let pool=total(d,"harvestCostTransfers","harvestId",harvest);let h=find(d,"harvests",harvest)?;let cap=(pool as f64*sale["weight"].as_f64().unwrap()/h["weight"].as_f64().unwrap()).round()as i64;
 if amount>pool-total(d,k,"harvestId",harvest)||amount>cap-total(d,k,"saleId",sale["id"].as_str().unwrap()){return Err("Cost release exceeds the sale's proportional share or remaining harvest value.".into())}
 post(d,rid,&on,"Fish cost of sales","Harvest inventory",amount);Ok(json!({"date":on,"saleId":sale["id"],"harvestId":harvest,"batchId":h["batchId"],"amountPaise":amount,"reason":reason}))
 },_=>Err("Unknown biological costing transaction.".into())
 }
}
pub fn reverse_checks(d:&Value,k:&str,id:&str)->Result<()>{
 let dependency=match k{
 "biologicalPolicies"=>rows(d,"batchCostAllocations").iter().any(|r|r["reversed"]!=true&&r["policyId"]==id),
 "batchCostAllocations"=>{let r=find(d,k,id)?;total(d,"harvestCostTransfers","batchId",r["batchId"].as_str().unwrap())>0},
 "harvestCostTransfers"=>{let r=find(d,k,id)?;total(d,"saleCostReleases","harvestId",r["harvestId"].as_str().unwrap())>0},
 "sales"=>total(d,"saleCostReleases","saleId",id)>0,
 "feed"|"treatments"|"expenses"=>rows(d,"batchCostAllocations").iter().any(|r|r["reversed"]!=true&&r["sourceKind"]==k&&r["sourceId"]==id),_=>false};
 if dependency{return Err("Reverse dependent biological costing entries first.".into())}Ok(())
}
pub fn return_check(d:&Value,sale:&str)->Result<()>{if total(d,"saleCostReleases","saleId",sale)>0{return Err("Reverse this sale's cost release before posting a produce return; re-release the reviewed net cost afterwards.".into())}Ok(())}
