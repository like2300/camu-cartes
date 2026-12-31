use base64::{engine::general_purpose::STANDARD as B64, Engine};
use camu_core::{app::App, call, store::Store, sync, Res, Shared};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::{Arc, Mutex};

const PIN: &str = "284619";

fn empty() -> Shared {
    Arc::new(Mutex::new(App::with(Store::memory().unwrap())))
}
fn ready() -> Shared {
    let a = empty();
    call(&a, "setup", json!({"name": "Admin", "pin": PIN})).unwrap();
    a
}
fn ok(a: &Shared, c: &str, v: Value) -> Value {
    call(a, c, v).unwrap_or_else(|e| panic!("{c} : {e}"))
}
fn csv(a: &Shared, name: &str, text: &str) -> Value {
    ok(a, "import_preview", json!({"name": name, "b64": B64.encode(text)}))
}
fn ids(a: &Shared, view: &str) -> Vec<String> {
    serde_json::from_value(ok(a, "record_ids", json!({"view": view, "scope": if view == "dup" { "dup_pending" } else { "" }}))).unwrap()
}
fn lot(a: &Shared, name: &str, n: usize, from: usize) {
    let body: String = (from..from + n).map(|i| format!("{i};{:010};KONE{i};Awa\n", 3840000000u64 + i as u64)).collect();
    csv(a, name, &format!("N°;Numéro CAMU;NOM;Prénom\n{body}"));
    ok(a, "import_confirm", json!({"dups": []}));
}

#[test]
fn cycle_complet() {
    let a = ready();
    ok(&a, "stock_receive", json!({"qty": 1000}));
    assert!(call(&a, "stock_grant", json!({"qty": 1001})).is_err());
    ok(&a, "stock_grant", json!({"qty": 500}));
    lot(&a, "ORANGE CI.csv", 10, 0);
    let all = ids(&a, "prod");
    assert_eq!(all.len(), 10);
    ok(&a, "produce", json!({"ids": all[..6], "date": "2026-12-30"}));
    ok(&a, "reject", json!({"ids": all[..2], "motif": "Photo non conforme"}));
    ok(&a, "reprint", json!({"ids": all[..1]}));
    ok(&a, "reprinted", json!({"ids": all[..2]}));
    assert!(call(&a, "send", json!({"ids": all[..6]})).is_err(), "réceptionnaire obligatoire");
    ok(&a, "send", json!({"ids": all[..6], "recip": "M. Yao"}));
    let d = ok(&a, "dashboard", json!({}));
    // 500 - 6 produites - 2 rejets - 2 réimpressions
    assert_eq!(d["stock"], 490);
    assert_eq!(d["stock_mg"], 500);
    assert_eq!((d["sent"].clone(), d["waiting"].clone(), d["rejects_all"].clone()), (json!(6), json!(4), json!(2)));
    assert_eq!(ok(&a, "deliveries", json!({}))[0]["nb"], 6);
    assert_eq!(d["companies"][0]["co"], "ORANGE CI");
}

#[test]
fn doublons() {
    let a = ready();
    ok(&a, "import_refs", json!({"name": "base.csv", "b64": B64.encode("Numero CAMU,Nom,Prenom,Entreprise\n111,A,B,X\n111,A,B,X\n")}));
    let p = csv(&a, "MTN.csv", "Numero CAMU,Nom,Prenom\n111,A,B\n222,C,D\n222,C,D\n333,E,F\n");
    assert_eq!(p["fresh"], 2);
    let why: Vec<&str> = p["dups"].as_array().unwrap().iter().map(|d| d["why"].as_str().unwrap()).collect();
    assert_eq!(why, ["Base de référence", "Deux fois dans ce fichier"]);
    ok(&a, "import_confirm", json!({"dups": [0, 2]}));
    let d = ids(&a, "dup");
    assert_eq!(d.len(), 2);
    ok(&a, "dup_decide", json!({"ids": d[..1], "confirm": true}));
    ok(&a, "dup_decide", json!({"ids": d[1..], "confirm": false}));
    assert_eq!(ids(&a, "dup").len(), 0);
    assert_eq!(ids(&a, "prod").len(), 3);
}

