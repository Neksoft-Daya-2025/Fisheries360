use super::*;
pub fn supports(k: &str) -> bool {
    [
        "purchaseRequisitions",
        "goodsReceipts",
        "purchaseOrders",
        "salesOrders",
        "salesReservations",
        "dispatches",
        "deliveries",
        "budgets",
        "budgetAmendments",
    ]
    .contains(&k)
}
fn line_total(quantity: f64, unit: i64) -> Result<i64> {
    let amount = (quantity * unit as f64).round();
    if !(1.0..=1e14).contains(&amount) {
        return Err("Order value must be between one paise and ₹1 trillion.".into());
    }
    Ok(amount as i64)
}
pub fn apply(d: &mut Value, k: &str, v: &Value, rid: &str) -> Result<Value> {
    let on = date(v, "date")?;
    match k {
        "purchaseRequisitions" => {
            let item=reference(d,"inventory",v,"itemId")?;
            let required=date(v,"requiredDate")?;
            if required<on {return Err("Required date cannot precede the requisition.".into());}
            let reference=s(v,"reference")?;
            if rows(d,k).iter().any(|r|r["reference"]==reference) {return Err("Requisition reference already exists.".into());}
            Ok(json!({"date":on,"itemId":item["id"],"quantity":n(v,"quantity",0.01,1e9)?,"requiredDate":required,"reference":reference,"reason":s(v,"reason")?}))
        }
        "goodsReceipts" => {
            let order=reference(d,"purchaseOrders",v,"purchaseOrderId")?;
            after(&on,&order)?;
            let key=order["id"].as_str().unwrap();
            let qty=n(v,"quantity",0.01,1e9)?;
            if qty>purchase_remaining(d,&order)+1e-8 {return Err("Receipt exceeds the remaining purchase order quantity.".into());}
            let reference=s(v,"reference")?;
            if rows(d,k).iter().any(|r|r["reference"]==reference) {return Err("Goods receipt reference already exists.".into());}
            let amount=line_total(qty,order["unitCostPaise"].as_i64().unwrap())?;
            let item=find(d,"inventory",order["itemId"].as_str().unwrap())?;
            let stock=d["inventory"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]==item["id"]).unwrap();
            stock["quantity"]=json!(item["quantity"].as_f64().unwrap_or(0.0)+qty);
            stock["valuePaise"]=json!(item["valuePaise"].as_i64().unwrap_or(0).checked_add(amount).ok_or("Stock value overflow.")?);
            post(d,rid,&on,"Inventory","Goods received not invoiced",amount);
            Ok(json!({"date":on,"purchaseOrderId":key,"supplierId":order["supplierId"],"itemId":order["itemId"],"quantity":qty,"unitCostPaise":order["unitCostPaise"],"amountPaise":amount,"reference":reference}))
        }
        "purchaseOrders" => {
            let supplier = reference(d, "suppliers", v, "supplierId")?;
            let item = reference(d, "inventory", v, "itemId")?;
            let qty = n(v, "quantity", 0.01, 1e9)?;
            let unit = paise(v, "unitCost")?;
            let delivery = date(v, "deliveryDate")?;
            if delivery < on {
                return Err("Delivery date cannot precede the order.".into());
            }
            let requisition=if v["requisitionId"].as_str().is_some_and(|x|!x.is_empty()) {
                let req=reference(d,"purchaseRequisitions",v,"requisitionId")?;
                after(&on,&req)?;
                if req["itemId"]!=item["id"] {return Err("Item must match the approved requisition.".into());}
                if qty>req["quantity"].as_f64().unwrap()-sum(d,"purchaseOrders","requisitionId",req["id"].as_str().unwrap(),"quantity")+1e-8 {return Err("Order exceeds the remaining requisition quantity.".into());}
                req["id"].clone()
            } else {Value::Null};
            let reference = s(v, "reference")?;
            if rows(d, k).iter().any(|r| r["reference"] == reference) {
                return Err("Purchase order reference already exists.".into());
            }
            Ok(
                json!({"requisitionId":requisition,"supplierId":supplier["id"],"itemId":item["id"],"date":on,"deliveryDate":delivery,"quantity":qty,"unitCostPaise":unit,"amountPaise":line_total(qty,unit)?,"reference":reference}),
            )
        }
        "salesReservations" => {
            let order=reference(d,"salesOrders",v,"salesOrderId")?;
            let harvest=reference(d,"harvests",v,"harvestId")?;
            ensure_saleable(d,&harvest["id"])?;
            after(&on,&order)?;after(&on,&harvest)?;
            let batch=find(d,"batches",harvest["batchId"].as_str().unwrap())?;
            if !order["species"].as_str().unwrap().eq_ignore_ascii_case(batch["species"].as_str().unwrap()) {return Err("Harvest species must match the sales order.".into());}
            let weight=n(v,"weight",0.01,1e9)?;
            let order_id=order["id"].as_str().unwrap();
            let harvest_id=harvest["id"].as_str().unwrap();
            let ordered=order["weight"].as_f64().unwrap()-sum(d,"sales","salesOrderId",order_id,"weight")+sum(d,"customerCreditNotes","salesOrderId",order_id,"weight");
            let mut reserved=0.0;
            for h in rows(d,"harvests") {reserved+=reserved_for(d,h["id"].as_str().unwrap(),Some(order_id));}
            if weight>ordered-reserved+1e-8 || weight>uncommitted_harvest(d,&harvest,None)+1e-8 {return Err("Reservation exceeds available harvest or unreserved order quantity.".into());}
            unique_reference(d,k,v)?;
            Ok(json!({"date":on,"salesOrderId":order_id,"harvestId":harvest_id,"weight":weight,"reference":s(v,"reference")?}))
        }
        "dispatches" => {
            let sale=reference(d,"sales",v,"saleId")?;after(&on,&sale)?;
            ensure_saleable(d,&sale["harvestId"])?;
            let key=sale["id"].as_str().unwrap();let weight=n(v,"weight",0.01,1e9)?;
            if weight>sale["weight"].as_f64().unwrap()-sum(d,"dispatches","saleId",key,"weight")-sum(d,"customerCreditNotes","saleId",key,"weight")+1e-8 {return Err("Dispatch exceeds the undelivered invoice weight after returns.".into());}
            unique_reference(d,k,v)?;
            Ok(json!({"date":on,"saleId":key,"harvestId":sale["harvestId"],"customerId":sale["customerId"],"weight":weight,"reference":s(v,"reference")?,"vehicle":s(v,"vehicle")?,"destination":s(v,"destination")?}))
        }
        "deliveries" => {
            let dispatch=reference(d,"dispatches",v,"dispatchId")?;after(&on,&dispatch)?;
            let key=dispatch["id"].as_str().unwrap();let weight=n(v,"weight",0.01,1e9)?;
            if weight>dispatch["weight"].as_f64().unwrap()-sum(d,"deliveries","dispatchId",key,"weight")+1e-8 {return Err("Acknowledgement exceeds the remaining dispatched weight.".into());}
            unique_reference(d,k,v)?;
            Ok(json!({"date":on,"dispatchId":key,"saleId":dispatch["saleId"],"weight":weight,"reference":s(v,"reference")?,"receivedBy":s(v,"receivedBy")?}))
        }
        "salesOrders" => {
            let customer = reference(d, "customers", v, "customerId")?;
            let weight = n(v, "weight", 0.01, 1e9)?;
            let unit = paise(v, "unitPrice")?;
            let delivery = date(v, "deliveryDate")?;
            if delivery < on {
                return Err("Delivery date cannot precede the order.".into());
            }
            let reference = s(v, "reference")?;
            if rows(d, k).iter().any(|r| r["reference"] == reference) {
                return Err("Sales order reference already exists.".into());
            }
            Ok(
                json!({"customerId":customer["id"],"species":s(v,"species")?,"date":on,"deliveryDate":delivery,"weight":weight,"unitPricePaise":unit,"amountPaise":line_total(weight,unit)?,"reference":reference}),
            )
        }
        "budgets" => {
            let category=choice(v,"category",management::BUDGET_CATEGORIES)?;
            let month=&on[..7];let dims=management::dimensions(d,v)?;
            let mut budget=json!({"date":on,"month":month,"category":category,"amountPaise":paise(v,"amount")?,"description":s(v,"description")?});
            budget=merge(budget,dims);
            if rows(d,k).iter().any(|r|r["reversed"]!=true&&r["month"]==month&&r["category"]==category&&management::same_scope(r,&budget)) {return Err("This category and scope already has a monthly budget. Use an amendment.".into());}
            if management::spent(d,&budget)?>budget["amountPaise"].as_i64().unwrap(){return Err("Budget cannot be below posted costs in this scope.".into());}
            Ok(budget)
        }
        "budgetAmendments" => {
            let budget = reference(d, "budgets", v, "budgetId")?;
            after(&on, &budget)?;
            if &on[..7] != budget["month"].as_str().unwrap_or("") {
                return Err("An amendment must be dated within its budget month.".into());
            }
            let amount = paise(v, "amount")?;
            if amount < management::spent(d,&budget)?
            {
                return Err("Amended limit cannot be below posted spending.".into());
            }
            Ok(
                json!({"budgetId":budget["id"],"date":on,"amountPaise":amount,"reason":s(v,"reason")?}),
            )
        }
        _ => Err("Unknown commerce register.".into()),
    }
}
pub fn match_purchase(d: &Value, v: &Value, quantity: f64, unit: i64) -> Result<Value> {
    let due = if v["dueDate"].is_string() {
        date(v, "dueDate")?
    } else {
        date(v, "date")?
    };
    let on = date(v, "date")?;
    if due < on {
        return Err("Payment due date cannot precede the bill date.".into());
    }
    let mut extra = json!({"dueDate":due});
    if let Some(key) = v["purchaseOrderId"].as_str() {
        let order = find(d, "purchaseOrders", key)?;
        after(&on, &order)?;
        if order["supplierId"] != v["supplierId"] || order["itemId"] != v["itemId"] {
            return Err("Supplier and item must match the purchase order.".into());
        }
        if order["unitCostPaise"].as_i64() != Some(unit) {
            return Err("Unit cost must match the approved purchase order.".into());
        }
        if let Some(receipt_id)=v["goodsReceiptId"].as_str().filter(|s|!s.is_empty()) {
            let receipt=find(d,"goodsReceipts",receipt_id)?;
            after(&on,&receipt)?;
            if receipt["purchaseOrderId"]!=order["id"] {return Err("Goods receipt must belong to the selected purchase order.".into());}
            if quantity>receipt["quantity"].as_f64().unwrap()-sum(d,"purchases","goodsReceiptId",receipt_id,"quantity")+1e-8 {return Err("Bill quantity exceeds uninvoiced goods receipt quantity.".into());}
            let remaining_qty=receipt["quantity"].as_f64().unwrap()-sum(d,"purchases","goodsReceiptId",receipt_id,"quantity");
            let remaining_value=receipt["amountPaise"].as_i64().unwrap()-sum(d,"purchases","goodsReceiptId",receipt_id,"amountPaise") as i64;
            let allocation=if (remaining_qty-quantity).abs()<1e-8 {remaining_value} else {(remaining_value as f64*quantity/remaining_qty).round() as i64};
            if allocation<1||allocation>remaining_value {return Err("Invoice split is below currency precision. Combine the remaining receipt quantity into one bill.".into());}
            extra["amountPaise"]=json!(allocation);
            extra["goodsReceiptId"]=json!(receipt_id);
        } else if quantity>purchase_remaining(d,&order)+1e-8 {
            return Err("Receipt exceeds the remaining purchase order quantity.".into());
        }
        extra["purchaseOrderId"] = json!(key);
    }
    Ok(extra)
}
pub fn match_sale(d: &Value, v: &Value, harvest: &Value, weight: f64, unit: i64) -> Result<Value> {
    let due = if v["dueDate"].is_string() {
        date(v, "dueDate")?
    } else {
        date(v, "date")?
    };
    let on = date(v, "date")?;
    if due < on {
        return Err("Customer due date cannot precede the invoice.".into());
    }
    if weight>uncommitted_harvest(d,harvest,v["salesOrderId"].as_str())+1e-8 {return Err("This harvest is reserved for another sales order.".into());}
    let mut extra = json!({"dueDate":due});
    if let Some(key) = v["salesOrderId"].as_str() {
        let order = find(d, "salesOrders", key)?;
        after(&on, &order)?;
        let batch = find(d, "batches", harvest["batchId"].as_str().unwrap_or(""))?;
        if order["customerId"] != v["customerId"]
            || order["species"].as_str().unwrap_or("").to_lowercase()
                != batch["species"].as_str().unwrap_or("").to_lowercase()
        {
            return Err("Customer and harvested species must match the sales order.".into());
        }
        if order["unitPricePaise"].as_i64() != Some(unit) {
            return Err("Sale price must match the approved sales order.".into());
        }
        let sold = sum(d, "sales", "salesOrderId", key, "weight")
            - sum(d, "customerCreditNotes", "salesOrderId", key, "weight");
        if weight > order["weight"].as_f64().unwrap() - sold + 1e-8 {
            return Err("Invoice exceeds the remaining sales order weight.".into());
        }
        extra["salesOrderId"] = json!(key);
    }
    Ok(extra)
}
pub fn merge(mut record: Value, extra: Value) -> Value {
    record
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    record
}


