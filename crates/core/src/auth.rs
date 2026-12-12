//! Microsoft sign-in: Microsoft, then Xbox Live, then XSTS, then Minecraft.
//! It needs this launcher's own Azure client id (Settings). Until Mojang approves the app, the last step answers 403.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::Mutex, time::{SystemTime, UNIX_EPOCH}};

const MS: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin offline_access";
const MC: &str = "https://api.minecraftservices.com";

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A signed-in account, with tokens. Never sent to the UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    /// Minecraft profile id, no dashes.
    pub id: String,
    pub name: String,
    pub ms_refresh: String,
    pub mc_token: String,
    /// Seconds since 1970 when `mc_token` stops working.
    pub mc_expires: u64,
}

/// What the UI may see.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AccountInfo {
    pub id: String,
    pub name: String,
    pub active: bool,
    /// Microsoft turned down the saved sign-in, so this account must sign in again.
    pub needs_signin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCode {
    pub user_code: String,
    pub device_code: String,
    pub verification_uri: String,
    pub interval: u64,
    pub expires_in: u64,
}

pub enum Poll {
    Pending,
    Done(Account),
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    active: Option<String>,
    accounts: Vec<Account>,
}

/// accounts.json in the data folder.
pub struct Store {
    path: PathBuf,
    data: Mutex<Data>,
    /// Accounts whose saved sign-in was refused. Kept in memory only, and re-checked each time the app looks.
    stale: Mutex<std::collections::HashSet<String>>,
}

impl Store {
    pub fn open(path: PathBuf) -> Self {
        let data = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { path, data: Mutex::new(data), stale: Mutex::default() }
    }