#[test]
fn excel_aller_retour_et_documents() {
    let a = ready();
    lot(&a, "SODECI.csv", 3, 0);
    let x = ok(&a, "export_base", json!({}));
    let p = ok(&a, "import_preview", json!({"name": "copie.xlsx", "b64": x["b64"]}));
    assert_eq!((p["total"].clone(), p["dups"].as_array().unwrap().len()), (json!(3), 3));
    assert_eq!(p["dups"][0]["nc"], "3840000000");
    ok(&a, "reject", json!({"ids": ids(&a, "prod")[..1], "motif": "Test <&> \"x\""}));
    ok(&a, "export_all", json!({}));
    for (c, needle) in [("export_report", "Test &lt;&amp;&gt;"), ("export_guide", "Démarrer")] {
        let f = ok(&a, c, json!({"date": "2026-12-31", "period": "tout"}));
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(B64.decode(f["b64"].as_str().unwrap()).unwrap())).unwrap();
        let mut s = String::new();
        z.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();
        assert!(s.contains(needle), "{c}");
    }
}

#[test]
fn droits_et_pin() {
    let a = ready();
    for p in ["123456", "000000", "12345", "abcdef"] {
        assert!(call(&a, "user_save", json!({"name": "Agent", "role": "user", "perms": ["prod"], "pin": p})).is_err());
    }
    let s = ok(&a, "user_save", json!({"name": "Agent", "role": "user", "perms": ["prod"], "pin": "918273"}));
    let id = s["users"][1]["id"].clone();
    let admin = s["users"][0]["id"].clone();
    assert!(call(&a, "user_save", json!({"id": admin, "name": "Admin", "role": "user", "perms": ["db"]})).is_err(), "dernier admin");
    ok(&a, "logout", json!({}));
    assert!(call(&a, "dashboard", json!({})).is_err());
    ok(&a, "login", json!({"id": id, "pin": "918273"}));
    for c in ["stock", "backup", "users", "wipe", "history", "pair_code", "sync_enable", "deliveries"] {
        assert!(call(&a, c, json!({"confirm": "EFFACER"})).is_err(), "{c} doit être refusé");
    }
    assert!(call(&a, "records", json!({"view": "base"})).is_err());
    ok(&a, "records", json!({"view": "prod"}));
    assert!(!ok(&a, "status", json!({})).to_string().contains("argon2"), "l'empreinte du PIN ne sort pas");
    ok(&a, "logout", json!({}));
    for _ in 0..5 {
        assert!(call(&a, "login", json!({"id": id, "pin": "111112"})).is_err());
    }
    let e = call(&a, "login", json!({"id": id, "pin": "918273"})).unwrap_err();
    assert!(e.contains("Trop d'essais"), "{e}");
}

#[test]
fn ancienne_sauvegarde_et_fusion() {
    let a = ready();
    let old = json!({
        "records": [{"id":"r1","co":"CIE","nc":384123,"nom":"KOFFI","prenom":"Jean","st":"produit","di":"2026-01-02","dp":"2026-01-05","dt":null,"recip":null,"motif":null,"action":null,"obs":null}],
        "refBase": [], "transmLog": [], "history": [{"id":"h1","date":"2026-01-02","type":"import","company":"CIE","nb":1,"detail":"x"}],
        "stock": {"movements":[{"id":"m1","date":"2026-01-01","t":"e","q":"300","motif":"","obs":""}]}
    });
    ok(&a, "restore", json!({"b64": B64.encode(old.to_string())}));
    assert_eq!(ok(&a, "stock", json!({}))["mg"]["now"], 300);
    let mut other = old.clone();
    other["records"][0]["st"] = json!("transmis");
    other["records"].as_array_mut().unwrap().push(json!({"id":"r2","co":"CIE","nc":"9","nom":"B","prenom":"C","st":"en_attente"}));
    let p = ok(&a, "merge_preview", json!({"name": "poste2.json", "b64": B64.encode(other.to_string())}));
    assert_eq!((p["fresh"].clone(), p["conflicts"][0]["there"].clone()), (json!(1), json!("transmis")));
    ok(&a, "merge_apply", json!({"choices": {"r1": "recent"}}));
    assert_eq!(ok(&a, "dashboard", json!({}))["sent"], 1);
    assert!(call(&a, "restore", json!({"b64": B64.encode("{}")})).is_err());
    // une erreur ne laisse rien à moitié fait
    assert_eq!(ok(&a, "dashboard", json!({}))["total"], 2);
}