pub fn purchase_remaining(d:&Value,order:&Value)->f64 {
    let key=order["id"].as_str().unwrap();
    let legacy: f64=rows(d,"purchases").iter().filter(|r|r["reversed"]!=true&&r["purchaseOrderId"]==key&&!r["goodsReceiptId"].is_string()).map(|r|r["quantity"].as_f64().unwrap_or(0.0)).sum();
    // Returns against a received-and-invoiced line reopen its purchase order too.
    order["quantity"].as_f64().unwrap()-legacy-sum(d,"goodsReceipts","purchaseOrderId",key,"quantity")+sum(d,"supplierDebitNotes","purchaseOrderId",key,"quantity")
}
pub fn reverse_checks(d:&Value,k:&str,key:&str)->Result<()> {
    let dependent=match k {
        "purchaseRequisitions"=>sum(d,"purchaseOrders","requisitionId",key,"quantity")>0.0,
        "purchaseOrders"=>sum(d,"goodsReceipts","purchaseOrderId",key,"quantity")>0.0,
        "goodsReceipts"=>sum(d,"purchases","goodsReceiptId",key,"quantity")>0.0,
        "salesOrders"=>sum(d,"salesReservations","salesOrderId",key,"weight")>0.0,
        "salesReservations"=> {let r=find(d,k,key)?;rows(d,"sales").iter().any(|s|s["reversed"]!=true&&s["salesOrderId"]==r["salesOrderId"]&&s["harvestId"]==r["harvestId"])},
        "sales"=>sum(d,"dispatches","saleId",key,"weight")>0.0,
        "dispatches"=>sum(d,"deliveries","dispatchId",key,"weight")>0.0,
        _=>false,
    };
    if dependent {Err("Reverse dependent orders, receipts or invoices first.".into())} else {Ok(())}
}

