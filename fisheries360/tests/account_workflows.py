"""Exercise account management against the temporary role_workflows fixture only."""
import base64, hmac, secrets, sqlite3, time
from pathlib import Path


def check_accounts(pages, api, base, pwd, environment):
    assert base == "http://127.0.0.1:13600"
    admin, viewer = pages["admin"], pages["viewer"]

    def fits(page, selector):
        assert page.locator(selector).evaluate(
            "e=> e.scrollWidth<=e.clientWidth+1 && document.documentElement.scrollWidth<=innerWidth+1"
        ), selector

    def submit(p):
        p.click("#submit-record")
        p.wait_for_selector("#record-dialog", state="hidden")


    for role in ("viewer", "operator", "accountant", "manager", "approver", "auditor", "specialist"):
        api(role, "users/invitations", status=403)
        api(role, "users/invitations", {"name":"denied","farm":1,"role":"viewer"}, 403)
        assert pages[role].locator('a[href="#accountManagement"]').count() == 0
    admin.goto(base + "/#accountManagement")
    admin.wait_for_selector("#invite-team")
    for width in [320, 390, 768, 1366]:
        admin.set_viewport_size(dict(width=width, height=800))
        fits(admin, ".acct-admin")
    admin.set_viewport_size(dict(width=390, height=844))
    admin.click("#account-create")
    admin.fill("#f-name", "Account test")
    admin.fill("#f-password", pwd)
    assert admin.input_value("#f-role") == "viewer"
    submit(admin)
    account = admin.locator("#team-list li").filter(has_text="Account test")
    account.locator("[data-acct-edit]").click()
    admin.select_option("#f-role", "operator")
    submit(admin)
    assert "operator" in account.inner_text()
    account.locator("[data-acct-disable]").click()
    submit(admin)
    account.get_by_text("Enable",exact=True).wait_for()
    account.locator("[data-acct-disable]").click()
    submit(admin)
    account.get_by_text("Deactivate",exact=True).wait_for()
    reset = secrets.token_hex(12)
    account.locator("[data-acct-reset]").click()
    for name in ["password","confirm"]:
        admin.fill(f"#fields [name={name}]", reset)
    submit(admin)
    api("reset", "login", dict(name="Account test",password=reset))
    api("reset", "logout", {})
    print("Admin create, edit, deactivate, reactivate and password reset passed")

    def issue(name):
        admin.click("#invite-team")
        admin.fill("#fields [name=name]",name)
        admin.select_option("#fields [name=farm]", "2")
        admin.select_option("#fields [name=role]", "operator")
        assert "operator role at QA Second" in admin.inner_text("#grant-preview")
        admin.select_option("#fields [name=role]", "viewer")
        admin.select_option("#fields [name=farm]", "1")
        assert "viewer role at Demo Farm" in admin.inner_text("#grant-preview")
        admin.click("#submit-record")
        link=admin.input_value("#invite-url")
        assert link.startswith(base+"/#join=")
        admin.click("#close-dialog")
        admin.locator("[data-cancel-invite]").wait_for()
        return link

    link = issue("Cancelled")
    admin.click("[data-cancel-invite]")
    submit(admin)
    admin.locator("[data-cancel-invite]").wait_for(state="detached")
    api("viewer","join",dict(token=link.split("=")[-1],password=pwd),400)
    expired=api("admin","users/invitations",dict(name="Expired",farm=1,role="viewer"))
    db=Path(environment["FISHERIES_DB"])
    assert db.name=="qa.db"
    with sqlite3.connect(db) as connection:
        connection.execute("UPDATE team_invites SET expires=0 WHERE name='Expired'")
    connection.close()
    api("viewer","join",dict(token=expired["token"],password=pwd),400)
    api("admin","users/invitations",dict(name="Bad role",farm=1,role="admin"),400)
    link=issue("Invitee")
    phone=admin.context.browser.new_page(viewport={"width":320,"height":680},is_mobile=True,has_touch=True)
    phone.set_default_timeout(10000)
    phone.goto(link)
    fits(phone,"#accept-invite")
    for name in ["password","confirm"]:
        phone.fill(f"#accept-invite [name={name}]",pwd)
    phone.tap("#accept-invite button")
    phone.wait_for_selector("#accept-invite [role=status]")
    api("viewer","join",dict(token=link.split("=")[-1],password=pwd),400)
    assert api("invited","login",dict(name="Invitee",password=pwd))["user"]["farms"]==[1]
    print("Invitation creation, cancellation, acceptance and replay protection passed")
    phone.goto(base)
    phone.fill("#username","Invitee")
    phone.fill("#password",pwd)
    phone.tap("#auth-form button")
    phone.tap(".acct-menu summary")
    phone.tap('.acct-menu a[href="#myAccount"]')
    phone.wait_for_selector("#profile-settings")
    fits(phone,".acct-layout")
    phone.fill('[name=displayName]',"Lakeview Team")
    phone.fill('[name=email]',"lakeview@example.test")
    phone.fill('[name=phone]',"1234567890")
    phone.set_input_files("#photo-file",Path("icon-192.png").resolve())
    phone.wait_for_selector("#clear-photo:visible")
    phone.select_option('[name=theme]',"dark")
    phone.select_option('[name=language]',"hi")
    phone.uncheck('[name=waterAlerts]')
    phone.uncheck('[name=taskAlerts]')
    with phone.expect_response("**/api/account") as saved:
        phone.tap("#save-settings")
    assert saved.value.ok, saved.value.status
    phone.reload()
    phone.wait_for_selector("#profile-settings .acct-avatar img")
    assert phone.input_value("[name=displayName]")=="Lakeview Team"
    assert phone.locator('html').get_attribute("data-theme")=="dark"
    assert not phone.is_checked('[name=waterAlerts]')
    assert not phone.is_checked('[name=taskAlerts]')
    assert "सहेजें" in phone.inner_text("#save-settings")
    assert api("viewer","account")["profile"].get("email") is None
    phone.tap("#clear-photo")
    with phone.expect_response("**/api/account"):
        phone.tap("#save-settings")
    assert not api("invited","account")["profile"]["photo"]
    assert any("Android" in (r.get("device") or "") or "Chrome" in (r.get("device") or "")
               for r in api("invited","account")["history"])
    print("Mobile profile photo, preferences, history and isolation passed")
    api("invited","account/password",dict(currentPassword="incorrect",password=pwd),400)
    api("invited","users/invitations",dict(name="Block",role="viewer",farm=1),428)
    phone.tap('[data-mfa-action="enroll"]')
    phone.fill("#fields [name=password]",pwd)
    submit(phone)
    secret=phone.locator(".acct-layout code").inner_text()
    digest=hmac.digest(base64.b32decode(secret),int(time.time()//30).to_bytes(8,"big"),"sha1")
    offset=digest[-1]&15
    code=(int.from_bytes(digest[offset:offset+4],"big")&0x7fffffff)%1000000
    phone.tap('[data-mfa-action="confirm"]')
    phone.fill("#fields [name=password]",pwd)
    phone.fill("#fields [name=code]",f"{code:06}")
    submit(phone)
    recovery=phone.locator(".acct-layout pre").inner_text().splitlines()
    assert len(recovery)==10
    phone.tap('[data-mfa-action="dismiss"]')
    api("invited","account",status=401)
    api("invited","login",dict(name="Invitee",password=pwd,code=recovery[0]))
    phone.reload()
    phone.tap("[data-revoke-session]")
    phone.locator("[data-revoke-session]").wait_for(state="detached")
    api("invited","state",status=401)
    phone.tap('[data-mfa-action="disable"]')
    phone.fill("#fields [name=password]",pwd)
    phone.fill("#fields [name=code]",recovery[1])
    submit(phone)
    phone.wait_for_selector('[data-mfa-action="enroll"]')
    api("invited","login",dict(name="Invitee",password=pwd))
    print("MFA enrollment, recovery, device revocation and disable passed")
    phone.tap("#account-password")
    new=secrets.token_hex(14)
    phone.fill("#fields [name=currentPassword]",pwd)
    phone.fill("#fields [name=password]",new)
    phone.fill("#fields [name=confirm]",new)
    phone.tap("#submit-record")
    phone.wait_for_selector("#auth-form")
    api("invited","account",status=401)
    creds=dict(name="Invitee",password=new)
    api("invited","login",creds)
    phone.fill("#username","Invitee")
    phone.fill("#password",new)
    phone.tap("#auth-form button")
    phone.tap("#logout-all")
    phone.tap("#submit-record")
    phone.wait_for_selector("#auth-form")
    api("invited","state",status=401)
    phone.close()
    print("Password change and global sign-out invalidated both devices")
