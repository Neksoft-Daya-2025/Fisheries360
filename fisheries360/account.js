"use strict";
definitions.myAccount={title:"My account",group:"Account",control:true,description:"Personal details, farm access and sign-in security."};
definitions.accountManagement={title:"Account management",group:"Administration",control:true,adminOnly:true,description:"Manage team access across farms and review account activity."};

let accountData={profile:{},farms:[],history:[]}, teamData={invites:[],history:[]};
let reminderKey="";
const accountText=(en,hi)=>accountData.profile.language==="hi"?hi:en;
const accountTime=value=>new Date(value).toLocaleString(accountText("en-IN","hi-IN"),{dateStyle:"medium",timeStyle:"short"});
const accountName=()=>accountData.profile.displayName||user.name;
const optionList=(entries,chosen)=>entries.map(([v,label])=>`<option value="${esc(v)}" ${String(v)===String(chosen)?"selected":""}>${esc(label)}</option>`).join("");
const appearanceMedia=window.matchMedia?.("(prefers-color-scheme: dark)");
function applyAppearance(){
  const theme=accountData.profile.theme;
  if(theme)setFieldTheme(theme==="system"?(appearanceMedia?.matches?"dark":"light"):theme);
}
appearanceMedia?.addEventListener?.("change",()=>{if(accountData.profile.theme==="system")applyAppearance()});
function accountAvatar(){
  const p=accountData.profile;
  return `<span class="acct-avatar">${p.photo?`<img src="${esc(p.photo)}" alt="">`:esc(accountName().slice(0,2).toUpperCase())}</span>`;
}
function accountMenu(){
  return `<details class="acct-menu"><summary aria-label="${accountText("Account menu","खाता मेनू")}">${accountAvatar()}<span class="acct-who">${esc(accountName())}<small>${esc(data.access?.role||user.role)}</small></span>▾</summary>
    <div class="acct-dropdown"><strong>${esc(accountName())}</strong>
      <a href="#myAccount">${accountText("My account","मेरा खाता")}</a>
      ${user.role==="admin"?'<a href="#accountManagement">Account management</a>':""}
      <a href="#securityCenter">${accountText("Security & sessions","सुरक्षा और सत्र")}</a>
      <button id="theme-toggle" class="text-button">Dark mode</button>
      <button id="menu-exit" class="text-button">${accountText("Sign out","साइन आउट")}</button>
    </div></details>`;
}
function activityList(rows){
  const names={"login.succeeded":"Signed in","login.failed":"Failed sign-in","logout.completed":"Signed out","logout.all":"Signed out everywhere","password.changed":"Password changed","password.reset":"Team password reset","mfa.authentication_failed":"Verification failed","sso.login":"SSO sign-in"};
  return rows.length?`<ol class="acct-feed">${rows.map(r=>`<li><div><strong>${esc(names[r.action]||r.action.replaceAll("."," "))}</strong>
    <small>${esc(r.name)}${r.device?" · "+esc(r.device):""}</small></div><time>${esc(accountTime(r.at))}</time></li>`).join("")}</ol>`:"<p>No recent activity.</p>";
}
function deviceList(rows){
  return `<ul class="acct-feed">${rows.map(s=>`<li><div><strong>${esc(s.device||"Browser session")}${s.current?" · This device":""}</strong><small>${esc(s.username)} · Expires ${esc(accountTime(s.expires*1000))}</small></div>
    ${s.current?"":`<button data-revoke-session="${esc(s.id)}">Revoke</button>`}</li>`).join("")}</ul>`;
}
function personalAccount(){
  const p=accountData.profile, tr=accountText;
  const field=(key,label,n,type="text")=>`<label>${label}<input name="${key}" type="${type}" maxlength="${n}" value="${esc(p[key])}"></label>`;
  const check=(key,label)=>`<label class="acct-check"><input type="checkbox" name="${key}" ${p[key]===false?"":"checked"}>${label}</label>`;
  const own=sessionRows.filter(s=>s.userId===user.id);
  return `<div class="acct-layout">
    <div><form id="profile-settings" class="panel">
      <div class="acct-identity">${accountAvatar()}<div><h2>${esc(accountName())}</h2><small>${esc(user.name)} · ${esc(user.role)}</small></div></div>
      <label>${tr("Profile photo","प्रोफ़ाइल फ़ोटो")}<input id="photo-file" type="file" accept="image/jpeg,image/png,image/webp"></label>
      <button type="button" class="text-button" id="clear-photo" ${p.photo?"":"hidden"}>${tr("Remove photo","फ़ोटो हटाएँ")}</button>
      <div class="acct-fields">
        ${field("displayName",tr("Display name","नाम"),80)}
        ${field("jobTitle",tr("Job title","पद"),80)}
        ${field("email",tr("Contact email","ईमेल"),180,"email")}
        ${field("phone",tr("Phone","फ़ोन"),32,"tel")}
      </div>
      <h3>${tr("Preferences","प्राथमिकताएँ")}</h3>
      <div class="acct-fields">
        <label>${tr("Account language","खाते की भाषा")}<select name="language">${optionList([["en","English"],["hi","हिन्दी"]],p.language)}</select></label>
        <label>${tr("Appearance","थीम")}<select name="theme">${optionList([["light",tr("Light","हल्की")],["dark",tr("Dark","गहरी")],["system",tr("Use device setting","डिवाइस के अनुसार")]],p.theme||document.documentElement?.dataset?.theme)}</select></label>
      </div>
      <h3>${tr("In-app notifications","ऐप की सूचनाएँ")}</h3>
      ${check("waterAlerts",tr("New water alerts on mobile","मोबाइल पर पानी की नई चेतावनियाँ"))}
      ${check("taskAlerts",tr("Tasks due today or overdue","आज के और लंबित कार्य"))}
      <p class="subtitle">${tr("Alerts remain available in the monitor.","चेतावनियाँ मॉनिटर में उपलब्ध रहेंगी।")}</p>
      <p role="status" id="account-result"></p><button class="primary" id="save-settings">${tr("Save changes","बदलाव सहेजें")}</button>
    </form>
    <section class="panel"><h2>${tr("Farms & permissions","फार्म और अनुमतियाँ")}</h2>
      ${accountData.farms.map(f=>`<details class="acct-access"><summary>${esc(f.name)} · ${esc(f.role)}</summary><div class="permission-tags">${f.permissions.includes("*")?tr("Full access","पूर्ण पहुँच"):f.permissions.map(key=>`<span>${esc(key.replace("."," · "))}</span>`).join("")}</div></details>`).join("")}
    </section></div>
    <div><section class="panel"><h2>${tr("Sign-in security","साइन इन सुरक्षा")}</h2>
      <button id="account-password">${tr("Change password","पासवर्ड बदलें")}</button>
      <a href="#securityCenter">${tr("Security & sessions","सुरक्षा और सत्र")} →</a></section>
      ${mfaPanel()}
      <section class="panel"><h2>${tr("Active devices","सक्रिय डिवाइस")} · ${own.length}</h2>${deviceList(own)}
      <button id="logout-all">${tr("Sign out on all devices","सभी डिवाइस से साइन आउट करें")}</button></section>
      <section class="panel"><h2>${tr("Recent sign-in activity","हाल की गतिविधि")}</h2>${activityList(accountData.history)}</section>
    </div></div>`;
}
function managementAccount(){
  if(user.role!=="admin")return "";
  const active=users.filter(u=>!u.disabled).length;
  return `<div class="acct-admin"><section class="panel">
    <div class="acct-bar"><div><h2>Team members</h2><p class="subtitle">${active} active · ${users.length-active} disabled · ${teamData.invites.length} invited</p></div>
    <div class="actions"><button id="account-create">Create user</button><button id="invite-team" class="primary">Invite member</button></div></div>
    <div class="acct-links"><a href="#users">Users & permissions</a><a href="#memberships">Assign farm roles</a><a href="#roleMatrix">Manage permissions</a><a href="#securityCenter">Security & sessions</a><a href="#securityEvents">Security audit</a></div>
    ${mfaStatus.requiredForPrivilegedActions&&!mfaStatus.sessionVerified?'<p class="form-note">Verify your authenticator in <a href="#securityCenter">Security & sessions</a> before changing team access.</p>':""}
    <input type="search" aria-label="Find team members" placeholder="Search by name, role or farm" id="team-filter">
    <ul class="acct-feed" id="team-list">${users.map(u=>`<li><div><strong>${esc(u.name)}${u.id===user.id?" · You":""}</strong>
      <small>${esc(u.role)} · ${u.disabled?"Disabled":"Active"} · ${u.role==="admin"?"All farms":esc(u.farms.map(id=>referenceName("farms",id)).join(", "))}</small></div>
      <div class="actions"><button data-acct-edit="${u.id}">Edit</button>
      ${u.id!==user.id?`<button data-acct-disable="${u.id}">${u.disabled?"Enable":"Deactivate"}</button>${!u.disabled?`<button data-acct-reset="${u.id}">Reset password</button>`:""}`:""}</div></li>`).join("")}</ul>
    <p id="team-empty" hidden>No matching users.</p></section>
    <section class="panel"><h2>Pending invitations</h2>${teamData.invites.length?`<ul class="acct-feed">${teamData.invites.map(i=>`<li><div><strong>${esc(i.name)} · ${esc(i.role)}</strong><small>${esc(i.farm)} · Expires ${esc(accountTime(i.expires*1000))}</small></div><button data-cancel-invite="${i.id}">Cancel invitation</button></li>`).join("")}</ul>`:"<p>No invitations pending.</p>"}</section>
    <div class="acct-layout"><section class="panel"><h2>Signed-in devices</h2>${deviceList(sessionRows)}</section>
    <section class="panel"><h2>Team sign-in activity</h2>${activityList(teamData.history)}</section></div></div>`;
}
function accountDialog(title,body,button,handler){
  openControlDialog(title,body,handler);
  document.querySelector("#submit-record").textContent=button;
}
function passwordFields(){
  return '<label>New password (12–128 characters)<input name="password" required type="password" minlength="12" maxlength="128" autocomplete="new-password"></label><label>Confirm password<input type="password" name="confirm" required autocomplete="new-password"></label>';
}
function passwordPair(form){
  const values=Object.fromEntries(new FormData(form));
  if(values.password!==values.confirm)throw Error("Passwords do not match.");
  return values.password;
}
function inviteDialog(){
  const roles=["viewer","operator","manager","accountant","approver","auditor"];
  accountDialog("Invite a team member",`<p>Share a private, single-use link. It expires in 48 hours.</p>
    <label>Username<input name="name" maxlength="120" autocomplete="off" required></label>
    <label>Farm<select name="farm">${optionList(farms.map(f=>[f.id,f.name]),selectedFarm)}</select></label>
    <label>Role<select name="role">${optionList(roles.map(r=>[r,r]),"viewer")}</select></label>
    <p id="grant-preview" role="status"></p>`,"Create invitation",async form=>{
      const v=Object.fromEntries(new FormData(form));
      const result=await api("/api/users/invitations","POST",{...v,farm:Number(v.farm)});
      const url=new URL(location.pathname,location.origin);
      url.hash="join="+result.token;
      document.querySelector("#submit-record").hidden=true;
      document.querySelector("#fields").innerHTML='<p>Share this link privately with the invited person. It is shown only once.</p><label>Invitation link<input readonly id="invite-url"></label><button id="copy-invite" type="button">Copy link</button>';
      const input=document.querySelector("#invite-url");
      input.value=url.href;
      document.querySelector("#copy-invite").onclick=async e=>{
        input.select();
        try{await navigator.clipboard.writeText(input.value);e.target.textContent="Copied"}catch{toast("Select and copy the link.")}
      };
      formMode="view";
      document.querySelector("#record-dialog").addEventListener("close",()=>{
        input.value="";
        if(user?.role==="admin")refresh({silent:true});
      },{once:true});
      return {keepOpen:true};
    });
  const fields=document.querySelector("#fields");
  const farm=fields.querySelector('[name="farm"]');
  const role=fields.querySelector('[name="role"]');
  const preview=()=>{
    fields.querySelector("#grant-preview").textContent=
      `This invitation grants the ${role.value} role at ${farm.selectedOptions[0].textContent} only.`;
  };
  farm.onchange=role.onchange=preview;
  preview();
}
function acceptInvite(){
  const token=location.hash.slice(6);
  history.replaceState(null,"",location.pathname);
  document.querySelector("#app").innerHTML=`<main class="accept-invite"><section class="panel"><h1>Join Fisheries360</h1><p>Set your password to accept your farm invitation.</p><form id="accept-invite">${passwordFields()}<p role="alert"></p><button class="primary">Accept invitation</button></form><a href="${esc(location.pathname)}">Return to sign in</a></section></main>`;
  document.querySelector("#accept-invite").onsubmit=async e=>{
    e.preventDefault();
    const form=e.currentTarget,submit=form.querySelector("button");
    submit.disabled=true;
    try{
      const result=await api("/api/join","POST",{token,password:passwordPair(form)},null);
      form.innerHTML=`<p role="status">Account created. Sign in as <strong>${esc(result.name)}</strong>. If another account is open, sign out first.</p>`;
    }catch(error){form.querySelector("[role=alert]").textContent=error.message;submit.disabled=false}
  };
}
async function compactPhoto(file){
  if(!["image/jpeg","image/png","image/webp"].includes(file.type)||file.size>5*1024*1024)throw Error("Select a JPEG, PNG or WebP under 5 MB.");
  const image=await createImageBitmap(file);
  const side=Math.min(image.width,image.height);
  const canvas=document.createElement("canvas");
  canvas.width=canvas.height=192;
  canvas.getContext("2d").drawImage(image,(image.width-side)/2,(image.height-side)/2,side,side,0,0,192,192);
  image.close();
  return canvas.toDataURL("image/jpeg",0.82);
}
function bindProfile(form){
  let photo=accountData.profile.photo||"";
  const status=form.querySelector("#account-result"),save=form.querySelector("#save-settings");
  const clear=form.querySelector("#clear-photo"),picker=form.querySelector("#photo-file");
  const preview=()=>{
    form.querySelector(".acct-avatar").innerHTML=photo?`<img alt="" src="${esc(photo)}">`:esc(accountName().slice(0,2).toUpperCase());
    clear.hidden=!photo;
  };
  clear.onclick=()=>{photo="";picker.value="";preview()};
  picker.onchange=async()=>{
    if(!picker.files.length)return;
    save.disabled=picker.disabled=clear.disabled=true;
    try{photo=await compactPhoto(picker.files[0]);preview();status.textContent=""}
    catch(error){status.textContent=error.message;picker.value=""}
    finally{save.disabled=picker.disabled=clear.disabled=false}
  };
  form.onsubmit=async e=>{
    e.preventDefault();
    save.disabled=true;
    const values=Object.fromEntries(new FormData(form));
    for(const key of ["waterAlerts","taskAlerts"])values[key]=form.elements[key].checked;
    try{
      const profile=await api("/api/account","POST",{...values,photo});
      if(!form.isConnected)return;
      accountData.profile=profile;
      applyAppearance();render();toast(accountText("Account updated.","खाता अपडेट किया गया।"));
    }catch(error){status.textContent=error.message}
    finally{save.disabled=false}
  };
}
function bindAccounts(k){
  const byId=id=>document.querySelector("#"+id);
  const on=(id,cb)=>byId(id)?.addEventListener("click",cb);
  on("menu-exit",()=>byId("logout").click());
  const profile=byId("profile-settings");
  if(k==="myAccount"&&profile)bindProfile(profile);
  on("account-password",()=>accountDialog("Change password",'<p>Changing your password signs you out on all devices.</p><label>Current password<input name="currentPassword" type="password" autocomplete="current-password" required></label>'+passwordFields(),"Change and sign out",async form=>{
    await api("/api/account/password","POST",{currentPassword:form.elements.currentPassword.value,password:passwordPair(form)});
    authScreen(false,"Password changed. Sign in again.");
    return {keepOpen:true};
  }));
  on("logout-all",()=>accountDialog("Sign out everywhere?","<p>All sessions will end, including this one.</p>","Sign out everywhere",async()=>{
    await api("/api/account/logout-all","POST",{});
    authScreen(false,"All sessions have ended.");return {keepOpen:true};
  }));
  if(k!=="accountManagement"||user.role!=="admin")return;
  on("account-create",()=>openForm("users"));
  on("invite-team",inviteDialog);
  const filter=byId("team-filter");
  if(filter)filter.oninput=()=>{
    const rows=[...document.querySelectorAll("#team-list li")];
    rows.forEach(li=>li.hidden=!li.textContent.toLowerCase().includes(filter.value.trim().toLowerCase()));
    byId("team-empty").hidden=rows.some(li=>!li.hidden);
  };
  document.querySelectorAll("[data-acct-edit]").forEach(b=>b.onclick=()=>openForm("users",Number(b.dataset.acctEdit)));
  document.querySelectorAll("[data-acct-disable]").forEach(b=>b.onclick=()=>{
    const u=users.find(v=>v.id===Number(b.dataset.acctDisable));
    accountDialog(b.textContent+" account",`<p>${esc(b.textContent)} ${esc(u.name)}? All existing sessions will end.</p>`,b.textContent,async()=>{
      await api("/api/users/"+u.id,"PATCH",{disabled:!u.disabled});
      users=await api("/api/users");return "Access updated.";
    });
  });
  document.querySelectorAll("[data-acct-reset]").forEach(b=>b.onclick=()=>{
    const u=users.find(v=>v.id===Number(b.dataset.acctReset));
    accountDialog("Reset password",`<p>Reset the password for ${esc(u.name)} and end all their sessions. MFA stays unchanged.</p>`+passwordFields(),"Reset password",async form=>{
      await api("/api/users/"+u.id,"PATCH",{resetPassword:passwordPair(form)});
      return "Password reset. All sessions ended.";
    });
  });
  document.querySelectorAll("[data-cancel-invite]").forEach(b=>b.onclick=()=>accountDialog("Cancel invitation","<p>This link will stop working immediately.</p>","Cancel invitation",async()=>{
    await api("/api/users/invitations","POST",{cancel:Number(b.dataset.cancelInvite)});
    return "Invitation cancelled.";
  }));
}
if(typeof document.addEventListener==="function"){
  document.addEventListener("click",e=>{
    const menu=document.querySelector(".acct-menu[open]");
    if(menu&&(!menu.contains(e.target)||e.target.closest("a,button")))menu.open=false;
  });
  document.addEventListener("keydown",e=>{
    if(e.key==="Escape"){
      const menu=document.querySelector(".acct-menu[open]");
      if(menu){menu.open=false;menu.querySelector("summary").focus()}
    }
  });
}