fn unique_reference(d:&Value,k:&str,v:&Value)->Result<()> {
    let reference=s(v,"reference")?;
    if rows(d,k).iter().any(|r|r["reference"]==reference){Err("Reference already exists in this register.".into())}else{Ok(())}
}
fn reserved_for(d:&Value,harvest:&str,order:Option<&str>)->f64 {
    let orders:std::collections::BTreeSet<String>=rows(d,"salesReservations").iter().filter(|r|r["reversed"]!=true&&r["harvestId"]==harvest&&order.is_none_or(|o|r["salesOrderId"]==o)).filter_map(|r|r["salesOrderId"].as_str().map(str::to_owned)).collect();
    orders.iter().map(|o| {
        let reserved:f64=rows(d,"salesReservations").iter().filter(|r|r["reversed"]!=true&&r["harvestId"]==harvest&&r["salesOrderId"]==*o).map(|r|r["weight"].as_f64().unwrap_or(0.0)).sum();
        let sold:f64=rows(d,"sales").iter().filter(|r|r["reversed"]!=true&&r["harvestId"]==harvest&&r["salesOrderId"]==*o).map(|r|r["weight"].as_f64().unwrap_or(0.0)).sum();
        (reserved-sold).max(0.0)
    }).sum()
}
fn uncommitted_harvest(d:&Value,harvest:&Value,own_order:Option<&str>)->f64 {
    let key=harvest["id"].as_str().unwrap();
    harvest["weight"].as_f64().unwrap()-sum(d,"sales","harvestId",key,"weight")+finance::returned_weight(d,key)-reserved_for(d,key,None)+own_order.map(|o|reserved_for(d,key,Some(o))).unwrap_or(0.0)
}
