//! OIDC authorization code + PKCE. Local grants come only from explicit subject links.
use crate::*;
use axum::extract::Query;
use openidconnect::{core::{CoreClient,CoreProviderMetadata,CoreAuthenticationFlow},ClientId,ClientSecret,IssuerUrl,RedirectUrl,PkceCodeChallenge,PkceCodeVerifier,CsrfToken,Nonce,AuthorizationCode,TokenResponse,OAuth2TokenResponse,AccessTokenHash};
use std::collections::HashMap;
struct Config{issuer:String,client:String,secret:Option<String>,redirect:String}
impl Config{
 fn load()->ApiResult<Self>{let issuer=std::env::var("FISHERIES_OIDC_ISSUER").map_err(|_|invalid("SSO is not configured."))?;let client=std::env::var("FISHERIES_OIDC_CLIENT_ID").map_err(|_|invalid("SSO client ID is missing."))?;let redirect=std::env::var("FISHERIES_OIDC_REDIRECT_URI").unwrap_or_else(|_|"http://127.0.0.1:3600/api/sso/callback".into());
 let uri=reqwest::Url::parse(&issuer).map_err(|_|invalid("Invalid SSO issuer."))?;if uri.scheme()!="https"||!uri.username().is_empty()||uri.password().is_some()||uri.query().is_some()||uri.fragment().is_some(){return Err(invalid("Use an HTTPS SSO issuer without credentials, query or fragment."))}
 let callback=reqwest::Url::parse(&redirect).map_err(|_|invalid("Invalid callback URL."))?;if callback.path()!="/api/sso/callback"||!matches!(callback.host_str(),Some("127.0.0.1"|"localhost"))||callback.port_or_known_default()!=Some(3600)||callback.scheme()!="http"{return Err(invalid("The local SSO callback must be http://127.0.0.1:3600/api/sso/callback or localhost equivalent."))}
 if client.trim().is_empty(){return Err(invalid("SSO client ID is missing."))}Ok(Self{issuer,client,secret:std::env::var("FISHERIES_OIDC_CLIENT_SECRET").ok(),redirect})}
 fn fingerprint(&self)->String{auth::digest(&format!("{}|{}|{}",self.issuer,self.client,self.redirect))}
}
pub fn schema(c:&Connection)->ApiResult<()>{c.execute_batch("CREATE TABLE IF NOT EXISTS sso_links(issuer TEXT NOT NULL,subject TEXT NOT NULL,user_id INTEGER NOT NULL REFERENCES users(id),PRIMARY KEY(issuer,subject),UNIQUE(issuer,user_id));CREATE TABLE IF NOT EXISTS sso_pending(state_hash TEXT PRIMARY KEY,binding_hash TEXT NOT NULL,nonce TEXT NOT NULL,verifier TEXT NOT NULL,config_hash TEXT NOT NULL,expires INTEGER NOT NULL);").map_err(internal)}
pub async fn status()->Json<Value>{Json(json!({"enabled":Config::load().is_ok()}))}
fn http()->ApiResult<reqwest::Client>{reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(15)).https_only(true).build().map_err(internal)}
fn provider_error(_:impl std::fmt::Display)->ApiError{invalid("SSO provider verification failed. Check provider configuration and retry sign-in.")}
fn cookie(h:&HeaderMap,name:&str)->String{h.get(header::COOKIE).and_then(|v|v.to_str().ok()).unwrap_or("").split(';').filter_map(|s|s.trim().split_once('=')).find(|(k,_)|*k==name).map(|(_,v)|v.to_string()).unwrap_or_default()}
pub async fn start(State(state):State<AppState>,h:HeaderMap)->ApiResult<Response>{
 local_request(&h)?;let cfg=Config::load()?;let client_http=http()?;let metadata=CoreProviderMetadata::discover_async(IssuerUrl::new(cfg.issuer.clone()).map_err(provider_error)?,&client_http).await.map_err(provider_error)?;
 let client=CoreClient::from_provider_metadata(metadata,ClientId::new(cfg.client.clone()),cfg.secret.clone().map(ClientSecret::new)).set_redirect_uri(RedirectUrl::new(cfg.redirect.clone()).map_err(provider_error)?);
 let (challenge,verifier)=PkceCodeChallenge::new_random_sha256();let (url,csrf,nonce)=client.authorize_url(CoreAuthenticationFlow::AuthorizationCode,CsrfToken::new_random,Nonce::new_random).set_pkce_challenge(challenge).url();
 if url.scheme()!="https"{return Err(invalid("SSO authorization endpoint must use HTTPS."))}
 let binding=uuid::Uuid::new_v4().to_string();let binding_hash=auth::digest(&binding);let state_hash=auth::digest(csrf.secret());let nonce=nonce.secret().clone();let verifier=verifier.secret().clone();let fingerprint=cfg.fingerprint();
 database(state,move|c|{let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;tx.execute("DELETE FROM sso_pending WHERE expires<=?1",[auth::epoch()]).map_err(internal)?;let count:i64=tx.query_row("SELECT COUNT(*) FROM sso_pending",[],|r|r.get(0)).map_err(internal)?;if count>=1000{return Err(ApiError(StatusCode::TOO_MANY_REQUESTS,"Too many pending sign-ins. Retry shortly.".into()))}tx.execute("INSERT INTO sso_pending VALUES(?1,?2,?3,?4,?5,?6)",params![state_hash,binding_hash,nonce,verifier,fingerprint,auth::epoch()+300]).map_err(internal)?;tx.commit().map_err(internal)?;Ok(())}).await?;
 Ok(([(header::SET_COOKIE,format!("f360_sso={binding}; HttpOnly; SameSite=Lax; Path=/api/sso; Max-Age=300"))],Json(json!({"url":url.as_str()}))).into_response())
}
pub async fn callback(State(state):State<AppState>,h:HeaderMap,Query(q):Query<HashMap<String,String>>)->ApiResult<Response>{
 local_request(&h)?;let cfg=Config::load()?;let code=q.get("code").filter(|s|s.len()<=8192).ok_or_else(||invalid("SSO sign-in was cancelled or did not return an authorization code."))?.clone();let csrf=q.get("state").filter(|s|s.len()<=512).ok_or_else(||invalid("SSO state is missing."))?;let hash=auth::digest(csrf);let binding=auth::digest(&cookie(&h,"f360_sso"));let fp=cfg.fingerprint();
 let (nonce,verifier)=database(state.clone(),move|c|{consume_pending(c,&hash,&binding,&fp)}).await?;
 let client_http=http()?;let metadata=CoreProviderMetadata::discover_async(IssuerUrl::new(cfg.issuer.clone()).map_err(provider_error)?,&client_http).await.map_err(provider_error)?;let client=CoreClient::from_provider_metadata(metadata,ClientId::new(cfg.client.clone()),cfg.secret.clone().map(ClientSecret::new)).set_redirect_uri(RedirectUrl::new(cfg.redirect.clone()).map_err(provider_error)?);
 let token=client.exchange_code(AuthorizationCode::new(code)).map_err(provider_error)?.set_pkce_verifier(PkceCodeVerifier::new(verifier)).request_async(&client_http).await.map_err(provider_error)?;
 let id=token.id_token().ok_or_else(||invalid("Provider did not return an ID token."))?;let validator=client.id_token_verifier();let claims=id.claims(&validator,&Nonce::new(nonce)).map_err(provider_error)?;
 if let Some(expected)=claims.access_token_hash(){let actual=AccessTokenHash::from_token(token.access_token(),id.signing_alg().map_err(provider_error)?,id.signing_key(&validator).map_err(provider_error)?).map_err(provider_error)?;if actual!=*expected{return Err(invalid("Invalid SSO access token binding."))}}
 let subject=claims.subject().as_str().to_string();let issuer=cfg.issuer;
 let session=database(state,move|c|{issue_session(c,&issuer,&subject)}).await?;
 let mut response=axum::response::Redirect::to("/").into_response();response.headers_mut().append(header::SET_COOKIE,auth::cookie(&session).parse().map_err(internal)?);response.headers_mut().append(header::SET_COOKIE,"f360_sso=; HttpOnly; SameSite=Lax; Path=/api/sso; Max-Age=0".parse().unwrap());response.headers_mut().insert(header::CACHE_CONTROL,"no-store".parse().unwrap());Ok(response)
}
pub async fn link(State(state):State<AppState>,h:HeaderMap,Json(v):Json<Value>)->ApiResult<Json<Value>>{
 local_request(&h)?;let cfg=Config::load()?;database(state,move|c|{let u=auth::user(c,&h)?;if u.role!="admin"{return Err(ApiError(StatusCode::FORBIDDEN,"Administrator access required.".into()))}let subject=v["subject"].as_str().filter(|s|!s.trim().is_empty()&&s.len()<=512).ok_or_else(||invalid("Enter the exact provider subject identifier."))?;let uid=v["userId"].as_i64().ok_or_else(||invalid("Choose an existing account."))?;
 let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let active:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM users WHERE id=?1 AND disabled=0)",[uid],|r|r.get(0)).map_err(internal)?;if !active{return Err(invalid("Active account not found."))}let old:Option<i64>=tx.query_row("SELECT user_id FROM sso_links WHERE issuer=?1 AND subject=?2",params![cfg.issuer,subject],|r|r.get(0)).optional().map_err(internal)?;
 if v["remove"]==true{if old!=Some(uid){return Err(invalid("Identity link does not match this account."))}tx.execute("DELETE FROM sso_links WHERE issuer=?1 AND subject=?2",params![cfg.issuer,subject]).map_err(internal)?;}else{if old.is_some_and(|id|id!=uid){return Err(invalid("Remove the previous identity link explicitly before reassignment."))}tx.execute("INSERT INTO sso_links(issuer,subject,user_id)VALUES(?1,?2,?3)ON CONFLICT(issuer,subject)DO NOTHING",params![cfg.issuer,subject,uid]).map_err(|_|invalid("This account already has a subject for this issuer. Remove its old link first."))?;}
 tx.execute("DELETE FROM sessions WHERE user_id=?1",[uid]).map_err(internal)?;enterprise::event(&tx,&u,None,"sso.link",&uid.to_string(),json!({"issuer":cfg.issuer,"subject":subject,"removed":v["remove"]==true}))?;tx.commit().map_err(internal)?;Ok(Json(json!({"ok":true}))) }).await
}

