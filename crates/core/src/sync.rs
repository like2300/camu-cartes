//! Synchronisation par Supabase, chiffrée de bout en bout.
//!
//! Chaque espace a un secret de 32 octets, connu des seuls appareils reliés.
//! On en dérive l'identifiant, le jeton d'accès et les clés. Le serveur ne
//! stocke que des blocs chiffrés (XChaCha20-Poly1305) et des clés opaques.
use crate::{lock, store::RawDoc, util::*, Res, Shared};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use std::time::Duration;

/// Adresse et clé publiable : faites pour être dans l'app. Les tables sont
/// fermées ; seules les fonctions camu_* sont ouvertes, et elles exigent le jeton.
const URL: &str = "https://zzzarppyislhghpxbcsi.supabase.co/rest/v1/rpc/";
const KEY: &str = "sb_publishable_W5gXAmsweJ2RpuAZY6x9ow_atuD3pLD";

pub trait Server {
    fn rpc(&self, f: &str, body: Value) -> Res<Value>;
}

pub struct Supabase;
impl Server for Supabase {
    fn rpc(&self, f: &str, body: Value) -> Res<Value> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(40)))
            .http_status_as_error(false)
            .build()
            .into();
        let mut r = agent
            .post(format!("{URL}{f}"))
            .header("apikey", KEY)
            .send_json(&body)
            .map_err(|_| "Pas de connexion au serveur. Vérifiez Internet.".to_string())?;
        let ok = r.status().is_success();
        let text = r.body_mut().with_config().limit(64 << 20).read_to_string().map_err(|_| "Réponse du serveur interrompue.".to_string())?;
        if ok {
            return if text.is_empty() { Ok(Value::Null) } else { serde_json::from_str(&text).map_err(|_| "Réponse du serveur illisible.".into()) };
        }
        Err(if text.contains("camu_denied") {
            "Cet espace n'existe plus ou l'accès est refusé.".into()
        } else if text.contains("camu_too_many_spaces") {
            "Trop d'espaces créés aujourd'hui. Réessayez demain.".into()
        } else if text.contains("camu_space_full") {
            "L'espace de synchronisation est plein.".into()
        } else {
            format!("Le serveur a répondu une erreur ({}).", r.status().as_u16())
        })
    }
}

struct Keys {
    space: String,
    auth: String,
    enc: [u8; 32],
    mac: [u8; 32],
}
impl Keys {
    fn new(secret: &[u8]) -> Self {
        let h = Hkdf::<Sha256>::new(Some(b"camu-cartes-v1"), secret);
        let part = |l: &[u8]| {
            let mut o = [0u8; 32];
            h.expand(l, &mut o).expect("32 octets");
            o
        };
        Keys { space: hex(&part(b"space")[..16]), auth: hex(&part(b"auth")), enc: part(b"enc"), mac: part(b"mac") }
    }
    fn doc_key(&self, kind: &str, id: &str) -> String {
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(&self.mac).expect("clé");
        m.update(kind.as_bytes());
        m.update(&[0]);
        m.update(id.as_bytes());
        hex(&m.finalize().into_bytes())
    }
}

fn seal(key: &[u8; 32], aad: &str, data: &[u8]) -> Res<String> {
    let n = random::<24>();
    let c = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(&n), Payload { msg: data, aad: aad.as_bytes() })
        .map_err(|_| "Chiffrement impossible.".to_string())?;
    Ok(B64.encode([&n[..], &c].concat()))
}
fn open(key: &[u8; 32], aad: &str, blob: &str) -> Res<Vec<u8>> {
    let bad = || "Donnée chiffrée illisible.".to_string();
    let b = B64.decode(blob).map_err(|_| bad())?;
    if b.len() < 40 {
        return Err(bad());
    }
    XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(&b[..24]), Payload { msg: &b[24..], aad: aad.as_bytes() })
        .map_err(|_| bad())
}