/// Imitation du serveur : mêmes règles que les fonctions SQL.
#[derive(Default)]
struct Fake {
    seq: Mutex<i64>,
    docs: Mutex<BTreeMap<String, Value>>,
    pairs: Mutex<BTreeMap<String, Value>>,
}
impl sync::Server for Fake {
    fn rpc(&self, f: &str, b: Value) -> Res<Value> {
        Ok(match f {
            "camu_push" => {
                let (mut s, mut d) = (self.seq.lock().unwrap(), self.docs.lock().unwrap());
                for it in b["p_items"].as_array().unwrap() {
                    let k = it["key"].as_str().unwrap().to_string();
                    let v = |x: &Value| (x["ts"].as_i64().unwrap(), x["dev"].as_str().unwrap().to_string());
                    *s += 1;
                    if d.get(&k).is_none_or(|o| v(it) > v(o)) {
                        let mut n = it.clone();
                        n["seq"] = json!(*s);
                        d.insert(k, n);
                    }
                }
                json!(*s)
            }
            "camu_pull" => {
                let since = b["p_since"].as_i64().unwrap();
                let mut v: Vec<Value> = self.docs.lock().unwrap().values().filter(|x| x["seq"].as_i64().unwrap() > since).cloned().collect();
                v.sort_by_key(|x| x["seq"].as_i64());
                v.truncate(500);
                json!(v)
            }
            "camu_pair_create" => {
                self.pairs.lock().unwrap().insert(b["p_id"].as_str().unwrap().into(), b["p_blob"].clone());
                Value::Null
            }
            "camu_pair_take" => self.pairs.lock().unwrap().remove(b["p_id"].as_str().unwrap()).unwrap_or(Value::Null),
            _ => Value::Null,
        })
    }
}

#[test]
fn synchronisation_deux_appareils() {
    let srv = Fake::default();
    let go = |a: &Shared, c: &str, v: Value| sync::call_with(&srv, a, c, v);
    let pc = ready();
    lot(&pc, "ORANGE.csv", 700, 0);
    go(&pc, "sync_enable", json!({})).unwrap();
    let code = go(&pc, "pair_code", json!({})).unwrap();

    let tel = empty();
    assert!(go(&tel, "pair_join", json!({"code": "AAAAA-AAAAA"})).is_err());
    let st = go(&tel, "pair_join", json!({"code": code["code"].as_str().unwrap().to_lowercase()})).unwrap();
    assert_eq!(st["users"][0]["name"], "Admin");
    assert!(go(&empty(), "pair_join", json!({"code": code["qr"]})).is_err(), "un code ne sert qu'une fois");
    ok(&tel, "login", json!({"id": st["users"][0]["id"], "pin": PIN}));
    let t = ids(&tel, "prod");
    assert_eq!(t.len(), 700);

    // rien de lisible sur le serveur
    let dump = serde_json::to_string(&*srv.docs.lock().unwrap()).unwrap();
    assert!(!dump.contains("KONE") && !dump.contains("ORANGE") && !dump.contains("record"));

    // les deux travaillent hors ligne, la dernière modification gagne
    ok(&pc, "produce", json!({"ids": t[..5]}));
    std::thread::sleep(std::time::Duration::from_millis(5));
    ok(&tel, "reject", json!({"ids": t[4..6], "motif": "Autre"}));
    ok(&pc, "record_delete", json!({"id": t[699]}));
    for a in [&pc, &tel, &pc] {
        go(a, "sync_now", json!({})).unwrap();
    }
    let (x, y) = (ok(&pc, "dashboard", json!({})), ok(&tel, "dashboard", json!({})));
    assert_eq!(x, y);
    assert_eq!((x["total"].clone(), x["done"].clone(), x["rejects"].clone()), (json!(699), json!(4), json!(2)));
    assert_eq!(ok(&pc, "status", json!({}))["sync"]["pending"], 0);
}

#[test]
fn donnees_gardees_sur_disque() {
    let p = std::env::temp_dir().join(format!("camu-{}.db", camu_core::util::uid()));
    {
        let a: Shared = Arc::new(Mutex::new(App::open(&p).unwrap()));
        ok(&a, "setup", json!({"name": "Admin", "pin": PIN}));
        lot(&a, "X.csv", 4, 0);
        ok(&a, "record_delete", json!({"id": ids(&a, "prod")[0]}));
    }
    let a: Shared = Arc::new(Mutex::new(App::open(&p).unwrap()));
    let s = ok(&a, "status", json!({}));
    assert!(s["me"].is_null(), "la session ne survit pas à un redémarrage");
    ok(&a, "login", json!({"id": s["users"][0]["id"], "pin": PIN}));
    assert_eq!(ids(&a, "prod").len(), 3);
    std::fs::remove_file(p).unwrap();
}
