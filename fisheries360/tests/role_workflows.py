"""Local role acceptance suite. Run from the project root with Chrome, requests, opencv-python and Playwright installed.
Builds an isolated copy for a test-only loopback port. No existing database or credentials are used.
"""

import shutil, socket, sys
import tempfile, subprocess, requests, time, os, secrets, json
from pathlib import Path
from playwright.sync_api import sync_playwright

base = "http://127.0.0.1:13600"
pwd = secrets.token_hex(14)
sessions = {}
mobile = "--mobile" in sys.argv


def api(role, path, body=None, status=200, farm=1, method=None):
    s = sessions.setdefault(role, requests.Session())
    r = s.request(
        method or ("GET" if body is None else "POST"),
        base + "/api/" + path,
        headers={"X-Farm-Id": str(farm)},
        json=body,
        timeout=15,
    )
    assert r.status_code == status, (role, path, status, r.status_code, r.text[:160])
    return (
        r.json()
        if "application/json" in r.headers.get("Content-Type", "")
        else r.content
    )


def chain():
    from datetime import datetime, timezone

    def post(kind, poster="accountant", **fields):
        doc = api(
            "manager",
            "documents",
            dict(kind=kind, payload=fields, idempotencyKey=secrets.token_hex(12)),
        )
        for role, action in [
            ("manager", "submit"),
            ("approver", "approve"),
            (poster, "post"),
        ]:
            doc = api(
                role,
                "documents/" + doc["id"] + "/" + action,
                dict(expectedVersion=doc["version"]),
            )
        assert doc["status"] == "Posted"
        return doc["recordId"]

    def add(role, k, **fields):
        return api(role, "records/" + k, fields)[k][-1]["id"]

    day = "2020-01-01"
    nextday = "2020-01-02"
    end = "2020-01-04"
    pond = api("operator", "state")["ponds"][0]["id"]
    item = add(
        "manager",
        "inventory",
        name="QA Feed",
        category="Feed",
        quantity=0,
        unitCost=0,
        unit="kg",
        minimum=1,
    )
    supplier = add("accountant", "suppliers", name="QA vendor", contact="123")
    req = post(
        "purchaseRequisitions",
        date=day,
        itemId=item,
        quantity=10,
        requiredDate=end,
        reference="REQ-1",
        reason="Test",
    )
    po = post(
        "purchaseOrders",
        date=day,
        requisitionId=req,
        supplierId=supplier,
        itemId=item,
        quantity=10,
        unitCost=60,
        deliveryDate=end,
        reference="PO-1",
    )
    grn = post(
        "goodsReceipts", date=day, purchaseOrderId=po, quantity=10, reference="GRN-1"
    )
    bill = post(
        "purchases",
        date=day,
        goodsReceiptId=grn,
        purchaseOrderId=po,
        supplierId=supplier,
        itemId=item,
        quantity=10,
        unitCost=60,
        reference="BILL-1",
    )
    post("payments", date=day, purchaseId=bill, amount=600)
    print("Procurement and settlement passed")
    batch = add(
        "operator",
        "batches",
        date=day,
        name="QA Rohu",
        pondId=pond,
        species="Rohu",
        stock=1000,
        initialWeight=10,
    )
    add("manager","speciesPlans",date=day,batchId=batch,seedSource="QA",stage="Grow-out",
        targetDate="2027-12-01",targetWeight=1000,downsideWeight=800,expectedSurvival=90,
        downsideSurvival=75,saleBasis="Per kg",expectedPrice=100,marketNotes="QA")
    api("viewer","records/alertEvents",{},403)
    api("specialist","records/alertEvents",{},403)
    add("operator", "feed", date=day, batchId=batch, itemId=item, quantity=2)
    add(
        "operator",
        "samples",
        date=day,
        batchId=batch,
        sampleCount=30,
        averageWeight=120,
    )
    add("operator", "mortality", date=day, batchId=batch, count=3, reason="QA record")
    harvest = add(
        "operator", "harvests", date=nextday, batchId=batch, count=100, weight=20
    )
    stock = next(x for x in api("viewer", "state")["inventory"] if x["id"] == item)
    assert stock["quantity"] == 8 and "valuePaise" not in stock
    buyer = add("accountant", "customers", name="QA customer", contact="123")
    so = post(
        "salesOrders",
        date=nextday,
        customerId=buyer,
        species="Rohu",
        weight=20,
        unitPrice=100,
        deliveryDate=end,
        reference="SO-1",
    )
    post(
        "salesReservations",
        date=nextday,
        salesOrderId=so,
        harvestId=harvest,
        weight=10,
        reference="RES-1",
    )
    sale = post(
        "sales",
        date=nextday,
        salesOrderId=so,
        customerId=buyer,
        harvestId=harvest,
        weight=10,
        unitPrice=100,
        reference="INV-1",
    )
    dispatch = post(
        "dispatches",
        date=nextday,
        saleId=sale,
        weight=10,
        reference="DSP-1",
        vehicle="Truck",
        destination="Bhopal",
    )
    post(
        "deliveries",
        date=end,
        dispatchId=dispatch,
        weight=10,
        reference="POD-1",
        receivedBy="Buyer",
    )
    post("receipts", date=end, saleId=sale, amount=1000)
    post("assets","manager",date=end,name="QA pump",category="Aeration",serial="P-012",amount=10)
    spare=post("inventory","manager",date=end,name="Pump seals",category="Consumables",unit="each",quantity=4,minimum=1,unitCost=10)
    post("stockAdjustments","manager",date=end,itemId=spare,direction="Decrease",quantity=1,unitCost=0,reason="Service kit")
    print("Production to delivery and receipt passed")
    employee = add(
        "manager",
        "employees",
        name="QA Staff",
        jobTitle="Supervisor",
        dailyRate=100,
        contact="123",
    )
    uid = api("manager", "session")["user"]["id"]
    api("admin", "employee/links", dict(userId=uid, employeeId=employee))
    run = post(
        "payrollRuns",
        "manager",
        date=end,
        employeeId=employee,
        periodStart=day,
        periodEnd=end,
        basic=1000,
        allowance=0,
        deduction=100,
        employerContribution=50,
        deductionReference="January",
        note="Wages",
    )
    post(
        "payrollSettlements",
        "manager",
        date=end,
        runId=run,
        amount=900,
        reference="SAL-1",
    )
    assert api("manager", "employee/own")["payrollRuns"][0]["netPaise"] == 90000
    assert not api("operator", "employee/own")["linked"]
    journal = api("auditor", "state")["journal"]
    assert sum(x.get("creditPaise", 0) - x.get("debitPaise", 0) for x in journal) == 0
    period = dict(
        month="2020-01", closed=True, expectedVersion=0, reason="Monthly review"
    )
    api("accountant", "periods", period)
    period.update(closed=False, expectedVersion=1)
    api("accountant", "periods", period, 403)
    api("admin", "periods", period)
    print("Payroll, balanced journal and period controls passed")
    for protocol, event in [
        ("HTTP gateway", dict(temperature=24, turbidity=36)),
        (
            "Camera gateway",
            dict(
                kind="fishObservations",
                estimatedCount=12,
                confidence=75,
                zone="East",
                appetite="Not assessed",
                behaviour="Normal",
                signs="Test",
                evidenceReference="frame-1",
            ),
        ),
    ]:
        dev = add("manager", "devices", name=protocol, pondId=pond, protocol=protocol)
        path = "device-keys/" + dev
        api("operator", path, {}, 403)
        token = api("manager", path, {})["token"]
        event.update(measuredAt=datetime.now(timezone.utc).isoformat(), eventId=dev)

        def send():
            return requests.post(
                base + "/api/telemetry",
                json=event,
                headers={"Authorization": "Bearer " + token},
                timeout=8,
            )

        def beat(percent):
            return requests.post(base + "/api/iot/heartbeat",
                json={"batteryPercent": percent, "signalDbm": -74},
                headers={"Authorization": "Bearer " + token}, timeout=8)
        assert beat(81).ok and beat(101).status_code == 400
        state = api("manager", "state")
        history = next(d["history"] for d in state["iot"]["devices"] if d["id"] == dev)
        assert len(history) == 1 and history[0]["battery"] == 81 and history[0]["signal"] == -74
        first = send()
        assert first.ok, first.text
        assert send().json()["replayed"]
        api("manager", path, {})
        assert send().status_code == 401
    assert any(r.get("turbidity") == 36 for r in api("viewer", "state")["readings"])
    print("Telemetry, camera observation, deduplication, key rotation passed")


