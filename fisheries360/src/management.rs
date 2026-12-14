use super::*;
pub const KINDS: &[&str] = &["costCentres", "projects"];
pub const COST_KINDS: &[&str] = &["expenses", "feed", "treatments", "payroll", "payrollRuns", "assets"];
pub const BUDGET_CATEGORIES: &[&str] = &["Electricity","Fuel","Repairs","Transport","Rent","Other","Feed","Treatment","Payroll","Capital","All costs"];

pub fn key<'a>(v: &'a Value, field: &str) -> Option<&'a str> {
    v[field].as_str().filter(|s| !s.is_empty())
}
pub fn same_scope(a:&Value,b:&Value)->bool {
    ["costCentreId","projectId"].iter().all(|k|key(a,k)==key(b,k))
}
fn matches_scope(budget:&Value,entry:&Value)->bool {
    ["costCentreId","projectId"].iter().all(|k|key(budget,k).is_none_or(|id|key(entry,k)==Some(id)))
}
pub fn dimensions(d:&Value,v:&Value)->Result<Value> {
    let mut centre=key(v,"costCentreId").map(str::to_owned);
    let project=if let Some(id)=key(v,"projectId") {
        let p=find(d,"projects",id)?;
        if p["status"]!="Active" {return Err("The selected project is closed.".into());}
        if let Some(parent)=key(&p,"costCentreId") {
            if centre.as_deref().is_some_and(|c|c!=parent) {return Err("Cost centre must match the project's assigned centre.".into());}
            centre=Some(parent.to_owned());
        }
        Some(id.to_owned())
    } else {None};
    if let Some(id)=&centre {
        if find(d,"costCentres",id)?["status"]!="Active" {return Err("The selected cost centre is closed.".into());}
    }
    Ok(json!({"costCentreId":centre,"projectId":project}))
}
pub fn master(d:&Value,k:&str,v:&Value,exclude:Option<&str>)->Result<Value> {
    let name=s(v,"name")?;let code=s(v,"code")?.to_uppercase();
    if code.len()>32||!code.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'||c=='_') {return Err("Use a 1-32 character letter/number code.".into());}
    if rows(d,k).iter().any(|r|r["id"].as_str()!=exclude&&(r["code"]==code||r["name"].as_str().is_some_and(|n|n.eq_ignore_ascii_case(&name)))) {return Err("Code or name already exists in this farm.".into());}
    let mut record=json!({"date":date(v,"date")?,"name":name,"code":code,"description":s(v,"description")?,"status":choice(v,"status",&["Active","Closed"])?});
    if k=="projects" {
        let centre=key(v,"costCentreId");
        if let Some(id)=centre {
            let parent=find(d,"costCentres",id)?;
            if record["status"]=="Active"&&parent["status"]!="Active" {return Err("An active project needs an active assigned cost centre.".into());}
        }
        record["costCentreId"]=json!(centre);
        if let Some(id)=exclude {
            let old=find(d,k,id)?;
            if old["costCentreId"]!=record["costCentreId"]&&["budgets","expenses","feed","treatments","payroll","payrollRuns","assets","batches"].iter().any(|kind|rows(d,kind).iter().any(|r|r["projectId"]==id)) {
                return Err("A used project's cost centre cannot change. Create a new project for reassignment.".into());
            }
        }
    }
    Ok(record)
}
pub fn apply(d:&Value,k:&str,v:&Value)->Result<Value> {master(d,k,v,None)}

pub fn cost(k:&str,r:&Value)->Option<(String,i64)> {
    let (category,amount)=match k {
        "expenses"=>(r["category"].as_str()?.to_owned(),r["amountPaise"].as_i64().unwrap_or(0)),
        "feed"=>("Feed".into(),r["costPaise"].as_i64().unwrap_or(0)),
        "treatments"=>("Treatment".into(),r["costPaise"].as_i64().unwrap_or(0)),
        "payroll"|"payrollRuns"=>("Payroll".into(),r["amountPaise"].as_i64().unwrap_or(0)),
        "assets"=>("Capital".into(),r["amountPaise"].as_i64().unwrap_or(0)),
        _=>return None,
    };
    Some((category,amount))
}
pub fn spent(d:&Value,budget:&Value)->Result<i64> {
    let mut total=0i64;
    for kind in COST_KINDS {
        for r in rows(d,kind).iter().filter(|r|r["reversed"]!=true&&r["date"].as_str().unwrap_or("").starts_with(budget["month"].as_str().unwrap_or("!"))&&matches_scope(budget,r)) {
            if let Some((category,amount))=cost(kind,r) {
                if budget["category"]=="All costs"||budget["category"]==category {total=total.checked_add(amount).ok_or("Cost total exceeds the supported range.")?;}
            }
        }
    }
    Ok(total)
}
pub fn check(d:&Value,entry:&Value,category:&str,amount:i64)->Result<()> {
    let month=entry["date"].as_str().and_then(|s|s.get(..7)).ok_or("A valid cost posting date is required.")?;
    for b in rows(d,"budgets").iter().filter(|b|b["reversed"]!=true&&b["month"]==month&&(b["category"]=="All costs"||b["category"]==category)&&matches_scope(b,entry)) {
        let limit=rows(d,"budgetAmendments").iter().rev().find(|a|a["reversed"]!=true&&a["budgetId"]==b["id"]).unwrap_or(b)["amountPaise"].as_i64().unwrap_or(0);
        if spent(d,b)?.checked_add(amount).ok_or("Cost total exceeds the supported range.")?>limit {
            return Err("This cost exceeds an applicable farm, cost-centre or project budget. Post an approved amendment first.".into());
        }
    }
    Ok(())
}

pub fn summary(d:&Value)->Result<Value> {
    let mut budgets=vec![];
    for b in rows(d,"budgets").iter().filter(|b|b["reversed"]!=true) {
        let limit=rows(d,"budgetAmendments").iter().rev().find(|a|a["reversed"]!=true&&a["budgetId"]==b["id"]).unwrap_or(b)["amountPaise"].as_i64().unwrap_or(0);
        budgets.push(json!({"id":b["id"],"spentPaise":spent(d,b)?,"effectiveLimitPaise":limit}));
    }
    let mut groups:std::collections::BTreeMap<(String,String,String,String),i64>=std::collections::BTreeMap::new();
    for kind in COST_KINDS {
        for r in rows(d,kind).iter().filter(|r|r["reversed"]!=true) {
            if let Some((category,amount))=cost(kind,r) {
                let month=r["date"].as_str().and_then(|s|s.get(..7)).unwrap_or("").to_owned();
                let key=(month,category,key(r,"costCentreId").unwrap_or("").into(),key(r,"projectId").unwrap_or("").into());
                let value=groups.entry(key).or_default();*value=value.checked_add(amount).ok_or("Cost total exceeds the supported range.")?;
            }
        }
    }
    let costs=groups.into_iter().map(|((month,category,centre,project),amount)|json!({"month":month,"category":category,"costCentreId":if centre.is_empty(){None}else{Some(centre)},"projectId":if project.is_empty(){None}else{Some(project)},"amountPaise":amount})).collect::<Vec<_>>();
    Ok(json!({"budgets":budgets,"costs":costs}))
}
