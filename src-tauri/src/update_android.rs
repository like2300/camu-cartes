//! Mises à jour sur Android : même fichier `latest.json` et même signature que
//! sur ordinateur. L'APK est vérifié ici, puis Android demande la confirmation.
use crate::text;
use base64::{engine::general_purpose::STANDARD, Engine};
use camu_core::Res;
use minisign_verify::{PublicKey, Signature};
use serde_json::{json, Value};
use std::io::Read;
use tauri::{plugin::{Builder, PluginHandle, TauriPlugin}, AppHandle, Emitter, Manager, Wry};

const REPO: &str = "https://github.com/like2300/camu-cartes/releases/";

struct Installer(PluginHandle<Wry>);

pub fn init() -> TauriPlugin<Wry> {
    Builder::new("camu-update")
        .setup(|app, api| {
            app.manage(Installer(api.register_android_plugin("com.like2300.camucartes", "UpdatePlugin")?));
            Ok(())
        })
        .build()
}

fn latest() -> Res<Value> {
    ureq::get(format!("{REPO}latest/download/latest.json"))
        .call()
        .and_then(|mut r| r.body_mut().read_json())
        .map_err(|e| format!("Recherche de mise à jour impossible : {e}"))
}

fn newer(app: &AppHandle, v: &Value) -> bool {
    v["version"].as_str().and_then(|s| semver::Version::parse(s).ok()).is_some_and(|n| n > app.package_info().version)
        && v["platforms"]["android"]["url"].is_string()
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Res<Option<Value>> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = latest()?;
        Ok(newer(&app, &v).then(|| json!({"version": v["version"], "notes": v["notes"].as_str().unwrap_or("")})))
    })
    .await
    .map_err(text)?
}

fn verify(app: &AppHandle, data: &[u8], sig: &str) -> Res<()> {
    let dec = |s: &str| STANDARD.decode(s.trim()).ok().and_then(|b| String::from_utf8(b).ok());
    let key = app.config().plugins.0.get("updater").and_then(|u| u["pubkey"].as_str()).and_then(dec);
    let ok = key.and_then(|k| PublicKey::decode(&k).ok()).zip(dec(sig).and_then(|s| Signature::decode(&s).ok()));
    match ok {
        Some((k, s)) if k.verify(data, &s, true).is_ok() => Ok(()),
        _ => Err("Le fichier de mise à jour n'est pas authentique. Rien n'a été installé.".into()),
    }
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = latest()?;
        if !newer(&app, &v) {
            return Err("Aucune mise à jour à installer.".into());
        }
        let p = &v["platforms"]["android"];
        let url = p["url"].as_str().filter(|u| u.starts_with(REPO)).ok_or("Adresse de mise à jour inconnue.")?;
        let bad = |e: &dyn std::fmt::Display| format!("Téléchargement impossible : {e}");
        let mut r = ureq::get(url).call().map_err(|e| bad(&e))?;
        let total = r.body().content_length().unwrap_or(0);
        let mut rd = r.body_mut().with_config().limit(300 << 20).reader();
        let (mut data, mut buf, mut shown) = (Vec::with_capacity(total as usize), vec![0u8; 64 << 10], 0);
        loop {
            let n = rd.read(&mut buf).map_err(|e| bad(&e))?;
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
            if data.len() - shown > 300 << 10 {
                shown = data.len();
                let _ = app.emit("update-progress", (data.len(), total));
            }
        }
        verify(&app, &data, p["signature"].as_str().unwrap_or(""))?;
        let file = app.path().app_cache_dir().map_err(text)?.join("camu-cartes.apk");
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(text)?;
        }
        std::fs::write(&file, &data).map_err(text)?;
        app.state::<Installer>().0.run_mobile_plugin::<Value>("install", json!({"path": file})).map(|_| ()).map_err(text)
    })
    .await
    .map_err(text)?
}