// --- code d'association : 10 caractères, 50 bits, valable 10 minutes et une fois ---
const ABC: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

fn new_code() -> String {
    random::<10>().iter().map(|b| ABC[(b & 31) as usize] as char).collect()
}
fn clean_code(s: &str) -> Res<String> {
    let s = s.trim();
    let s = s.strip_prefix("camu-cartes:").unwrap_or(s);
    let c: String = s
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c { 'O' => '0', 'I' | 'L' => '1', 'U' => 'V', c => c })
        .collect();
    if c.len() == 10 { Ok(c) } else { Err("Le code doit avoir 10 caractères.".into()) }
}
/// (identifiant de rendez-vous, clé). Argon2 rend l'essai de tous les codes hors de portée.
fn code_keys(code: &str) -> Res<(String, [u8; 32])> {
    let mut o = [0u8; 64];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(19456, 3, 1, Some(64)).map_err(|e| e.to_string())?)
        .hash_password_into(code.as_bytes(), b"camu-cartes-pair-v1", &mut o)
        .map_err(|e| e.to_string())?;
    Ok((hex(&o[..32]), o[32..].try_into().unwrap()))
}

fn keys(app: &Shared) -> Res<Option<Keys>> {
    Ok(lock(app).s.meta("secret")?.and_then(|h| unhex(&h)).map(|s| Keys::new(&s)))
}

pub fn call(app: &Shared, cmd: &str, a: Value) -> Res<Value> {
    call_with(&Supabase, app, cmd, a)
}

pub fn call_with(srv: &dyn Server, app: &Shared, cmd: &str, a: Value) -> Res<Value> {
    match cmd {
        "sync_enable" => {
            lock(app).need_admin()?;
            if keys(app)?.is_none() {
                let secret = random::<32>();
                let k = Keys::new(&secret);
                srv.rpc("camu_space_create", json!({"p_space": k.space, "p_auth": k.auth}))?;
                let l = lock(app);
                l.s.set_meta("secret", Some(&hex(&secret)))?;
                l.s.set_meta("cursor", None)?;
                l.s.mark_all_dirty()?;
            }
            sync(srv, app)?;
            lock(app).status()
        }
        "sync_now" => {
            sync(srv, app)?;
            lock(app).status()
        }
        "pair_code" => {
            lock(app).need_admin()?;
            let k = keys(app)?.ok_or("Activez d'abord la synchronisation.")?;
            // L'appareil qui rejoint doit trouver les comptes et les données.
            sync(srv, app)?;
            let secret = lock(app).s.meta("secret")?.ok_or("Synchronisation arrêtée.")?;
            let code = new_code();
            let (id, key) = code_keys(&code)?;
            let blob = seal(&key, "pair", secret.as_bytes())?;
            srv.rpc("camu_pair_create", json!({"p_space": k.space, "p_auth": k.auth, "p_id": id, "p_blob": blob}))?;
            Ok(json!({"code": format!("{}-{}", &code[..5], &code[5..]), "qr": format!("camu-cartes:{code}"), "minutes": 10}))
        }
        "pair_join" => {
            {
                let l = lock(app);
                if !l.s.t.users.is_empty() {
                    l.need_admin()?;
                }
                if l.s.meta("secret")?.is_some() {
                    return Err("Cet appareil est déjà connecté à un espace.".into());
                }
            }
            let (id, key) = code_keys(&clean_code(a["code"].as_str().unwrap_or(""))?)?;
            let blob = srv.rpc("camu_pair_take", json!({ "p_id": id }))?;
            let blob = blob.as_str().ok_or("Code incorrect ou expiré. Demandez un nouveau code.")?;
            let secret = String::from_utf8(open(&key, "pair", blob)?).map_err(|_| "Code illisible.")?;
            {
                let l = lock(app);
                l.s.set_meta("secret", Some(&secret))?;
                l.s.set_meta("cursor", None)?;
                l.s.mark_all_dirty()?;
            }
            sync(srv, app)?;
            lock(app).status()
        }
        _ => Err(format!("Commande inconnue : {cmd}")),
    }
}

