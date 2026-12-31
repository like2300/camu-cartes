//! Mises à jour sur ordinateur, avec le module officiel de Tauri.
use crate::text;
use camu_core::Res;
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{plugin::TauriPlugin, AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

pub fn init() -> TauriPlugin<Wry, tauri_plugin_updater::Config> {
    tauri_plugin_updater::Builder::new().build()
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Res<Option<Value>> {
    let u = app.updater().map_err(text)?.check().await.map_err(|e| format!("Recherche de mise à jour impossible : {e}"))?;
    let out = u.as_ref().map(|u| json!({"version": u.version, "notes": u.body.clone().unwrap_or_default()}));
    app.manage(Found::default());
    *app.state::<Found>().0.lock().unwrap() = u;
    Ok(out)
}

#[tauri::command]
pub async fn update_install(app: AppHandle, found: State<'_, Found>) -> Res<()> {
    let u = found.0.lock().unwrap().clone().ok_or("Aucune mise à jour à installer.")?;
    let (h, mut done) = (app.clone(), 0u64);
    u.download_and_install(
        move |n, total| {
            done += n as u64;
            let _ = h.emit("update-progress", (done, total.unwrap_or(0)));
        },
        || {},
    )
    .await
    .map_err(|e| format!("Mise à jour impossible : {e}"))?;
    app.restart()
}
