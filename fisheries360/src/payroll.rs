use super::*;
pub const KINDS: &[&str] = &["payrollRuns", "payrollSettlements", "payrollRemittances"];
pub fn overlaps(d: &Value, employee: &Value, start: &str, end: &str) -> bool {
    ["payroll", "payrollRuns"].iter().any(|k| {
        rows(d, k).iter().any(|r| {
            r["reversed"] != true
                && r["employeeId"] == *employee
                && r["periodStart"].as_str().unwrap_or("") <= end
                && r["periodEnd"].as_str().unwrap_or("") >= start
        })
    })
}
fn zero_amount(v: &Value, key: &str) -> Result<i64> {
    Ok((n(v, key, 0.0, 1e9)? * 100.0).round() as i64)
}
fn line(d: &mut Value, source: &str, on: &str, account: &str, debit: i64, credit: i64) {
    if debit + credit > 0 {
        push(
            d,
            "journal",
            json!({"id":id(),"sourceId":source,"date":on,"account":account,"debitPaise":debit,"creditPaise":credit}),
        )
    }
}
pub fn apply(d: &mut Value, k: &str, v: &Value, rid: &str) -> Result<Value> {
    let on = date(v, "date")?;
    match k {
        "payrollRuns" => {
            let employee = reference(d, "employees", v, "employeeId")?;
            let start = date(v, "periodStart")?;
            let end = date(v, "periodEnd")?;
            if end < start || on < end {
                return Err("Pay period must end by the accrual date.".into());
            }
            if overlaps(d, &employee["id"], &start, &end) {
                return Err(
                    "An active wage payment or payroll run overlaps this employee's period.".into(),
                );
            }
            let basic = paise(v, "basic")?;
            let allowance = zero_amount(v, "allowance")?;
            let calculation=if management::key(v,"ruleSetId").is_some(){Some(payroll_rules::calculate(d,v)?)}else{None};
            if let Some(snapshot)=&calculation {
                if !v["calculationSnapshot"].is_null()&&v["calculationSnapshot"]!=*snapshot{return Err("The approved payroll calculation no longer matches its pinned schedule.".into());}
            }
            let (deduction,contribution)=if let Some(c)=&calculation {(c["deductionPaise"].as_i64().unwrap(),c["employerContributionPaise"].as_i64().unwrap())}else{(zero_amount(v,"deduction")?,zero_amount(v,"employerContribution")?)};
            let gross = basic + allowance;
            if deduction > gross {
                return Err("Employee deductions cannot exceed gross earnings.".into());
            }
            let net = gross - deduction;
            let reason = s(v, "note")?;
            let deduction_reference = s(v, "deductionReference")?;
            line(d, rid, &on, "Wages expense", gross, 0);
            line(d, rid, &on, "Wages payable", 0, net);
            line(d, rid, &on, "Payroll deductions payable", 0, deduction);
            line(
                d,
                rid,
                &on,
                "Employer contributions expense",
                contribution,
                0,
            );
            line(
                d,
                rid,
                &on,
                "Employer contributions payable",
                0,
                contribution,
            );
            let mut record=json!({"date":on,"employeeId":employee["id"],"employeeName":employee["name"],"periodStart":start,"periodEnd":end,"basicPaise":basic,"allowancePaise":allowance,"grossPaise":gross,"deductionPaise":deduction,"employerContributionPaise":contribution,"netPaise":net,"amountPaise":gross+contribution,"deductionReference":deduction_reference,"note":reason});
            if let Some(calculation)=calculation {
                record["ruleSetId"]=calculation["ruleSetId"].clone();
                record["ruleIds"]=calculation["ruleIds"].clone();
                record["calculationSnapshot"]=calculation;
            }
            Ok(record)
        }
        "payrollSettlements" | "payrollRemittances" => {
            let run = reference(d, "payrollRuns", v, "runId")?;
            after(&on, &run)?;
            let amount = paise(v, "amount")?;
            let reference = s(v, "reference")?;
            if rows(d, k)
                .iter()
                .any(|r| r["reference"] == reference && r["reversed"] != true)
            {
                return Err("Payment/remittance reference already exists.".into());
            }
            let (run_amount, component, account) = if k == "payrollSettlements" {
                (
                    run["netPaise"].as_i64().unwrap(),
                    "Net wages",
                    "Wages payable",
                )
            } else {
                match choice(
                    v,
                    "component",
                    &["Employee deductions", "Employer contributions"],
                )?
                .as_str()
                {
                    "Employee deductions" => (
                        run["deductionPaise"].as_i64().unwrap(),
                        "Employee deductions",
                        "Payroll deductions payable",
                    ),
                    _ => (
                        run["employerContributionPaise"].as_i64().unwrap(),
                        "Employer contributions",
                        "Employer contributions payable",
                    ),
                }
            };
            let paid = rows(d, k)
                .iter()
                .filter(|r| {
                    r["runId"] == run["id"] && r["component"] == component && r["reversed"] != true
                })
                .map(|r| r["amountPaise"].as_i64().unwrap_or(0))
                .sum::<i64>();
            if amount > run_amount - paid {
                return Err("Amount exceeds this payroll component's unpaid balance.".into());
            }
            let cash = finance::cash_account(d, v)?;
            post(d, rid, &on, account, &cash, amount);
            Ok(
                json!({"date":on,"runId":run["id"],"employeeId":run["employeeId"],"component":component,"amountPaise":amount,"reference":reference,"bankAccountId":v["bankAccountId"]}),
            )
        }
        _ => Err("Unknown payroll register.".into()),
    }
}
pub fn reverse_checks(d: &Value, k: &str, key: &str) -> Result<()> {
    if k == "payrollRuns"
        && ["payrollSettlements", "payrollRemittances"]
            .iter()
            .any(|kind| sum(d, kind, "runId", key, "amountPaise") > 0.0)
    {
        return Err(
            "Reverse wage settlements and remittances before reversing the payroll run.".into(),
        );
    }
    Ok(())
}
