//! Effective-dated, approved rule schedules. No statutory rate is silently inferred.
use super::*;
pub const KINDS:&[&str]=&["payrollRuleSets","payrollRules"];
const METHODS:&[&str]=&["Percent","Fixed","Annual slab","Annual tax percent","Annual rebate","Annual marginal relief"];
const ROUNDING:&[&str]=&["Paise","Nearest rupee","Ceiling rupee"];
fn money0(v:&Value,key:&str)->Result<i64> {if v[key].is_null(){Ok(0)}else{Ok((n(v,key,0.,1e9)?*100.).round()as i64)}}
fn upper(v:&Value)->Result<Option<i64>> {if v["upper"].is_null()||v["upper"]==""{Ok(None)}else{Ok(Some(money0(v,"upper")?))}}
fn rounding(v:&Value)->Result<String> {if v["rounding"].is_null(){Ok("Paise".into())}else{choice(v,"rounding",ROUNDING)}}
fn round(amount:i64,mode:&str)->Result<i64> {
    let value=match mode {"Nearest rupee"=>amount.checked_add(50).ok_or("Payroll amount overflow.")?/100*100,"Ceiling rupee"=>amount.checked_add(99).ok_or("Payroll amount overflow.")?/100*100,_=>amount};Ok(value)
}
fn percent(base:i64,parts:i64)->Result<i64> {
    i64::try_from((base as i128*parts as i128+500000)/1000000).map_err(|_|"Payroll calculation exceeds the supported range.".into())
}
pub fn apply(d:&Value,k:&str,v:&Value)->Result<Value> {
    let on=date(v,"date")?;
    if k=="payrollRuleSets" {
        let name=s(v,"name")?;unique(d,k,&name)?;
        let from=date(v,"effectiveFrom")?;let until=date(v,"effectiveTo")?;
        if until<from{return Err("Rule-set end must not precede its start.".into());}
        return Ok(json!({"date":on,"name":name,"effectiveFrom":from,"effectiveTo":until,"reference":s(v,"reference")?,"rounding":rounding(v)?}));
    }
    let set=reference(d,"payrollRuleSets",v,"ruleSetId")?;
    let code=s(v,"code")?.to_uppercase();
    if code.len()>32||!code.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'||c=='_'){return Err("Use a 1-32 character rule code.".into());}
    let method=choice(v,"method",METHODS)?;let component=choice(v,"component",&["Employee deduction","Employer contribution"])?;
    let annual=method.starts_with("Annual ");
    if annual&&component!="Employee deduction" {return Err("Annual tax schedules apply to employee withholding.".into());}
    let basis=if annual {"Annual projection".into()} else {choice(v,"basis",&["Basic","Gross"])?};
    let lower=money0(v,"lower")?;let upper=upper(v)?;
    if upper.is_some_and(|u|u<=lower){return Err("Upper bound must exceed the lower bound; leave it blank for no upper limit.".into());}
    let rate=if ["Percent","Annual slab","Annual tax percent"].contains(&method.as_str()){n(v,"rate",0.,100.)?}else{0.};
    let sequence=if v["sequence"].is_null(){0.}else{n(v,"sequence",0.,1000.)?};
    if sequence.fract()!=0. {return Err("Rule sequence must be a whole number.".into());}
    for old in rows(d,"payrollRules").iter().filter(|r|r["reversed"]!=true&&r["ruleSetId"]==set["id"]) {
        if annual&&method!="Annual slab"&&old["method"].as_str().unwrap_or("").starts_with("Annual ")&&old["method"]!="Annual slab"&&old["sequence"]==sequence as i64 {return Err("Annual adjustment rules need distinct sequence numbers.".into());}
        if method=="Annual slab"&&old["method"]=="Annual slab" {
            if old["code"]!=code {return Err("Use one annual slab schedule code per rule set.".into());}
            let old_low=old["lowerPaise"].as_i64().unwrap_or(0);let old_high=old["upperPaise"].as_i64().unwrap_or(i64::MAX);
            if lower<old_high&&old_low<upper.unwrap_or(i64::MAX){return Err("Annual tax slabs must not overlap.".into());}
        } else if old["code"]==code {return Err("This active rule code already exists in the rule set. Create a new schedule version to change it.".into());}
    }
    Ok(json!({"date":on,"ruleSetId":set["id"],"code":code,"name":s(v,"name")?,"component":component,"method":method,"basis":basis,"rateParts":(rate*10000.).round()as i64,"rate":rate,"fixedAmountPaise":money0(v,"fixedAmount")?,"baseCeilingPaise":money0(v,"baseCeiling")?,"lowerPaise":lower,"upperPaise":upper,"sequence":sequence as i64,"rounding":rounding(v)?,"reference":s(v,"reference")?}))
}
fn schedule(d:&Value,v:&Value)->Result<(Value,Vec<Value>)> {
    let set=reference(d,"payrollRuleSets",v,"ruleSetId")?;
    let start=date(v,"periodStart")?;let end=date(v,"periodEnd")?;
    if end<start||start[..7]!=end[..7] {return Err("Rule-based payroll must stay within one calendar month.".into());}
    if start.as_str()<set["effectiveFrom"].as_str().unwrap()||end.as_str()>set["effectiveTo"].as_str().unwrap(){return Err("This pay period is outside the approved rule set's effective dates.".into());}
    let mut selected=vec![];
    if let Some(ids)=v["ruleIds"].as_array() {
        if ids.is_empty()||ids.len()>128{return Err("A rule-based run needs 1-128 pinned rules.".into());}
        let mut unique=std::collections::BTreeSet::new();
        for id in ids {
            let id=id.as_str().ok_or("Invalid pinned payroll rule.")?;
            if !unique.insert(id){return Err("Duplicate pinned payroll rule.".into());}
            let r=find(d,"payrollRules",id)?;
            if r["ruleSetId"]!=set["id"]{return Err("Pinned rule belongs to another rule set.".into());}selected.push(r);
        }
    } else {selected=rows(d,"payrollRules").iter().filter(|r|r["reversed"]!=true&&r["ruleSetId"]==set["id"]).cloned().collect();}
    if selected.is_empty()||selected.len()>128{return Err("Post a complete rule schedule containing 1-128 rules before using it.".into());}
    Ok((set,selected))
}
pub fn freeze(d:&Value,v:&Value)->Result<Value> {
    let mut prepared=v.clone();let object=prepared.as_object_mut().ok_or("A payroll object is required.")?;
    object.remove("ruleIds");object.remove("calculationSnapshot");
    if management::key(v,"ruleSetId").is_none(){return Ok(prepared);}
    let (_,rules)=schedule(d,&prepared)?;
    prepared["ruleIds"]=json!(rules.iter().map(|r|r["id"].clone()).collect::<Vec<_>>());
    prepared["calculationSnapshot"]=calculate(d,&prepared)?;
    Ok(prepared)
}
fn eligible(rule:&Value,base:i64)->bool {
    base>=rule["lowerPaise"].as_i64().unwrap_or(0)&&rule["upperPaise"].as_i64().is_none_or(|u|base<u)
}
pub fn calculate(d:&Value,v:&Value)->Result<Value> {
    let (set,rules)=schedule(d,v)?;
    if money0(v,"deduction")?!=0||money0(v,"employerContribution")?!=0{return Err("Leave manual deduction/contribution totals at zero when using an approved rule set.".into());}
    let basic=paise(v,"basic")?;let allowance=money0(v,"allowance")?;let gross=basic.checked_add(allowance).ok_or("Payroll amount overflow.")?;
    let mut deduction=0i64;let mut contribution=0i64;let mut components=vec![];
    for rule in rules.iter().filter(|r|!r["method"].as_str().unwrap().starts_with("Annual ")) {
        let base=if rule["basis"]=="Basic"{basic}else{gross};
        let cap=rule["baseCeilingPaise"].as_i64().unwrap_or(0);let capped=if cap>0{base.min(cap)}else{base};
        let raw=if !eligible(rule,base){0}else if rule["method"]=="Fixed"{rule["fixedAmountPaise"].as_i64().unwrap_or(0)}else{percent(capped,rule["rateParts"].as_i64().unwrap_or(0))?};
        let amount=round(raw,rule["rounding"].as_str().unwrap_or("Paise"))?;
        let total=if rule["component"]=="Employee deduction"{&mut deduction}else{&mut contribution};*total=total.checked_add(amount).ok_or("Payroll amount overflow.")?;
        components.push(json!({"ruleId":rule["id"],"code":rule["code"],"name":rule["name"],"component":rule["component"],"basisPaise":capped,"amountPaise":amount,"reference":rule["reference"]}));
    }
    let mut annual_tax=0i64;let mut annual_steps=vec![];let mut over_withheld=0i64;
    if rules.iter().any(|r|r["method"].as_str().unwrap().starts_with("Annual ")) {
        let income=money0(v,"taxableAnnualPay")?;
        if income<=0{return Err("Enter the reviewed annual taxable-pay projection for an annual tax schedule.".into());}
        let mut slabs=rules.iter().filter(|r|r["method"]=="Annual slab").collect::<Vec<_>>();slabs.sort_by_key(|r|r["lowerPaise"].as_i64().unwrap_or(0));
        if slabs.is_empty()||slabs[0]["lowerPaise"]!=0||!slabs.last().unwrap()["upperPaise"].is_null(){return Err("Annual slabs must start at zero and end with an unbounded final slab.".into());}
        for pair in slabs.windows(2){if pair[0]["upperPaise"]!=pair[1]["lowerPaise"]{return Err("Annual slabs must cover a continuous schedule without gaps.".into());}}
        for slab in slabs {
            let taxable=(income.min(slab["upperPaise"].as_i64().unwrap_or(income))-slab["lowerPaise"].as_i64().unwrap()).max(0);
            let amount=percent(taxable,slab["rateParts"].as_i64().unwrap())?;annual_tax=annual_tax.checked_add(amount).ok_or("Annual tax overflow.")?;
            annual_steps.push(json!({"name":slab["name"],"method":"Annual slab","basisPaise":taxable,"amountPaise":amount,"taxAfterPaise":annual_tax}));
        }
        let mut adjustments=rules.iter().filter(|r|r["method"].as_str().unwrap().starts_with("Annual ")&&r["method"]!="Annual slab").collect::<Vec<_>>();
        adjustments.sort_by_key(|r|(r["sequence"].as_i64().unwrap_or(0),r["id"].as_str().unwrap_or("")));
        for rule in adjustments.into_iter().filter(|r|eligible(r,income)) {
            let before=annual_tax;
            annual_tax=match rule["method"].as_str().unwrap() {
                "Annual tax percent"=>annual_tax.checked_add(percent(annual_tax,rule["rateParts"].as_i64().unwrap())?).ok_or("Annual tax overflow.")?,
                "Annual rebate"=>(annual_tax-rule["fixedAmountPaise"].as_i64().unwrap_or(0)).max(0),
                "Annual marginal relief"=>annual_tax.min(rule["fixedAmountPaise"].as_i64().unwrap_or(0).checked_add((income-rule["lowerPaise"].as_i64().unwrap_or(0)).max(0)).ok_or("Annual relief overflow.")?),
                _=>return Err("Unsupported annual adjustment.".into()),
            };
            annual_steps.push(json!({"name":rule["name"],"method":rule["method"],"basisPaise":before,"amountPaise":annual_tax-before,"taxAfterPaise":annual_tax}));
        }
        let withheld=money0(v,"taxAlreadyWithheld")?;let periods=n(v,"remainingTaxPeriods",1.,12.)?;
        if periods.fract()!=0.{return Err("Remaining tax periods must be a whole number.".into());}
        over_withheld=(withheld-annual_tax).max(0);
        let remaining=(annual_tax-withheld).max(0);let amount=round((remaining+periods as i64/2)/periods as i64,set["rounding"].as_str().unwrap_or("Paise"))?;
        deduction=deduction.checked_add(amount).ok_or("Payroll amount overflow.")?;
        components.push(json!({"code":"ANNUAL","name":"Configured annual tax withholding","component":"Employee deduction","basisPaise":income,"amountPaise":amount,"reference":set["reference"]}));
    }
    if deduction>gross{return Err("Calculated employee deductions exceed gross pay. Review the approved schedule and projection.".into());}
    Ok(json!({"ruleIds":rules.iter().map(|r|r["id"].clone()).collect::<Vec<_>>(),"ruleSetId":set["id"],"ruleSetName":set["name"],"reference":set["reference"],"basicPaise":basic,"allowancePaise":allowance,"grossPaise":gross,"deductionPaise":deduction,"employerContributionPaise":contribution,"netPaise":gross-deduction,"components":components,"annualTaxPaise":annual_tax,"annualOverWithheldPaise":over_withheld,"annualSteps":annual_steps}))
}
pub fn reverse_checks(d:&Value,k:&str,id:&str)->Result<()> {
    if k=="payrollRuleSets"&&rows(d,"payrollRules").iter().any(|r|r["reversed"]!=true&&r["ruleSetId"]==id){return Err("Reverse the rule set's active rules first.".into());}
    if KINDS.contains(&k)&&rows(d,"payrollRuns").iter().any(|r|r["reversed"]!=true&&(r["ruleSetId"]==id||r["ruleIds"].as_array().is_some_and(|ids|ids.iter().any(|x|x==id)))){return Err("Posted payroll uses this schedule. Use a new version; reverse dependent payroll before reversing a used rule.".into());}
    Ok(())
}