fn consume_pending(c:&mut Connection,hash:&str,binding:&str,fp:&str)->ApiResult<(String,String)>{let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let pending:Option<(String,String)>=tx.query_row("DELETE FROM sso_pending WHERE state_hash=?1 AND binding_hash=?2 AND config_hash=?3 AND expires>?4 RETURNING nonce,verifier",params![hash,binding,fp,auth::epoch()],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;tx.commit().map_err(internal)?;pending.ok_or_else(||invalid("SSO sign-in expired, was replayed or belongs to another browser. Start again."))}

fn issue_session(c:&mut Connection,issuer:&str,subject:&str)->ApiResult<String>{let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(internal)?;let linked:Option<(i64,String,String,String)>=tx.query_row("SELECT u.id,u.name,u.role,u.farms FROM sso_links l JOIN users u ON u.id=l.user_id WHERE l.issuer=?1 AND l.subject=?2 AND u.disabled=0",params![issuer,subject],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(internal)?;let(uid,name,role,farms)=linked.ok_or_else(||ApiError(StatusCode::FORBIDDEN,"This provider identity is not provisioned. Ask your administrator to link its issuer and subject to an existing account.".into()))?;
 let user=auth::User{id:uid,name,role,farms:serde_json::from_str(&farms).map_err(internal)?};let session=uuid::Uuid::new_v4().to_string();tx.execute("DELETE FROM sessions WHERE expires<=?1",[auth::epoch()]).map_err(internal)?;tx.execute("INSERT INTO sessions(token_hash,user_id,expires,mfa_verified)VALUES(?1,?2,?3,0)",params![auth::digest(&session),uid,auth::epoch()+28800]).map_err(internal)?;enterprise::event(&tx,&user,None,"sso.login",&uid.to_string(),json!({"issuer":issuer}))?;tx.commit().map_err(internal)?;Ok(session)}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn sso_pending_is_browser_bound_expiring_and_consumed_once(){
  let db=server_tests::TestDb::new();let mut c=connection(&db.path).unwrap();let now=auth::epoch();c.execute("INSERT INTO sso_pending VALUES('state','browser','nonce','verifier','config',?1)",[now+60]).unwrap();
  assert!(consume_pending(&mut c,"state","wrong-browser","config").is_err());assert!(consume_pending(&mut c,"state","browser","changed-config").is_err());assert_eq!(consume_pending(&mut c,"state","browser","config").unwrap(),("nonce".into(),"verifier".into()));assert!(consume_pending(&mut c,"state","browser","config").is_err());
  c.execute("INSERT INTO sso_pending VALUES('expired','browser','nonce','verifier','config',?1)",[now-1]).unwrap();assert!(consume_pending(&mut c,"expired","browser","config").is_err());
 }
 #[tokio::test]
 async fn sso_only_provisioned_subject_can_start_a_non_elevated_session(){
  let db=server_tests::TestDb::new();let h=server_tests::admin(&db).await;let mut c=connection(&db.path).unwrap();let u=auth::user(&c,&h).unwrap();let issuer="https://provider.example";
  assert!(issue_session(&mut c,issuer,"unprovisioned-subject").is_err());c.execute("INSERT INTO sso_links VALUES(?1,'exact-subject',?2)",params![issuer,u.id]).unwrap();assert!(issue_session(&mut c,"https://other.example","exact-subject").is_err());let session=issue_session(&mut c,issuer,"exact-subject").unwrap();let elevated:bool=c.query_row("SELECT mfa_verified FROM sessions WHERE token_hash=?1",[auth::digest(&session)],|r|r.get(0)).unwrap();assert!(!elevated);
  c.execute("UPDATE users SET disabled=1 WHERE id=?1",[u.id]).unwrap();assert!(issue_session(&mut c,issuer,"exact-subject").is_err());
 }
}