def enroll(role):
    import hmac, base64

    secret = api(role, "mfa/enroll", dict(password=pwd))["secret"]
    digest = hmac.digest(
        base64.b32decode(secret), int(time.time() // 30).to_bytes(8, "big"), "sha1"
    )
    n = digest[-1] & 15
    code = (int.from_bytes(digest[n : n + 4], "big") & 0x7FFFFFFF) % 1000000
    assert api(role, "mfa/confirm", dict(password=pwd, code=f"{code:06}"))["enabled"]


def run(server, exe, directory, environment):
    for i in range(50):
        assert server.poll() is None, "Test server exited"
        try:
            if (
                requests.get(base + "/api/session", timeout=3)
                .json()
                .get("setupRequired")
                and server.poll() is None
            ):
                break
        except requests.ConnectionError:
            pass
        time.sleep(0.1)
    else:
        raise RuntimeError("Expected new fixture")
    api("admin", "setup", dict(name="QAdmin", password=pwd))
    api("admin", "backup", status=428)
    enroll("admin")
    api("admin", "farms", dict(name="QA Second", location="Bhopal"))
    for (
        role
    ) in "manager operator viewer accountant approver auditor specialist".split():
        auth = dict(name="QA" + role, password=pwd)
        api(
            "admin",
            "users",
            dict(**auth, role=role if role != "specialist" else "manager", farms=[1]),
        )
        who = api(role, "login", auth)["user"]
        enroll(role)
        if role == "specialist":
            api(
                "admin",
                "roles",
                dict(name="water-specialist", permissions=["production.read"]),
            )
            api(
                "admin",
                "memberships",
                dict(userId=who["id"], farmId=1, role="water-specialist"),
            )
        api(role, "state", status=403, farm=2)
        api(role, "users", status=403)
        api(role, "roles", status=403)
        api(role, "system-backup", status=403)
    chain()
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome", headless=True)
        pages = {}
        problems = []
        for role, s in sessions.items():
            page = b.new_page(**(dict(viewport={"width": 390, "height": 844},
                                      is_mobile=True, has_touch=True) if mobile else {}))
            pages[role] = page
            page.set_default_timeout(10000)
            page.context.add_cookies(
                [dict(name=k, value=v, url=base) for k, v in s.cookies.items()]
            )
            page.on("pageerror", lambda e, r=role: problems.append([r, str(e)[:150]]))
            page.on(
                "response",
                lambda e, r=role: (
                    problems.append([r, e.url, e.status]) if e.status >= 400 else None
                ),
            )
            page.goto(base)
            try:
                page.wait_for_selector(".sidebar-item", state="attached")
            except:
                print(role, page.inner_text("body")[:200], problems)
                raise
            keys = page.eval_on_selector_all(
                ".sidebar-item", "a=>a.map(n=>n.hash.slice(1))"
            )
            print(role, len(keys), flush=True)
            audit = page.evaluate(
                """keys=>{
   let errors=[],links={},forms=[],buttons={};
   for(let k of keys){
    try{
     history.replaceState(null,'','#'+k);render();
     if(document.documentElement.scrollWidth>document.documentElement.clientWidth+1)errors.push(k+' overflow');
     if(!document.querySelector('.sidebar-item.active')||document.body.innerText.includes('Access restricted'))errors.push(k);
     for(let a of document.querySelectorAll('main a[href^="#"]'))if(!keys.includes(a.hash.slice(1))&&a.hash) (links[k]??=[]).push(a.hash);
     if(document.querySelector('#add')){
       document.querySelector('#add').click();
       const dialog=document.querySelector('dialog[open]');
       if(!dialog)errors.push(k+' form');
       else if(dialog.scrollWidth>dialog.clientWidth+1)errors.push(k+' dialog overflow');
       else forms.push(k);
       dialog?.close();
     }
     if(definitions[k]?.control||k==='overview')buttons[k]=[...new Set([...document.querySelectorAll('main button')].map(n=>n.innerText.trim()))].slice(0,15);
    }catch(e){errors.push([k,e.message])}
   }
   return {keys,errors,links,forms,buttons,permissions:data.access.permissions}
   }""",
                keys,
            )
            Path("data/qa/" + role + ".json").write_text(json.dumps(audit))
            assert not audit["errors"] and not audit["links"], (audit["errors"],audit["links"])
            print(
                "forms",
                len(audit["forms"]),
                "errors",
                audit["errors"],
                "links",
                str(audit["links"])[:300],
                flush=True,
            )
        print("problems", problems, flush=True)
        if "--accounts" in sys.argv:
            from account_workflows import check_accounts
            check_accounts(pages, api, base, pwd, environment)
            assert not problems, problems
            b.close()
            return
        flows(pages, exe, directory, environment)
        assert not problems, problems
        b.close()


def flows(pages, exe, directory, environment):
    def visit(role, k):
        page = pages[role]
        page.goto(base + "/#" + k)
        page.reload()
        page.wait_for_selector(
            '.sidebar-item.active[href="#' + k + '"]', state="attached"
        )
        return page

    def save(p):
        p.click("#submit-record")
        try:
            p.wait_for_selector("#record-dialog", state="hidden")
        except:
            print(
                p.inner_text("#form-error"),
                p.eval_on_selector_all("#fields :invalid", "els=>els.map(e=>e.id)"),
            )
            raise

    def docact(role, doc, act, expected):
        p = visit(role, "documents")
        with p.expect_response(
            lambda r: "/api/documents" in r.url and r.request.method == "POST"
        ) as resp:
            p.click('[data-doc-id="' + doc["id"] + '"][data-doc-action="' + act + '"]')
            if act in ("reject", "reverse"):
                p.fill("#control-reason", "Testing independent review")
                save(p)
        assert resp.value.ok, resp.value.text()
        updated = resp.value.json()
        assert updated["status"] == expected, updated
        p.wait_for_load_state("networkidle")
        return updated

    # Scan a printed cage label across accounts without granting any extra rights.
    import cv2, numpy as np
    for role in ["viewer","operator","specialist"]:
        api(role,"management-reports",status=403)
        for kind in ["supplierActivity","customerActivity"]:
            api(role,"records/"+kind,{},403)
    for page,kind in [("supplierDesk","supplierActivity"),("customerDesk","customerActivity")]:
        p=visit("accountant",page)
        def activity(action,**fields):
            p.locator('[data-activity="'+action+'"]').first.click()
            for key,value in fields.items():
                p.fill('#partner-form [name="'+key+'"]',value)
            p.fill("#partner-form textarea","QA "+action)
            with p.expect_response("**/api/records/"+kind) as saved:
                p.click("#partner-form button")
            assert saved.value.ok,saved.value.text()[:160]
            p.wait_for_selector("#partner-form",state="hidden")
            p.wait_for_selector("#partner-results article:has-text('History')")
            p.wait_for_selector("#partner-results article:has-text('History ("+str(len(saved.value.json()[kind]))+")')")
        activity("Contact",name="QA person",role="Lead",contact="qa@example.org")
        activity("Update",contact="new@example.org")
        activity("Contract",reference="AGR-01",owner="Lead",start="2020-01-01",end="2030-01-01",reminder="2020-12-01")
        p.fill("#partner-query","AGR-01")
        p.select_option("#partner-state","Renewal due")
        assert "new@example.org" in p.inner_text("#partner-results")
        if "--capture" in sys.argv and kind=="supplierActivity":
            p.screenshot(path="data/qa/partners-"+("phone" if mobile else "desktop")+".png")
        activity("Renew",end="2031-01-01",reminder="2030-12-01")
        activity("Note")
        activity("Archive")
        activity("End")
        assert len(api("manager","state")[kind])==7
        p=visit("auditor",page)
        assert not p.locator("[data-activity]").count()
        with p.expect_download() as result:
            p.click("#partner-csv")
        assert "Primary contact" in result.value.path().read_text(encoding="utf8")
    print("Partner contacts, changes, renewal reminders, renewal, archive, contract closure and exports passed")
    ep="management-reports"
    api("auditor",ep,dict(action="Capture"),403)
    api("manager",ep,status=403,farm=2)
    assert len(api("manager",ep)["farms"])==1
    p=visit("admin","reportDesk")
    p.wait_for_selector("#plan-form")
    assert p.locator("[data-farm-row]").count()==2
    p.select_option('#plan-form select',"Monthly")
    p.click("#plan-form button")
    p.wait_for_selector("#plan-current:has-text('Monthly')")
    p.wait_for_selector("#report-desk .desk-entry")
    assert len(api("admin",ep)["runs"])==1 and not api("admin",ep,farm=2)["runs"]
    api("manager",ep,dict(action="Schedule",cadence="Paused",version=0),400)
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/reports-"+("phone" if mobile else "desktop")+".png")
    p.click("#capture-now")
    p.wait_for_selector("#report-desk .desk-entry:has-text('Manual')")
    p.select_option("#plan-form select","Paused")
    p.click("#plan-form button")
    p.wait_for_selector("#plan-current:has-text('Paused')")
    p=visit("auditor","reportDesk")
    p.wait_for_selector("#runs-csv")
    assert not p.locator("#plan-form").count()
    for button in ["#runs-csv","#compare-csv"]:
        with p.expect_download() as result:
            p.click(button)
        assert "Profit / loss" in result.value.path().read_text(encoding="utf8")
    print("Multi-farm report scope, automatic snapshot, manual run, pause, read-only access and exports passed")
    def care(role,page,action,**values):
        p=visit(role,page)
        if page=="biosecurity":
            p.fill("#care-query",unit["name"])
        p.locator('[data-care="'+action+'"]').first.click()
        p.fill("#care-form textarea","QA "+action)
        for name,value in values.items():
            p.fill('#care-form [name="'+name+'"]',value)
        if action=="Complete":
            p.select_option("#care-form select",index=1)
        with p.expect_response(lambda r:"/api/records/" in r.url and r.request.method=="POST") as saved:
            p.click("#care-form button")
        assert saved.value.ok, saved.value.text()[:200]
        p.wait_for_selector("#field-sheet",state="hidden")
    state=api("admin","state")
    unit=next(p for p in state["ponds"] if p["id"]==state["batches"][0]["pondId"])
    for role in ["viewer","auditor","accountant","specialist"]:
        api(role,"records/healthEvents",{},403)
        api(role,"records/serviceEvents",{},403)
    for action in ["Schedule","Follow-up","Finish","Isolate"]:
        care("operator","biosecurity",action)
    p=visit("viewer","biosecurity")
    assert p.locator("#care-output article:has-text('Isolated')").count()==1
    assert not p.locator("[data-care]").count()
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/health-"+("phone" if mobile else "desktop")+".png")
    api("manager","records/harvests",dict(batchId=state["batches"][0]["id"],date="2026-01-01",count=1,weight=1),400)
    care("operator","biosecurity","Recheck")
    last=api("manager","state")["healthEvents"][-1]
    api("operator","records/healthEvents",dict(pondId=unit["id"],previousId=last["id"],action="Clear",note="QA"),403)
    care("approver","biosecurity","Clear")
    assert not api("viewer","state")["healthEvents"][-1]["isolated"]
    p=visit("manager","serviceBoard")
    p.click("#plan-service")
    p.select_option("#f-assetId",index=1)
    for name,value in dict(name="Seal service",owner="Team",intervalDays="30",dueDate="2021-01-01").items():
        p.fill("#f-"+name,value)
    save(p)
    care("operator","serviceBoard","Start")
    care("operator","serviceBoard","Escalate",owner="Shift lead")
    p=visit("manager","serviceBoard")
    assert "Shift lead" in p.inner_text("#care-output")
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/service-"+("phone" if mobile else "desktop")+".png")
    care("operator","serviceBoard","Complete",parts="1 seal",downtimeMinutes="25")
    state=api("manager","state")
    assert len(state["maintenance"])==2 and state["maintenance"][-1]["owner"]=="Team"
    assert state["serviceEvents"][-1]["issueId"] and state["serviceEvents"][-1]["downtimeMinutes"]==25
    assert next(i for i in state["inventory"] if i["name"]=="Pump seals")["quantity"]==3
    for page,term in [("serviceBoard","1 seal"),("biosecurity","QA Clear")]:
        p=visit("auditor",page)
        assert not p.locator("[data-care]").count()
        with p.expect_download() as report:
            p.click("#care-export")
        assert term in report.value.path().read_text(encoding="utf8")
    print("Screening, isolation, clearance, escalation, parts, downtime and recurrence passed")
    p=visit("viewer","stockDesk")
    assert not p.locator("[data-count],[data-order],#supply-export").count()
    assert not p.locator('a[href="#catchDesk"]').count()
    p=visit("manager","stockDesk")
    p.fill("#supply-search","QA Feed")
    p.click("[data-order]")
    assert p.input_value("#f-itemId")
    p.click("#close-dialog")
    p.click("[data-count]")
    p.fill("#supply-form input","7")
    p.fill("#supply-form textarea","Bag damaged")
    p.click("#supply-form button")
    p.wait_for_selector("[data-adjust]")
    p.select_option("#supply-filter","Count variance")
    p.click("[data-adjust]")
    assert p.input_value("#f-direction")=="Decrease" and float(p.input_value("#f-quantity"))==1
    with p.expect_response(lambda r:r.url.endswith("/api/documents") and r.request.method=="POST") as resp:
        save(p)
    doc=resp.value.json()
    assert doc["payload"]["countId"]
    for role,action in [("manager","submit"),("approver","approve"),("manager","post")]:
        doc=api(role,"documents/"+doc["id"]+"/"+action,dict(expectedVersion=doc["version"]))
    assert next(i for i in api("manager","state")["inventory"] if i["name"]=="QA Feed")["quantity"]==7
    p=visit("manager","catchDesk")
    p.fill("#supply-search","POD-1")
    p.locator("#supply-results summary").first.click()
    assert "QA customer" in p.inner_text("#supply-results") and "DSP-1" in p.inner_text("#supply-results")
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/catch-"+("phone" if mobile else "desktop")+".png")
    p.click("[data-catch]")
    p.fill("#supply-form textarea","Inspect ice")
    p.click("#supply-form button")
    p.wait_for_selector("#supply-results :text('Awaiting independent release')")
    hold=api("manager","state")["catchControls"][-1]
    release=dict(harvestId=hold["harvestId"],previousId=hold["id"],status="Released",note="QA")
    for role in ["viewer","operator","accountant","auditor","specialist"]:
        api(role,"records/catchControls",release,403)
    api("manager","records/catchControls",release,400)
    p=visit("approver","catchDesk")
    p.select_option("#supply-filter","Held")
    p.click("[data-catch]")
    p.fill("#supply-form textarea","Inspection completed")
    p.click("#supply-form button")
    p.wait_for_selector("#field-sheet",state="hidden")
    assert api("manager","state")["catchControls"][-1]["status"]=="Released"
    p=visit("auditor","catchDesk")
    assert not p.locator("[data-catch]").count()
    with p.expect_download() as trace:
        p.click("#supply-export")
    assert "INV-1" in trace.value.path().read_text(encoding="utf8")
    print("Physical count, adjustment posting, catch trace, hold, independent release and export passed")
    p = visit("operator","handover")
    p.select_option("#round-shift","Morning")
    p.locator("#round-results [data-round-add]").first.click()
    assert p.input_value("#f-pondId") and p.input_value("#f-shift")=="Morning"
    for check in ["fishCheck","barrierCheck","waterCheck","equipmentCheck"]:
        p.select_option("#f-"+check,"Issue" if check=="barrierCheck" else "Checked")
    p.fill("#f-note","QA net needs repair")
    p.context.set_offline(True)
    try:
        save(p)
        p.wait_for_selector("#field-sync:has-text('1 pending')")
    finally:
        p.context.set_offline(False)
    p.wait_for_selector(".rounds article:has-text('QA net needs repair')")
    assert p.evaluate("fieldQueue().length")==0
    record=api("operator","state")["fieldRounds"][-1]
    assert record["flagged"]
    decision=dict(roundId=record["id"],status="Verified",note="QA")
    for role in ["viewer","operator","auditor","accountant","specialist"]:
        api(role,"records/roundReviews",decision,403)
    assert not visit("viewer","oversight").locator("[data-review],[data-finish],#round-csv").count()
    p=visit("approver","oversight")
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/round-"+("phone" if mobile else "desktop")+".png")
    p.click("[data-review]")
    p.select_option("#round-decision select","Correction required")
    p.fill("#round-decision [name=owner]","QA team")
    p.fill("#round-decision textarea","Repair net and recheck")
    p.click("#round-decision button")
    p.wait_for_selector("#field-sheet",state="hidden")
    state=api("admin","state")
    assert state["roundReviews"][-1]["taskId"]==state["tasks"][-1]["id"]
    p=visit("operator","oversight")
    p.once("dialog",lambda d:d.accept())
    p.click("[data-finish]")
    p.wait_for_selector(".rounds article:has-text('Recheck')")
    p=visit("manager","oversight")
    p.click("[data-review]")
    p.select_option("#round-decision select","Verified")
    p.fill("#round-decision textarea","QA repair checked")
    p.click("#round-decision button")
    p.wait_for_selector("#field-sheet",state="hidden")
    p=visit("auditor","oversight")
    p.select_option("#round-state","Verified")
    with p.expect_download() as report:
        p.click("#round-csv")
    assert "QA repair checked" in report.value.path().read_text(encoding="utf8")
    api("approver","records/roundReviews",decision,400)
    own=api("manager","records/fieldRounds",dict(record,actorId=-1))["fieldRounds"][-1]
    assert own["actorId"]!=-1
    api("manager","records/roundReviews",dict(decision,roundId=own["id"],actorId=-1),400)
    print("Offline round, independent review, corrective task, audit export and access controls passed")
    p = pages["admin"]
    def configured(route):
        response = route.fetch()
        state = response.json()
        state["weatherSettings"] = [dict(id="qa",provider="Open-Meteo non-commercial",locationName="Bhopal")]
        route.fulfill(response=response,json=state)
    model = dict(locationName="Bhopal",fetchedAt="2026-12-22T12:00:00Z",
        forecast=dict(timezone="Asia/Kolkata",current=dict(temperature_2m=26,weather_code=61,is_day=1,time="2026-12-22T12:00"),
        daily=dict(time=["2026-12-"+str(d) for d in range(22,29)],weather_code=[61]*7,precipitation_sum=[6]*7,
        temperature_2m_max=[29]*7,temperature_2m_min=[17]*7,precipitation_probability_max=[80]*7,wind_speed_10m_max=[9]*7)))
    p.route("**/api/state",configured)
    p.route("**/api/weather",lambda route: route.fulfill(json=model))
    visit("admin","weather")
    p.wait_for_selector(".weather-day",timeout=8000)
    assert p.locator(".weather-day").count()==7
    assert "26" in p.inner_text(".weather-temperature")
    with p.expect_response("**/api/weather"):
        p.click("#fetch-weather")
    p.unroute("**/api/weather")
    p.unroute("**/api/state")
    print("Automatic and manual seven-day forecast passed with fixture")
    p = visit("admin","insights")
    for group in ["unit","species","batch"]:
        p.select_option("#compare-by",group)
        assert p.locator("#report-body td").count()>0
    assert "Expenses" in p.text_content("#report-body")
    assert "99.7%" in p.text_content("#report-body")
    assert p.locator("#report-body table").nth(1).locator("td").all_text_contents()[3:8]==["900","20","520","800","-80"]
    with p.expect_download() as result:
        p.click("#bi-export")
    assert "Performance to date" in result.value.path().read_text(encoding="utf8")
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/insights-"+("phone" if mobile else "desktop")+".png")
    p = visit("specialist","insights")
    assert "Expenses" not in p.text_content("#report-body")
    assert not p.locator("#bi-export").count()
    p = visit("viewer","incidents")
    assert not p.locator("[data-event]").count()
    for role,status in [("manager","Acknowledged"),("admin","Escalated"),("manager","Resolved")]:
        p = visit(role,"incidents")
        p.locator('[data-event="'+status+'"]').first.click()
        p.fill(".bi-form input[name=owner]","QA shift")
        p.fill(".bi-form textarea","Verify oxygen")
        p.click(".bi-form button")
        p.wait_for_selector("#field-sheet",state="hidden",timeout=5000)
    assert api("viewer","state")["alertEvents"][-1]["status"]=="Resolved"
    print("Report grouping, export, financial visibility, alert handoff and resolution passed")
    p = visit("manager","ponds")
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/map-"+("phone" if mobile else "desktop")+".png")
    p.click("#add")
    for name,value in dict(name="East cage",species="Rohu",area="0.0036",oxygenMin="5",layoutSlot="a1").items():
        p.fill("#f-"+name,value)
    p.select_option("#f-unitType","Square cage")
    save(p)
    p.get_by_role("button",name="Square cage",exact=True).click()
    card = p.locator(".unit-card:visible").filter(has_text="East cage")
    card.click()
    assert "36 m²" in p.inner_text(".unit-detail")
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/profile-"+("phone" if mobile else "desktop")+".png")
    p.click("#unit-qr")
    image = p.locator(".unit-label svg").screenshot()
    pixels=cv2.imdecode(np.frombuffer(image,np.uint8),0)
    detector=cv2.QRCodeDetector()
    for scale in (1,2,3,0.75):
        link=detector.detectAndDecode(cv2.resize(pixels,None,fx=scale,fy=scale))[0]
        if link:
            break
    assert link.startswith(base+"/#ponds?farm=1&unit="),link
    p.click("#back-unit")
    p.click("#edit-unit")
    assert p.input_value("#f-layoutSlot")=="A1"
    p.fill("#f-layoutSlot","B3")
    save(p)
    for name in pages:
        page=pages[name]
        print('Scanning label',name,flush=True)
        page.goto(link)
        page.wait_for_selector(".unit-detail")
        assert "East cage" in page.inner_text("#sheet-title")
        assert "B3" in page.inner_text(".unit-detail")
        assert page.eval_on_selector("#field-sheet","e=>e.scrollWidth<=e.clientWidth+1")
        assert bool(page.locator("[data-log]").count()) == (name in ["admin","operator","manager"]), name
        if name=="operator":
            page.click('[data-log="readings"]')
            assert page.input_value("#f-pondId")==link.split("unit=")[1]
            page.click("#close-dialog")
        else:
            page.click("#field-sheet .section-head button")
    p = visit("operator","overview")
    if "--capture" in sys.argv:
        p.screenshot(path="data/qa/home-"+("phone" if mobile else "desktop")+".png")
    p.click("#overview-tools > summary")
    p.click('.unit-board a[href="#ponds"]')
    p.locator(".unit-card").filter(has_text="East cage").click()
    p.click('[data-log="readings"]')
    p.fill("#f-temperature","25.6")
    save(p)
    p=visit("viewer","ponds")
    p.locator(".unit-card").filter(has_text="East cage").click()
    assert "25.6" in p.inner_text(".unit-detail")
    p.click("#unit-events button")
    p.wait_for_selector("#record-dialog[open]")
    p.click("#close-dialog")
    print("Unit map, cage creation, edit, QR decode, scoped actions and roles passed",flush=True)
    p = visit("manager", "expenses")
    p.click("#add")
    p.select_option("#f-category", label="Fuel")
    p.fill("#f-description", "Aerator diesel")
    p.fill("#f-amount", "123")
    with p.expect_response(
        lambda r: "/api/documents" in r.url and r.request.method == "POST"
    ) as resp:
        save(p)
    d = resp.value.json()
    assert d["status"] == "Draft"
    d = docact("manager", d, "submit", "Submitted")
    for role in (
        "manager",
        "viewer",
        "operator",
        "accountant",
        "auditor",
        "specialist",
    ):
        api(
            role,
            "documents/" + d["id"] + "/approve",
            dict(expectedVersion=d["version"]),
            403,
        )
    d = docact("approver", d, "reject", "Rejected")
    p = visit("manager", "documents")
    p.click('[data-doc-action="edit"][data-doc-id="' + d["id"] + '"]')
    p.fill("#f-amount", "125")
    save(p)
    d = docact("manager", d, "submit", "Submitted")
    d = docact("approver", d, "approve", "Approved")
    d = docact("accountant", d, "post", "Posted")
    assert any(
        x["amountPaise"] == 12500 for x in api("auditor", "exports/expenses")["rows"]
    )
    r = docact("accountant", d, "reverse", "Draft")
    r = docact("accountant", r, "submit", "Submitted")
    r = docact("approver", r, "approve", "Approved")
    docact("accountant", r, "post", "Posted")
    assert any(
        x["id"] == d["recordId"] and x["reversed"]
        for x in api("auditor", "state")["expenses"]
    )
    print("Expense rejection, edit, approval, posting, export and reversal passed")
    p = visit("operator", "tasks")
    p.click("#add")
    p.fill("#f-name", "QA inspect aerator")
    p.select_option("#f-pondId", index=1)
    p.fill("#f-dueDate", "2026-12-14")
    p.fill("#f-owner", "Crew")
    save(p)
    assert "QA inspect aerator" in visit("viewer", "tasks").inner_text("main")
    print("Operator to viewer passed")
    if mobile:
        p.tap("#field-add")
        p.tap('#field-sheet [data-kind="readings"]')
        p.wait_for_selector("#record-dialog[open] #f-pondId")
        p.tap("#close-dialog")
        assert not pages["viewer"].locator("#field-add").count()
    p = visit("manager", "myWorkspace")
    p.fill("#own-leave-form [name=start]", "2026-12-20")
    p.fill("#own-leave-form [name=end]", "2026-12-21")
    p.fill("#own-leave-form [name=reason]", "Family event")
    with p.expect_response("**/api/employee/leave") as response:
        p.click("#own-leave-form button")
    assert response.value.ok
    assert not visit("manager", "leaveReview").locator("[data-leave-review]").count()
    p = visit("approver", "leaveReview")
    p.click("[data-decision=Approved]")
    p.fill("#fields [name=note]", "Coverage arranged")
    save(p)
    assert "Coverage arranged" in visit("manager", "myWorkspace").inner_text("main")
    print("Leave and independent review passed")

    def bank_post(kind, fields):
        p = visit("accountant", kind)
        if kind == "bankStatementImports":
            p.click("#import-bank-csv")
            p.fill("#import-reference", "QA-CSV")
            p.select_option("#import-bank", bank)
            csv = "date,direction,amount,reference\r\n2020-03-02,Credit,1000,QA-BANK-01\r\n"
            p.set_input_files(
                "#bank-csv-file",
                dict(name="test.csv", mimeType="text/csv", buffer=csv.encode()),
            )
        else:
            p.click("#add")
            for key, value in fields.items():
                field = p.locator("#f-" + key)
                if field.evaluate("e=>e.tagName") == "SELECT":
                    if key == "journalLineId":
                        assert field.locator("option:enabled").count() == 2
                        assert "₹" in field.inner_text()
                    field.select_option(value)
                else:
                    field.fill(value)
        with p.expect_response(
            lambda r: r.url.endswith("/api/documents") and r.request.method == "POST"
        ) as response:
            save(p)
        doc = response.value.json()
        doc = docact("accountant", doc, "submit", "Submitted")
        doc = docact("approver", doc, "approve", "Approved")
        return docact("accountant", doc, "post", "Posted")["recordId"]

    bank = bank_post(
        "bankAccounts",
        dict(
            date="2020-03-01",
            name="QA Operating",
            bankName="QA Bank",
            lastFour="1234",
            statementOpening="0",
        ),
    )
    funding = bank_post(
        "funds",
        dict(
            date="2020-03-01", description="Capital", amount="1000", bankAccountId=bank
        ),
    )
    second = bank_post(
        "funds",
        dict(
            date="2020-03-01",
            description="Second deposit",
            amount="50",
            bankAccountId=bank,
        ),
    )
    bank_post("bankStatementImports", {})
    state = api("auditor", "state")
    line = next(
        r["id"]
        for r in state["journal"]
        if r["sourceId"] == funding and r["debitPaise"] == 100000
    )
    statement = next(
        r["id"] for r in state["bankStatements"] if r["reference"] == "QA-BANK-01"
    )
    bank_post(
        "bankReconciliations",
        dict(
            bankAccountId=bank,
            statementId=statement,
            journalLineId=line,
            reason="Bank confirmed",
        ),
    )
    p = visit("auditor", "bankReport")
    values = (
        p.locator("tbody tr")
        .filter(has_text="QA Operating")
        .locator("td")
        .all_text_contents()
    )
    assert values[1:] == ["₹1,050.00", "₹1,000.00", "₹50.00", "1", "0"], values
    second_line = next(
        r["id"]
        for r in state["journal"]
        if r["sourceId"] == second and r["debitPaise"] == 5000
    )
    extra = bank_post(
        "bankStatements",
        dict(
            date="2020-03-02",
            bankAccountId=bank,
            direction="Credit",
            amount="50",
            reference="QA-BANK-02",
        ),
    )
    bank_post(
        "bankReconciliations",
        dict(
            bankAccountId=bank,
            statementId=extra,
            journalLineId=second_line,
            reason="Second deposit verified",
        ),
    )
    p = visit("auditor", "bankReport")
    values = (
        p.locator("tbody tr")
        .filter(has_text="QA Operating")
        .locator("td")
        .all_text_contents()
    )
    assert values[1:] == ["₹1,050.00", "₹1,050.00", "₹0.00", "0", "0"], values
    assert (
        not visit("auditor", "bankStatementImports").locator("#import-bank-csv").count()
    )
    print(
        "Bank account, funding, CSV import, reconciliation and auditor balances passed"
    )

    checks = 0
    kinds = pages["admin"].evaluate(
        "Object.entries(permissionResource).filter(([k])=>!definitions[k]?.control).map(([k,v])=>[k,v])"
    )
    for role, p in pages.items():
        perms = p.evaluate("data.access.permissions")
        for k, res in kinds:
            for action, path in [("read", "registers/"), ("export", "exports/")]:
                api(
                    role,
                    path + k,
                    status=200
                    if "*" in perms
                    or (res + ".read" in perms and res + "." + action in perms)
                    else 403,
                )
                checks += 1
            for act, method, tail in [
                ("create", "POST", ""),
                ("update", "PATCH", "/example"),
            ]:
                if "*" not in perms and res + "." + act not in perms:
                    api(role, "records/" + k + tail, {}, 403, method=method)
                    checks += 1
        print(role, checks)
    print("RBAC checks", checks)
    # Seed only the disposable server, never the normal local database.
    viewer_password = secrets.token_urlsafe(24)
    def seed_viewer():
        return subprocess.run(
            [exe, "--seed-demo-viewer"], cwd=directory, env=environment,
            input=viewer_password, text=True, capture_output=True, timeout=30,
        )

    assert seed_viewer().returncode != 0
    subprocess.run(
        [exe, "--seed-demo"],
        cwd=directory,
        env=environment,
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    demo = next(f["id"] for f in api("admin", "farms") if f.get("demo"))
    seeded = seed_viewer()
    assert seeded.returncode == 0, seeded.stderr
    assert seed_viewer().returncode != 0
    viewer = api("lakeview", "login", dict(name="demo.viewer", password=viewer_password))["user"]
    assert viewer["role"] == "viewer" and viewer["farms"] == [demo]
    api("lakeview", "state", farm=demo)
    api("lakeview", "state", farm=1, status=403)
    api("lakeview", "users", farm=demo, status=403)
    api("lakeview", "memberships", {}, farm=demo, status=428)
    api("lakeview", "records/readings", {}, farm=demo, status=403)
    api("lakeview", "logout", {})
    sessions.pop("lakeview").close()
    if mobile:
        phone = pages["admin"].context.browser.new_page(
            viewport={"width":320, "height":680}, is_mobile=True, has_touch=True
        )
        phone.set_default_timeout(12000)
        phone.goto(base)
        phone.fill("#username", "demo.viewer")
        phone.fill("#password", viewer_password)
        phone.tap("#auth-form button")
        phone.wait_for_selector("#field-alerts")
        assert phone.input_value("#farm-select") == str(demo)
        assert phone.locator("#farm-select option").count() == 1
        assert not phone.locator('#field-add, a[href="#users"], a[href="#memberships"]').count()
        phone.tap("#field-alerts")
        phone.wait_for_selector("#field-sheet[open]")
        phone.tap("#field-sheet button")
        phone.tap("#logout")
        phone.wait_for_selector("#auth-form")
        phone.close()
    print("Demo viewer creation, duplicate protection and farm scope passed")
    for role in sessions:
        if role != "admin":
            who = api(role, "session")["user"]
            api(
                "admin",
                "users/" + str(who["id"]),
                dict(name=who["name"], role=who["role"], farms=[1, demo]),
                method="PATCH",
            )
            if role == "specialist":
                api(
                    "admin",
                    "memberships",
                    dict(userId=who["id"], farmId=demo, role="water-specialist"),
                )
    initial = api("admin", "state", farm=demo)
    gateway = next(
        x
        for x in reversed(initial["devices"])
        if x["protocol"] in ("HTTP gateway", "MQTT adapter")
    )
    sample = dict(deviceId=gateway["id"], scenario="normal")
    api("manager", "iot/simulate", sample, status=403, farm=1)
    api("admin", "iot/simulate", sample, status=403, farm=2)
    for role in (
        "viewer",
        "operator",
        "auditor",
        "approver",
        "accountant",
        "specialist",
    ):
        api(role, "iot/simulate", sample, status=403, farm=demo)
        p = pages[role]
        p.goto(base + "/#iot")
        p.reload()
        p.wait_for_selector("#farm-select")
        assert p.input_value("#farm-select") == str(demo)
        assert not p.locator("#iot-demo-sample").count()
    for role, scenario, oxygen, turbidity in [
        ("admin", "low-oxygen", 2.5, 18),
        ("manager", "turbid", 6, 95),
        ("manager", "normal", 6, 18),
    ]:
        p = visit(role, "iot")
        p.select_option("#iot-demo-device", gateway["id"])
        p.select_option("#iot-demo-scenario", scenario)
        with p.expect_response("**/api/iot/simulate") as resp:
            p.click("#iot-demo-sample")
        assert resp.value.ok, resp.value.text()
        result = resp.value.json()
        assert result["simulated"]
        p.wait_for_load_state("networkidle")
        assert p.input_value("#iot-demo-device") == gateway["id"]
        assert p.input_value("#iot-demo-scenario") == scenario
        assert "Simulated" in p.inner_text("#iot-result")
        assert (
            "Simulation active"
            in p.locator("tr").filter(has_text=gateway["name"]).first.inner_text()
        )
        state = api("operator", "state", farm=demo)
        r = next(x for x in state["readings"] if x["id"] == result["readingId"])
        assert (
            r["demo"]
            and r["pondId"] == gateway["pondId"]
            and r["oxygen"] == oxygen
            and r["turbidity"] == turbidity
        )
        q = visit("viewer", "monitoring")
        q.select_option("#monitor-pond", gateway["pondId"])
        cards = q.locator(".monitor-card").all_inner_texts()
        assert "Simulated reading" in cards[1] and "Simulated reading" in cards[3]
        assert str(oxygen) in cards[1] and str(turbidity) in cards[3], cards[:4]
        assert ("Below limit" if oxygen < 5 else "Within configured limits") in cards[
            1
        ], cards[1]
        assert (
            "Above limit" if turbidity > 40 else "Within configured limits"
        ) in cards[3], cards[3]
    assert (
        len(api("admin", "state", farm=demo)["readings"])
        == len(initial["readings"]) + 3
    )
    print("All simulator scenarios, permission denials and viewer alerts passed")

    uid = api("specialist", "session")["user"]["id"]
    p = visit("admin", "memberships")
    p.click("#assign-role")
    p.select_option("#grant-user", str(viewer["id"]))
    assert p.locator("#grant-farm option").count() == 1
    assert p.input_value("#grant-farm") == str(demo)
    assert "Lakeview" in p.inner_text("#grant-preview")
    assert "viewer role" in p.inner_text("#grant-preview")
    if mobile:
        for width, height in [(320, 680), (667, 375), (390, 844)]:
            p.set_viewport_size(dict(width=width, height=height))
            assert p.locator("#record-dialog").evaluate(
                "d => d.open && d.scrollWidth <= d.clientWidth + 1 && d.offsetHeight <= innerHeight"
            )
            p.locator("#submit-record").click(trial=True)
            p.locator("#close-dialog").click(trial=True)
    p.select_option("#grant-user", str(uid))
    p.select_option("#grant-farm", "1")
    assert p.input_value("#grant-role") == "water-specialist"
    p.select_option("#grant-role", ":default")
    assert "manager role" in p.inner_text("#grant-preview")
    save(p)
    assert api("specialist", "state")["access"]["role"] == "manager"
    p = pages["specialist"]
    p.reload()
    p.select_option("#farm-select", "1")
    p.locator('a[href="#reports"]').wait_for(state="attached")
    p.goto(base + "/#reports")
    p.wait_for_selector("#backup")
    api(
        "admin",
        "users/" + str(uid),
        dict(name="QAspecialist", role="viewer", farms=[1]),
        method="PATCH",
    )
    p = pages["specialist"]
    p.click("#refresh")
    p.get_by_text("Access restricted", exact=True).wait_for()
    assert not p.locator("#backup").count()
    api("admin", "users/" + str(uid), dict(disabled=True), method="PATCH")
    api("specialist", "state", status=401)
    for role in sessions:
        if role == "specialist":
            continue
        api(role, "logout", {})
        api(role, "state", status=401)
    print("Grant reset, role change, revocation and logout passed")


def main():
    if not __debug__:
        raise RuntimeError("Assertions are required")
    root = Path(__file__).resolve().parents[1]
    os.chdir(root)
    Path("data/qa").mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as d:
        tmp = Path(d)
        for folder in ("src", "assets", "website"):
            shutil.copytree(root / folder, tmp / folder)
        for f in [
            *root.glob("*.js"),
            root / "styles.css",
            root / "field.css",
            root / "app.webmanifest",
            root / "icon-192.png",
            root / "icon-512.png",
            root / "index.html",
            root / "seed.json",
            root / "Cargo.lock",
        ]:
            shutil.copy2(f, tmp)
        (tmp / "Cargo.toml").write_text(
            Path("Cargo.toml").read_text("utf8").replace("fisheries360", "rolefixture"),
            "utf8",
        )
        main_rs = tmp / "src/main.rs"
        main_rs.write_text(main_rs.read_text("utf8").replace(":3600", ":13600"), "utf8")
        env = dict(os.environ)
        cargo = root / ".tools/cargo/bin/cargo.exe"
        if cargo.exists():
            env.update(
                CARGO_HOME=str(root / ".tools/cargo"),
                RUSTUP_HOME=str(root / ".tools/rustup"),
            )
        else:
            cargo = "cargo"
        subprocess.run(
            [
                cargo,
                "build",
                "--offline",
                "--manifest-path",
                tmp / "Cargo.toml",
                "--target-dir",
                root / "target",
            ],
            env=env,
            check=True,
        )
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 13600))
        env.update(
            FISHERIES_DB=str(tmp / "qa.db"),
            FISHERIES_KEY_FILE=str(tmp / "test.key"),
            FISHERIES_REQUIRE_MFA="1",
        )
        exe = (
            root
            / "target/debug"
            / ("rolefixture.exe" if os.name == "nt" else "rolefixture")
        )
        with subprocess.Popen([exe], cwd=d, env=env) as server:
            try:
                run(server, exe, d, env)
            finally:
                server.terminate()
                server.wait()


if __name__ == "__main__":
    main()