/// Envoie puis reçoit. Renvoie vrai si des données reçues ont changé l'écran.
pub fn sync(srv: &dyn Server, app: &Shared) -> Res<bool> {
    {
        let mut l = lock(app);
        if l.sync_busy {
            return Ok(false);
        }
        l.sync_busy = true;
    }
    let r = run(srv, app);
    let mut l = lock(app);
    l.sync_busy = false;
    l.sync_error = r.as_ref().err().cloned();
    if r.is_ok() {
        l.s.set_meta("synced_at", Some(&now_ms().to_string()))?;
    }
    r
}

pub fn background(app: &Shared) -> Res<bool> {
    if keys(app)?.is_none() {
        return Ok(false);
    }
    sync(&Supabase, app)
}

fn aad(key: &str, ts: i64, dev: &str) -> String {
    format!("{key}|{ts}|{dev}")
}

fn run(srv: &dyn Server, app: &Shared) -> Res<bool> {
    let Some(k) = keys(app)? else { return Err("La synchronisation n'est pas activée.".into()) };
    loop {
        let docs = lock(app).s.dirty(300)?;
        if docs.is_empty() {
            break;
        }
        let items = docs
            .iter()
            .map(|d| {
                let key = k.doc_key(&d.kind, &d.id);
                let v: Value = serde_json::from_str(&d.json).map_err(|e| e.to_string())?;
                let plain = json!({"k": d.kind, "i": d.id, "d": d.deleted, "v": v}).to_string();
                Ok(json!({"key": key, "ts": d.ts, "dev": d.dev, "blob": seal(&k.enc, &aad(&key, d.ts, &d.dev), plain.as_bytes())?}))
            })
            .collect::<Res<Vec<_>>>()?;
        srv.rpc("camu_push", json!({"p_space": k.space, "p_auth": k.auth, "p_items": items}))?;
        lock(app).s.mark_clean(&docs)?;
    }
    let mut changed = false;
    loop {
        let since: i64 = lock(app).s.meta("cursor")?.and_then(|c| c.parse().ok()).unwrap_or(0);
        let page = srv.rpc("camu_pull", json!({"p_space": k.space, "p_auth": k.auth, "p_since": since, "p_limit": 500}))?;
        let rows = page.as_array().ok_or("Réponse du serveur illisible.")?;
        if rows.is_empty() {
            return Ok(changed);
        }
        let mut docs = Vec::with_capacity(rows.len());
        let mut cursor = since;
        for r in rows {
            let (key, dev, ts) = (r["key"].as_str().unwrap_or(""), r["dev"].as_str().unwrap_or(""), r["ts"].as_i64().unwrap_or(0));
            cursor = cursor.max(r["seq"].as_i64().unwrap_or(0));
            let plain = open(&k.enc, &aad(key, ts, dev), r["blob"].as_str().unwrap_or(""))?;
            let v: Value = serde_json::from_slice(&plain).map_err(|e| e.to_string())?;
            docs.push(RawDoc { kind: v["k"].as_str().unwrap_or("").into(), id: v["i"].as_str().unwrap_or("").into(), json: v["v"].to_string(), ts, dev: dev.into(), deleted: v["d"].as_bool().unwrap_or(false) });
        }
        if cursor <= since {
            return Err("Réponse du serveur incohérente.".into());
        }
        let mut l = lock(app);
        l.s.begin()?;
        let done = (|| {
            for d in &docs {
                changed |= l.s.apply_remote(d)?;
            }
            l.s.set_meta("cursor", Some(&cursor.to_string()))
        })();
        match done {
            Ok(()) => l.s.commit()?,
            Err(e) => {
                l.s.rollback();
                return Err(e);
            }
        }
    }
}
