//! Logique métier de CAMU Cartes, indépendante de l'interface.
pub mod app;
pub mod docx;
pub mod export;
pub mod import;
pub mod model;
pub mod store;
pub mod sync;
pub mod util;

use serde_json::Value;
use std::sync::{Arc, Mutex};

pub type Res<T> = Result<T, String>;
pub type Shared = Arc<Mutex<app::App>>;

/// Point d'entrée unique de l'interface. Les commandes réseau ne gardent
/// jamais le verrou pendant un échange avec le serveur.
pub fn call(app: &Shared, cmd: &str, args: Value) -> Res<Value> {
    match cmd {
        "sync_enable" | "sync_now" | "pair_code" | "pair_join" => sync::call(app, cmd, args),
        _ => lock(app).call(cmd, args),
    }
}

pub fn lock(app: &Shared) -> std::sync::MutexGuard<'_, app::App> {
    app.lock().unwrap_or_else(|e| e.into_inner())
}