    fn save(&self, d: &Data) -> Result<()> {
        fs::write(&self.path, serde_json::to_vec_pretty(d)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<AccountInfo> {
        let d = self.data.lock().unwrap();
        let stale = self.stale.lock().unwrap();
        d.accounts.iter().map(|a| AccountInfo { id: a.id.clone(), name: a.name.clone(), active: d.active.as_deref() == Some(&a.id), needs_signin: stale.contains(&a.id) }).collect()
    }

    pub fn mark_stale(&self, id: &str, stale: bool) {
        let mut s = self.stale.lock().unwrap();
        if stale { s.insert(id.to_owned()); } else { s.remove(id); }
    }

    /// Add or replace an account, and make it the active one.
    pub fn put(&self, a: Account) -> Result<()> {
        self.mark_stale(&a.id, false);
        let mut d = self.data.lock().unwrap();
        d.active = Some(a.id.clone());
        d.accounts.retain(|x| x.id != a.id);
        d.accounts.push(a);
        self.save(&d)
    }

    /// Save new tokens for an account without changing which one is active.
    pub fn update(&self, a: Account) -> Result<()> {
        let mut d = self.data.lock().unwrap();
        match d.accounts.iter_mut().find(|x| x.id == a.id) {
            Some(slot) => *slot = a,
            None => d.accounts.push(a),
        }
        self.save(&d)
    }

    pub fn get(&self, id: Option<&str>) -> Result<Account> {
        let d = self.data.lock().unwrap();
        let want = id.or(d.active.as_deref());
        d.accounts.iter().find(|a| Some(a.id.as_str()) == want).or(d.accounts.first()).cloned().ok_or_else(|| Error::Other("Sign in first.".into()))
    }

    pub fn set_active(&self, id: &str) -> Result<()> {
        let mut d = self.data.lock().unwrap();
        if !d.accounts.iter().any(|a| a.id == id) {
            return Err(Error::Other("No such account".into()));
        }
        d.active = Some(id.into());
        self.save(&d)
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let mut d = self.data.lock().unwrap();
        d.accounts.retain(|a| a.id != id);
        if d.active.as_deref() == Some(id) {
            d.active = d.accounts.first().map(|a| a.id.clone());
        }
        self.save(&d)
    }
}

fn need_id(client_id: &str) -> Result<()> {
    if client_id.trim().is_empty() {
        return Err(Error::Other("Sign-in needs this launcher's Microsoft app ID. Add it in Settings, Launcher. It comes from your Azure app registration.".into()));
    }
    Ok(())
}

/// Step 1: ask Microsoft for a code the person types in at microsoft.com/link.
pub async fn device_code(http: &reqwest::Client, client_id: &str) -> Result<DeviceCode> {
    need_id(client_id)?;
    let res = http.post(format!("{MS}/devicecode")).form(&[("client_id", client_id), ("scope", SCOPE)]).send().await?;
    let v: Value = res.json().await?;
    serde_json::from_value(v.clone()).map_err(|_| Error::Other(ms_error(&v)))
}

fn ms_error(v: &Value) -> String {
    v["error_description"].as_str().or(v["error"].as_str()).map(|s| s.lines().next().unwrap_or(s).to_owned()).unwrap_or_else(|| "Microsoft sign-in failed".into())
}

/// Step 2: call every few seconds until the person has approved the code.
pub async fn poll(http: &reqwest::Client, client_id: &str, device_code: &str) -> Result<Poll> {
    need_id(client_id)?;
    let v: Value = http
        .post(format!("{MS}/token"))
        .form(&[("client_id", client_id), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("device_code", device_code)])
        .send()
        .await?
        .json()
        .await?;
    match v["error"].as_str() {
        Some("authorization_pending") | Some("slow_down") => Ok(Poll::Pending),
        Some("expired_token") => Err(Error::Other("That code expired. Start sign-in again.".into())),
        Some(_) => Err(Error::Other(ms_error(&v))),
        None => Ok(Poll::Done(finish(http, &v).await?)),
    }
}

/// Use the saved refresh token to get a new Minecraft token, but only when the old one is about to stop working.
pub async fn refresh(http: &reqwest::Client, client_id: &str, a: &Account) -> Result<Account> {
    if a.mc_expires > now() + 120 {
        return Ok(a.clone());
    }
    need_id(client_id)?;
    let v: Value = http
        .post(format!("{MS}/token"))
        .form(&[("client_id", client_id), ("grant_type", "refresh_token"), ("refresh_token", &a.ms_refresh), ("scope", SCOPE)])
        .send()
        .await?
        .json()
        .await?;
    if v["error"].is_string() {
        return Err(Error::Other(format!("Please sign in again. {}", ms_error(&v))));
    }
    finish(http, &v).await
}

async fn finish(http: &reqwest::Client, token: &Value) -> Result<Account> {
    let access = token["access_token"].as_str().ok_or_else(|| Error::Other("Microsoft sent no token".into()))?;
    let refresh = token["refresh_token"].as_str().unwrap_or_default().to_owned();
    let (mc_token, expires, id, name) = minecraft_login(http, access).await?;
    Ok(Account { id, name, ms_refresh: refresh, mc_token, mc_expires: now() + expires })
}

/// Xbox Live, XSTS, then Minecraft. Returns (token, seconds valid, profile id, name).
async fn minecraft_login(http: &reqwest::Client, ms_access: &str) -> Result<(String, u64, String, String)> {
    let xbl: Value = http
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&json!({"Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}")}, "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let xbl_token = xbl["Token"].as_str().ok_or_else(|| Error::Other("Xbox Live sent no token".into()))?;

    let res = http
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&json!({"Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl_token]}, "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"}))
        .send()
        .await?;
    let xsts: Value = res.json().await?;
    if let Some(code) = xsts["XErr"].as_u64() {
        return Err(Error::Other(xsts_message(code).into()));
    }
    let xsts_token = xsts["Token"].as_str().ok_or_else(|| Error::Other("Xbox sent no token".into()))?;
    let uhs = xsts["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or_else(|| Error::Other("Xbox sent no user hash".into()))?;

    let res = http.post(format!("{MC}/authentication/login_with_xbox")).json(&json!({"identityToken": format!("XBL3.0 x={uhs};{xsts_token}")})).send().await?;
    if res.status() == 403 {
        return Err(Error::Other("Mojang has not approved this app yet (403). Sign-in will work once the approval comes through.".into()));
    }
    let login: Value = res.error_for_status()?.json().await?;
    let token = login["access_token"].as_str().ok_or_else(|| Error::Other("Minecraft sent no token".into()))?.to_owned();
    let expires = login["expires_in"].as_u64().unwrap_or(86400);

    let res = http.get(format!("{MC}/minecraft/profile")).bearer_auth(&token).send().await?;
    if res.status() == 404 {
        return Err(Error::Other("This Microsoft account does not own Minecraft: Java Edition.".into()));
    }
    let p: Value = res.error_for_status()?.json().await?;
    let (id, name) = (p["id"].as_str(), p["name"].as_str());
    match (id, name) {
        (Some(i), Some(n)) => Ok((token, expires, i.to_owned(), n.to_owned())),
        _ => Err(Error::Other("Minecraft sent no profile".into())),
    }
}

/// Xbox's error numbers, in plain words.
pub fn xsts_message(code: u64) -> &'static str {
    match code {
        2148916233 => "This Microsoft account has no Xbox account. Sign in at xbox.com once to create one, then try again.",
        2148916235 => "Xbox Live is not available in this country.",
        2148916236 | 2148916237 => "This account needs adult verification on the Xbox website.",
        2148916238 => "This is a child account. An adult must add it to a Microsoft family before it can sign in.",
        _ => "Xbox Live refused the sign-in.",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Skin {
    pub id: String,
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub variant: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Cape {
    pub id: String,
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub alias: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<Skin>,
    #[serde(default)]
    pub capes: Vec<Cape>,
}

/// Only Mojang's texture host is ever fetched. Profile links come back as plain http, so this makes them https.
pub fn texture_url(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"))?;
    let host = rest.split('/').next()?;
    (host == "textures.minecraft.net" && rest.len() > host.len() + 1).then(|| format!("https://{rest}"))
}

/// A skin or cape picture as a data URL, so the 3D viewer never depends on a web address loading in the window.
pub async fn texture_data(http: &reqwest::Client, url: &str) -> Result<String> {
    use base64::Engine;
    let url = texture_url(url).ok_or_else(|| Error::Other("That is not a Minecraft skin or cape address.".into()))?;
    let bytes = http.get(url).send().await?.error_for_status()?.bytes().await?;
    if bytes.len() > 300_000 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(Error::Other("That skin or cape picture is not a small PNG.".into()));
    }
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

pub async fn profile(http: &reqwest::Client, token: &str) -> Result<Profile> {
    Ok(http.get(format!("{MC}/minecraft/profile")).bearer_auth(token).send().await?.error_for_status()?.json().await?)
}

/// Upload a skin PNG. `variant` is "classic" or "slim".
pub async fn upload_skin(http: &reqwest::Client, token: &str, png: Vec<u8>, variant: &str) -> Result<()> {
    if png.len() < 8 || &png[1..4] != b"PNG" {
        return Err(Error::Other("That is not a PNG image.".into()));
    }
    let part = reqwest::multipart::Part::bytes(png).file_name("skin.png").mime_str("image/png")?;
    let form = reqwest::multipart::Form::new().text("variant", variant.to_owned()).part("file", part);
    http.post(format!("{MC}/minecraft/profile/skins")).bearer_auth(token).multipart(form).send().await?.error_for_status()?;
    Ok(())
}

/// Wear a cape, or take it off with `None`.
pub async fn set_cape(http: &reqwest::Client, token: &str, cape: Option<&str>) -> Result<()> {
    let url = format!("{MC}/minecraft/profile/capes/active");
    let req = match cape {
        Some(id) => http.put(url).json(&json!({"capeId": id})),
        None => http.delete(url),
    };
    req.bearer_auth(token).send().await?.error_for_status()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acct(id: &str) -> Account {
        Account { id: id.into(), name: format!("name-{id}"), ms_refresh: "r".into(), mc_token: "SECRET".into(), mc_expires: 1 }
    }

    #[test]
    fn a_refused_sign_in_is_flagged_until_the_next_sign_in() {
        let dir = std::env::temp_dir().join(format!("berger-stale-{}", now()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Store::open(dir.join("accounts.json"));
        s.put(acct("a")).unwrap();
        assert!(!s.list()[0].needs_signin);
        s.mark_stale("a", true);
        assert!(s.list()[0].needs_signin);
        s.put(acct("a")).unwrap();
        assert!(!s.list()[0].needs_signin);
    }

    #[test]
    fn store_keeps_tokens_private_and_tracks_active() {
        let dir = std::env::temp_dir().join(format!("berger-auth-{}", now()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Store::open(dir.join("accounts.json"));
        s.put(acct("a")).unwrap();
        s.put(acct("b")).unwrap();
        let list = s.list();
        assert_eq!(list.len(), 2);
        assert!(list.iter().find(|x| x.id == "b").unwrap().active);
        assert!(!serde_json::to_string(&list).unwrap().contains("SECRET"));
        s.set_active("a").unwrap();
        assert_eq!(s.get(None).unwrap().id, "a");
        s.remove("a").unwrap();
        assert_eq!(s.get(None).unwrap().id, "b");
        // It survives a restart.
        assert_eq!(Store::open(dir.join("accounts.json")).list().len(), 1);
    }

    #[test]
    fn no_account_asks_to_sign_in() {
        let s = Store::open(std::env::temp_dir().join("berger-none-accounts.json"));
        assert!(s.get(None).is_err() || !s.list().is_empty());
    }

    #[test]
    fn xbox_errors_are_plain() {
        assert!(xsts_message(2148916233).contains("no Xbox account"));
        assert!(xsts_message(2148916238).contains("child"));
        assert!(xsts_message(1).contains("refused"));
    }

    #[test]
    fn microsoft_errors_use_the_first_line() {
        let v = json!({"error": "invalid_client", "error_description": "AADSTS700016: App not found.\r\nTrace ID: x"});
        assert!(ms_error(&v).starts_with("AADSTS700016"));
        assert!(!ms_error(&v).contains("Trace"));
    }

    #[tokio::test]
    async fn sign_in_needs_a_client_id() {
        let http = reqwest::Client::new();
        assert!(device_code(&http, "  ").await.unwrap_err().to_string().contains("app ID"));
    }

    #[test]
    fn fresh_token_is_not_refreshed() {
        let mut a = acct("a");
        a.mc_expires = now() + 3600;
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        // No client id and no network: it must return before asking for either.
        assert_eq!(rt.block_on(refresh(&reqwest::Client::new(), "", &a)).unwrap(), a);
    }

    #[test]
    fn texture_urls_are_https_and_only_mojang() {
        assert_eq!(texture_url("http://textures.minecraft.net/texture/abc").as_deref(), Some("https://textures.minecraft.net/texture/abc"));
        assert_eq!(texture_url("https://textures.minecraft.net/texture/abc").as_deref(), Some("https://textures.minecraft.net/texture/abc"));
        assert!(texture_url("https://evil.example/texture/abc").is_none());
        assert!(texture_url("https://textures.minecraft.net.evil.example/x").is_none());
        assert!(texture_url("https://textures.minecraft.net/").is_none());
        assert!(texture_url("file:///etc/passwd").is_none());
    }

    #[test]
    fn profile_parses_skins_and_capes() {
        let p: Profile = serde_json::from_value(json!({"id":"1","name":"N","skins":[{"id":"s","state":"ACTIVE","url":"u","variant":"CLASSIC"}],"capes":[{"id":"c","state":"INACTIVE","url":"u","alias":"Migrator"}]})).unwrap();
        assert_eq!(p.skins[0].variant, "CLASSIC");
        assert_eq!(p.capes[0].alias, "Migrator");
    }
}
