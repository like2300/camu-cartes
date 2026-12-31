//! Enveloppe Tauri : fenêtre, fichiers, synchronisation de fond et mises à jour.
//! Toute la logique métier est dans `camu-core`.
use base64::{engine::general_purpose::STANDARD, Engine};
use camu_core::{app::App, Res, Shared};
use serde_json::{json, Value};
use std::{io::Write, sync::{Arc, Mutex}, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_fs::{FsExt, OpenOptions};

#[cfg_attr(target_os = "android", path = "update_android.rs")]
#[cfg_attr(not(target_os = "android"), path = "update_desktop.rs")]
mod update;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
async fn call(app: State<'_, Shared>, cmd: String, args: Value) -> Res<Value> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || camu_core::call(&app, &cmd, args)).await.map_err(text)?
}

/// Demande où enregistrer un fichier, puis l'écrit. Faux si la personne annule.
#[tauri::command]
async fn save_file(app: AppHandle, name: String, b64: String) -> Res<bool> {
    tauri::async_runtime::spawn_blocking(move || {
        let data = STANDARD.decode(b64).map_err(text)?;
        let mut d = app.dialog().file().set_file_name(&name);
        if let (Some((_, ext)), false) = (name.rsplit_once('.'), cfg!(target_os = "android")) {
            d = d.add_filter(ext.to_uppercase(), &[ext]);
        }
        let Some(path) = d.blocking_save_file() else { return Ok(false) };
        let mut o = OpenOptions::new();
        o.write(true).create(true).truncate(true);
        let mut f = app.fs().open(path, o).map_err(|e| format!("Enregistrement impossible : {e}"))?;
        f.write_all(&data).and_then(|_| f.flush()).map_err(|e| format!("Enregistrement impossible : {e}"))?;
        Ok(true)
    })
    .await
    .map_err(text)?
}

#[tauri::command]
fn info(app: AppHandle) -> Value {
    json!({"version": app.package_info().version.to_string(), "mobile": cfg!(mobile)})
}

#[tauri::command]
fn leave(app: AppHandle) {
    app.exit(0)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let b = tauri::Builder::default();
    // Une seule fenêtre à la fois : deux copies ouvertes se partageraient mal la base.
    #[cfg(not(target_os = "android"))]
    let b = b.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }));
    #[cfg(target_os = "android")]
    let b = b.plugin(tauri_plugin_barcode_scanner::init());

    b.plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(update::init())
        .invoke_handler(tauri::generate_handler![call, save_file, info, leave, update::update_check, update::update_install])
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let core: Shared = Arc::new(Mutex::new(App::open(&dir.join("camu-cartes.db"))?));
            app.manage(core.clone());
            let h = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(20));
                if camu_core::sync::background(&core) == Ok(true) {
                    let _ = h.emit("synced", ());
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("démarrage de CAMU Cartes");
}
