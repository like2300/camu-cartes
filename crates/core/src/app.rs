//! Commandes de l'application. Toutes les permissions sont vérifiées ici.
use crate::{export, import, model::*, store::*, util::*, Res};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub const TABS: [&str; 8] = ["db", "base", "prod", "rej", "dup", "trans", "hist", "stock"];

struct PendingImport {
    co: String,
    rows: Vec<import::Row>,
    dup: Vec<Option<&'static str>>,
}

pub struct App {
    pub s: Store,
    session: Option<String>,
    import: Option<PendingImport>,
    merge: Option<(String, Backup)>,
    /// Essais ratés et fin de blocage, par compte.
    fails: HashMap<String, (u32, i64)>,
    pub sync_error: Option<String>,
    pub sync_busy: bool,
}

// --- lecture des arguments ---
fn s<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("").trim()
}
fn os(a: &Value, k: &str) -> Option<String> {
    Some(s(a, k).to_string()).filter(|x| !x.is_empty())
}
fn date(a: &Value, k: &str) -> String {
    date_or_today(a[k].as_str())
}
fn list(a: &Value, k: &str) -> Vec<String> {
    a[k].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}
fn qty(a: &Value) -> Res<i64> {
    a["qty"].as_i64().filter(|q| *q > 0 && *q <= 100_000_000).ok_or_else(|| "La quantité doit être un nombre positif.".into())
}
fn file(name: String, bytes: Vec<u8>) -> Value {
    json!({ "name": name, "b64": B64.encode(bytes) })
}
fn bytes(a: &Value) -> Res<Vec<u8>> {
    B64.decode(s(a, "b64")).map_err(|_| "Fichier illisible.".into())
}
fn or(v: Option<String>, d: &str) -> String {
    v.unwrap_or_else(|| d.into())
}

fn check_pin(p: &str) -> Res<()> {
    if p.len() != 6 || !p.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Le code PIN doit avoir 6 chiffres.".into());
    }
    let b = p.as_bytes();
    let step = |d: i16| b.windows(2).all(|w| w[1] as i16 - w[0] as i16 == d);
    if step(0) || step(1) || step(-1) {
        return Err("Ce code PIN est trop simple.".into());
    }
    Ok(())
}
fn hash_pin(p: &str) -> Res<String> {
    check_pin(p)?;
    let salt = argon2::password_hash::SaltString::encode_b64(&random::<16>()).map_err(|e| e.to_string())?;
    Ok(Argon2::default().hash_password(p.as_bytes(), &salt).map_err(|e| e.to_string())?.to_string())
}
fn pin_ok(p: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(p.as_bytes(), &h).is_ok())
}

macro_rules! balance { ($t:expr) => { $t.values().map(|m| if m.t == "e" { m.q } else { -m.q }).sum::<i64>() } }
macro_rules! flow { ($t:expr, $k:literal) => { $t.values().filter(|m| m.t == $k).map(|m| m.q).sum::<i64>() } }

impl App {
    pub fn open(path: &Path) -> Res<Self> {
        Ok(Self::with(Store::open(path)?))
    }
    pub fn with(s: Store) -> Self {
        App { s, session: None, import: None, merge: None, fails: HashMap::new(), sync_error: None, sync_busy: false }
    }

    pub fn user(&self) -> Option<&User> {
        self.session.as_ref().and_then(|id| self.s.t.users.get(id))
    }
    fn need(&self, tab: &str) -> Res<()> {
        let u = self.user().ok_or("Session fermée. Entrez votre code PIN.")?;
        if u.can(tab) { Ok(()) } else { Err("Vous n'avez pas accès à cette action.".into()) }
    }
    pub fn need_admin(&self) -> Res<()> {
        match self.user() {
            Some(u) if u.is_admin() => Ok(()),
            Some(_) => Err("Réservé à l'administrateur.".into()),
            None => Err("Session fermée. Entrez votre code PIN.".into()),
        }
    }
    fn any_user(&self) -> Res<()> {
        self.user().map(|_| ()).ok_or_else(|| "Session fermée. Entrez votre code PIN.".into())
    }

    /// Chaque commande est une transaction : tout est enregistré, ou rien.
    pub fn call(&mut self, cmd: &str, a: Value) -> Res<Value> {
        self.s.begin()?;
        match self.run(cmd, &a) {
            Ok(v) => self.s.commit().map(|_| v),
            Err(e) => {
                self.s.rollback();
                Err(e)
            }
        }
    }

    fn run(&mut self, cmd: &str, a: &Value) -> Res<Value> {
        match cmd {
            "status" => self.status(),
            "setup" => self.setup(a),
            "login" => self.login(a),
            "logout" => {
                self.session = None;
                self.import = None;
                self.merge = None;
                self.status()
            }
            "sync_disable" => {
                self.need_admin()?;
                for k in ["secret", "cursor", "synced_at"] {
                    self.s.set_meta(k, None)?;
                }
                self.sync_error = None;
                self.status()
            }
            "users" => self.need_admin().map(|_| json!(self.s.t.users.values().map(|u| json!({"id":u.id,"name":u.name,"role":u.role,"perms":u.perms})).collect::<Vec<_>>())),
            "user_save" => self.user_save(a),
            "user_delete" => self.user_delete(a),
            "pin_change" => self.pin_change(a),

            "dashboard" => self.need("db").map(|_| self.dashboard()),
            "companies" => self.any_user().map(|_| json!(self.companies())),
            "records" => self.records(a),
            "record_ids" => self.need_list(a).map(|_| json!(self.filter(a).iter().map(|r| &r.id).collect::<Vec<_>>())),
            "record_save" => self.record_save(a),
            "record_delete" => self.record_delete(a),
            "refs" => self.need("base").map(|_| self.refs(a)),

            "produce" => self.produce(a),
            "reject" => self.reject(a),
            "reprint" => self.reprint(a),
            "reprinted" => self.reprinted(a),
            "send" => self.send(a),
            "dup_decide" => self.dup_decide(a),
            "deliveries" => self.need("trans").map(|_| json!(self.s.t.deliveries.values().rev().collect::<Vec<_>>())),
            "delivery_delete" => {
                self.need("trans")?;
                let id = s(a, "id").to_string();
                if let Some(d) = self.s.t.deliveries.get(&id).cloned() {
                    self.s.delete::<Delivery>(&id)?;
                    self.log("transmission", &d.co, d.nb, format!("Livraison du {} retirée du registre", fd(Some(&d.date))))?;
                }
                Ok(Value::Null)
            }
            "history" => self.need("hist").map(|_| self.history(a)),

            "stock" => self.need("stock").map(|_| self.stock()),
            "stock_receive" => self.stock_receive(a),
            "stock_grant" => self.stock_grant(a),
            "stock_edit" => self.stock_edit(a),
            "stock_delete" => self.stock_delete(a),

            "import_preview" => self.import_preview(a),
            "import_confirm" => self.import_confirm(a),
            "import_refs" => self.import_refs(a),

            "export_base" => {
                self.need("base")?;
                Ok(file(format!("CAMU_Base_{}.xlsx", today()), export::base_xlsx(&self.filter(a))?))
            }
            "export_all" => {
                self.need("base")?;
                Ok(file(format!("CAMU_Gestion_Cartes_{}.xlsx", today()), export::all_xlsx(&self.s.t)?))
            }
            "export_report" => {
                self.need("db")?;
                let o = export::ReportOpts { date: date(a, "date"), period: s(a, "period").into(), cos: list(a, "cos"), author: or(os(a, "author"), "SRU-DSI / CAMU"), obs: s(a, "obs").into() };
                Ok(file(format!("CAMU_Rapport_Production_{}.docx", o.date), export::report(&self.s.t, &o)?))
            }
            "export_guide" => self.any_user().and_then(|_| Ok(file("CAMU_Guide_Utilisation.docx".into(), export::guide()?))),
            "backup" => {
                self.need_admin()?;
                Ok(file(format!("CAMU_Cartes_{}.json", today()), serde_json::to_vec_pretty(&self.backup()).map_err(|e| e.to_string())?))
            }
            "restore" => {
                self.need_admin()?;
                let b = Backup::parse(&bytes(a)?)?;
                let n = b.records.len();
                self.replace_all(b)?;
                self.log("base", "Sauvegarde", n as i64, format!("Sauvegarde restaurée : {n} assurés"))?;
                Ok(json!({ "records": n }))
            }
            "merge_preview" => self.merge_preview(a),
            "merge_apply" => self.merge_apply(a),
            "wipe" => {
                self.need_admin()?;
                if s(a, "confirm") != "EFFACER" {
                    return Err("Tapez EFFACER pour confirmer.".into());
                }
                self.replace_all(Backup::default())?;
                Ok(Value::Null)
            }
            _ => Err(format!("Commande inconnue : {cmd}")),
        }
    }

    // ---------- comptes ----------
    pub fn status(&self) -> Res<Value> {
        Ok(json!({
            "ready": !self.s.t.users.is_empty(),
            "users": self.s.t.users.values().map(|u| json!({"id":u.id,"name":u.name,"role":u.role})).collect::<Vec<_>>(),
            "me": self.user().map(|u| json!({"id":u.id,"name":u.name,"role":u.role,"perms": if u.is_admin() { TABS.iter().map(|x| x.to_string()).collect() } else { u.perms.clone() }})),
            "sync": {
                "on": self.s.meta("secret")?.is_some(),
                "pending": self.s.dirty_count()?,
                "at": self.s.meta("synced_at")?.and_then(|x| x.parse::<i64>().ok()),
                "error": self.sync_error,
                "busy": self.sync_busy,
            },
            "badges": self.badges(),
        }))
    }
    fn badges(&self) -> Value {
        if self.user().is_none() {
            return Value::Null;
        }
        let n = |f: &dyn Fn(&Record) -> bool| self.s.t.records.values().filter(|r| f(r)).count();
        json!({"prod": n(&|r| r.st == st::ATTENTE), "rej": n(&|r| r.st == st::REJETE || r.st == st::EN_REIMP), "dup": n(&|r| r.dup_pending()), "trans": n(&|r| r.st == st::PRODUIT || r.st == st::REIMPRIMI)})
    }
    fn setup(&mut self, a: &Value) -> Res<Value> {
        if !self.s.t.users.is_empty() {
            return Err("L'application est déjà configurée.".into());
        }
        let name = os(a, "name").ok_or("Entrez votre nom.")?;
        let u = User { id: uid(), name, role: "admin".into(), perms: vec![], pin: hash_pin(s(a, "pin"))? };
        self.session = Some(u.id.clone());
        self.s.put(u)?;
        self.status()
    }
    fn login(&mut self, a: &Value) -> Res<Value> {
        let id = s(a, "id").to_string();
        let now = now_ms();
        let f = self.fails.get(&id).copied().unwrap_or((0, 0));
        if f.1 > now {
            return Err(format!("Trop d'essais. Réessayez dans {} s.", (f.1 - now) / 1000 + 1));
        }
        let u = self.s.t.users.get(&id).ok_or("Compte introuvable.")?;
        if !pin_ok(s(a, "pin"), &u.pin) {
            let n = f.0 + 1;
            // 5 essais libres, puis 30 s, 1 min, 2 min... jusqu'à 1 h
            let wait = if n < 5 { 0 } else { (30_000i64 << (n - 5).min(7)).min(3_600_000) };
            self.fails.insert(id, (n, now + wait));
            return Err("Code PIN incorrect.".into());
        }
        self.fails.remove(&id);
        self.session = Some(id);
        self.status()
    }
    fn user_save(&mut self, a: &Value) -> Res<Value> {
        self.need_admin()?;
        let name = os(a, "name").ok_or("Entrez un nom.")?;
        let role = if s(a, "role") == "admin" { "admin" } else { "user" }.to_string();
        let perms: Vec<String> = list(a, "perms").into_iter().filter(|p| TABS.contains(&p.as_str())).collect();
        if role == "user" && perms.is_empty() {
            return Err("Choisissez au moins une page.".into());
        }
        let id = s(a, "id").to_string();
        if self.s.t.users.values().any(|u| u.id != id && nrm(&u.name) == nrm(&name)) {
            return Err("Ce nom est déjà utilisé.".into());
        }
        let mut u = match self.s.t.users.get(&id) {
            Some(u) => u.clone(),
            None => User { id: uid(), ..Default::default() },
        };
        if u.is_admin() && role != "admin" && self.admins() == 1 {
            return Err("Il faut garder au moins un administrateur.".into());
        }
        if let Some(p) = os(a, "pin") {
            u.pin = hash_pin(&p)?;
        } else if u.pin.is_empty() {
            return Err("Choisissez un code PIN.".into());
        }
        (u.name, u.role, u.perms) = (name, role, perms);
        self.s.put(u)?;
        self.status()
    }
    fn admins(&self) -> usize {
        self.s.t.users.values().filter(|u| u.is_admin()).count()
    }
    fn user_delete(&mut self, a: &Value) -> Res<Value> {
        self.need_admin()?;
        let id = s(a, "id").to_string();
        if self.session.as_deref() == Some(&id) {
            return Err("Vous ne pouvez pas supprimer votre propre compte.".into());
        }
        self.s.delete::<User>(&id)?;
        self.status()
    }
    fn pin_change(&mut self, a: &Value) -> Res<Value> {
        let mut u = self.user().cloned().ok_or("Session fermée.")?;
        if !pin_ok(s(a, "old"), &u.pin) {
            return Err("L'ancien code PIN est incorrect.".into());
        }
        u.pin = hash_pin(s(a, "pin"))?;
        self.s.put(u)?;
        Ok(Value::Null)
    }

    // ---------- lecture ----------
    fn log(&mut self, kind: &str, company: &str, nb: i64, detail: String) -> Res<()> {
        let by = self.user().map(|u| u.name.clone()).unwrap_or_default();
        self.s.put(Event { id: uid(), date: today(), kind: kind.into(), company: if company.is_empty() { "--".into() } else { company.into() }, nb, detail: agree(&detail), by })
    }
    fn companies(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.s.t.records.values().map(|r| r.co.as_str()).collect::<HashSet<_>>().into_iter().collect();
        v.sort_unstable();
        v
    }
    /// Une liste d'assurés est lisible depuis toute page qui l'utilise.
    fn need_list(&self, a: &Value) -> Res<()> {
        self.need(match s(a, "view") {
            v @ ("prod" | "rej" | "dup" | "trans") => v,
            _ => "base",
        })
    }
    fn filter(&self, a: &Value) -> Vec<&Record> {
        let (co, q, scope) = (s(a, "co"), nrm(s(a, "q")), s(a, "scope"));
        let sts = list(a, "st");
        let view = s(a, "view");
        // Chaque page ne voit que les statuts qui la concernent.
        let allowed: &[&str] = match view {
            "prod" => &[st::ATTENTE],
            "trans" => &[st::PRODUIT, st::REIMPRIMI, st::TRANSMIS],
            _ => &[],
        };
        self.s.t.records.values()
            .filter(|r| co.is_empty() || r.co == co)
            .filter(|r| sts.is_empty() || sts.iter().any(|x| *x == r.st))
            .filter(|r| allowed.is_empty() || allowed.contains(&r.st.as_str()))
            .filter(|r| view != "dup" || r.st == st::DOUBLON || r.was_doublon)
            .filter(|r| match scope {
                "rejects" => r.ever_rejected(),
                "dup_pending" => r.dup_pending(),
                "dup_all" => r.st == st::DOUBLON || r.dup_cleared(),
                "dup_yes" => r.st == st::DOUBLON,
                "dup_no" => r.dup_cleared(),
                _ => true,
            })
            .filter(|r| q.is_empty() || nrm(&format!("{} {} {}", r.nc, r.nom, r.prenom)).contains(&q))
            .collect()
    }
    fn records(&self, a: &Value) -> Res<Value> {
        self.need_list(a)?;
        let all = self.filter(a);
        let (off, lim) = (a["offset"].as_u64().unwrap_or(0) as usize, a["limit"].as_u64().unwrap_or(60).min(500) as usize);
        Ok(json!({"total": all.len(), "rows": all.iter().skip(off).take(lim).collect::<Vec<_>>()}))
    }
    fn refs(&self, a: &Value) -> Value {
        let q = nrm(s(a, "q"));
        let all: Vec<_> = self.s.t.refs.values().filter(|r| q.is_empty() || nrm(&format!("{} {} {}", r.nc, r.nom, r.prenom)).contains(&q)).collect();
        json!({"total": all.len(), "rows": all.iter().skip(a["offset"].as_u64().unwrap_or(0) as usize).take(60).collect::<Vec<_>>()})
    }
    fn dashboard(&self) -> Value {
        let t = &self.s.t;
        let n = |f: &dyn Fn(&Record) -> bool| t.records.values().filter(|r| f(r)).count();
        let avg = |f: &dyn Fn(&Record) -> Option<(String, String)>| {
            let v: Vec<i64> = t.records.values().filter_map(f)
                .filter_map(|(x, y)| Some((parse_date(&y)? - parse_date(&x)?).num_days())).filter(|d| *d >= 0).collect();
            (!v.is_empty()).then(|| (v.iter().sum::<i64>() as f64 / v.len() as f64).round() as i64)
        };
        let mut cos = BTreeMap::<&str, [usize; 6]>::new();
        let mut days = BTreeMap::<&str, usize>::new();
        for r in t.records.values() {
            let c = cos.entry(&r.co).or_default();
            c[0] += 1;
            c[1] += r.is_done() as usize;
            c[2] += (r.st == st::ATTENTE) as usize;
            c[3] += (r.st == st::REJETE) as usize;
            c[4] += (r.st == st::DOUBLON) as usize;
            c[5] += (r.st == st::TRANSMIS) as usize;
            if let Some(d) = &r.dp {
                *days.entry(d).or_default() += 1;
            }
        }
        let (sin, sout) = (flow!(t.sru, "e"), flow!(t.sru, "s"));
        json!({
            "stock": sin - sout, "stock_mg": balance!(t.mg), "stock_in": sin,
            "used": if sin > 0 { (sout as f64 / sin as f64 * 100.0).round() as i64 } else { 0 },
            "total": t.records.len(), "done": n(&|r| r.is_done()), "waiting": n(&|r| r.st == st::ATTENTE),
            "rejects": n(&|r| r.st == st::REJETE), "rejects_all": n(&|r| r.ever_rejected()),
            "dups": n(&|r| r.dup_pending()), "dups_all": n(&|r| r.st == st::DOUBLON || r.was_doublon),
            "sent": n(&|r| r.st == st::TRANSMIS), "refs": t.refs.len(),
            "days_prod": avg(&|r| Some((r.di.clone()?, r.dp.clone()?))),
            "days_send": avg(&|r| Some((r.dp.clone()?, r.dt.clone()?))),
            "companies": cos.iter().map(|(k, c)| json!({"co":k,"total":c[0],"done":c[1],"waiting":c[2],"rejects":c[3],"dups":c[4],"sent":c[5]})).collect::<Vec<_>>(),
            "daily": days.iter().rev().take(14).map(|(d, n)| json!({"d":d,"n":n})).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>(),
        })
    }
    fn history(&self, a: &Value) -> Value {
        let (co, k, from, to) = (s(a, "co"), s(a, "type"), s(a, "from"), s(a, "to"));
        let v: Vec<_> = self.s.t.events.values().rev()
            .filter(|h| (co.is_empty() || h.company == co) && (k.is_empty() || h.kind == k) && (from.is_empty() || h.date.as_str() >= from) && (to.is_empty() || h.date.as_str() <= to))
            .collect();
        json!({"total": v.len(), "rows": v.iter().skip(a["offset"].as_u64().unwrap_or(0) as usize).take(60).collect::<Vec<_>>()})
    }

    // ---------- fiches ----------
    fn record_save(&mut self, a: &Value) -> Res<Value> {
        self.need("base")?;
        let mut r = self.s.t.records.get(s(a, "id")).cloned().ok_or("Assuré introuvable.")?;
        let status = s(a, "st");
        if !st::ORDER.contains(&status) {
            return Err("Statut inconnu.".into());
        }
        let co = os(a, "co").ok_or("Entrez l'entreprise.")?;
        (r.nc, r.nom, r.prenom, r.co, r.st) = (s(a, "nc").into(), s(a, "nom").into(), s(a, "prenom").into(), co, status.into());
        (r.dp, r.dt, r.recip) = (os(a, "dp"), os(a, "dt"), os(a, "recip"));
        let (co, nc) = (r.co.clone(), r.nc.clone());
        self.s.put(r)?;
        self.log("production", &co, 1, format!("Fiche modifiée à la main, n° CAMU {nc}"))?;
        Ok(Value::Null)
    }
    fn record_delete(&mut self, a: &Value) -> Res<Value> {
        self.need("base")?;
        let id = s(a, "id").to_string();
        let r = self.s.t.records.get(&id).cloned().ok_or("Assuré introuvable.")?;
        self.s.delete::<Record>(&id)?;
        self.log("base", &r.co, 1, format!("Fiche supprimée, n° CAMU {}", r.nc))?;
        Ok(Value::Null)
    }

    // ---------- cycle de production ----------
    fn pick(&self, a: &Value, sts: &[&str], none: &str) -> Res<Vec<Record>> {
        let v: Vec<Record> = list(a, "ids").iter().collect::<HashSet<_>>().iter()
            .filter_map(|id| self.s.t.records.get(id.as_str())).filter(|r| sts.contains(&r.st.as_str())).cloned().collect();
        if v.is_empty() { Err(none.into()) } else { Ok(v) }
    }
    fn names(v: &[Record]) -> String {
        let mut c: Vec<&str> = v.iter().map(|r| r.co.as_str()).collect::<HashSet<_>>().into_iter().collect();
        c.sort_unstable();
        c.join(", ")
    }
    /// Comme dans l'ancien programme : sans stock SRU, rien n'est déduit.
    fn consume(&mut self, n: usize, d: &str, motif: String) -> Res<()> {
        if balance!(self.s.t.sru) <= 0 {
            return Ok(());
        }
        self.s.put(SruMove { id: uid(), date: d.into(), t: "s".into(), q: n as i64, motif: agree(&motif), obs: String::new() })
    }
    fn update(&mut self, v: Vec<Record>, f: impl Fn(&mut Record)) -> Res<()> {
        for mut r in v {
            f(&mut r);
            self.s.put(r)?;
        }
        Ok(())
    }
    fn produce(&mut self, a: &Value) -> Res<Value> {
        self.need("prod")?;
        let v = self.pick(a, &[st::ATTENTE], "Aucune carte en attente sélectionnée.")?;
        let (d, n, cos) = (date(a, "date"), v.len(), Self::names(&v));
        self.update(v, |r| {
            r.st = st::PRODUIT.into();
            r.dp = Some(d.clone());
        })?;
        self.consume(n, &d, format!("Production {n} carte(s)"))?;
        self.log("production", &cos, n as i64, format!("{n} carte(s) produite(s) le {}", fd(Some(&d))))?;
        Ok(json!({ "n": n }))
    }
    fn reject(&mut self, a: &Value) -> Res<Value> {
        self.need("rej")?;
        let v = self.pick(a, &[st::ATTENTE, st::PRODUIT], "Aucune carte sélectionnée.")?;
        let (d, n, cos) = (date(a, "date"), v.len(), Self::names(&v));
        let motif = or(os(a, "motif"), "Non précisé");
        let (action, obs) = (os(a, "action"), os(a, "obs"));
        self.update(v, |r| {
            r.st = st::REJETE.into();
            r.motif = Some(motif.clone());
            r.action = action.clone();
            r.date_rejet = Some(d.clone());
            r.obs = obs.clone();
        })?;
        self.consume(n, &d, format!("Rejet {n} carte(s) : {motif}"))?;
        self.log("rejet", &cos, n as i64, format!("{n} carte(s) rejetée(s) : {motif}"))?;
        Ok(json!({ "n": n }))
    }
    fn reprint(&mut self, a: &Value) -> Res<Value> {
        self.need("rej")?;
        let v = self.pick(a, &[st::REJETE], "Aucune carte rejetée sélectionnée.")?;
        let (d, n, cos, obs) = (date(a, "date"), v.len(), Self::names(&v), os(a, "obs"));
        self.update(v, |r| {
            r.st = st::EN_REIMP.into();
            r.date_reimp = Some(d.clone());
            r.obs_reimp = obs.clone();
        })?;
        self.log("rejet", &cos, n as i64, format!("{n} carte(s) en attente de réimpression"))?;
        Ok(json!({ "n": n }))
    }
    fn reprinted(&mut self, a: &Value) -> Res<Value> {
        self.need("rej")?;
        let v = self.pick(a, &[st::REJETE, st::EN_REIMP], "Aucune carte rejetée sélectionnée.")?;
        let (d, n, cos) = (date(a, "date"), v.len(), Self::names(&v));
        self.update(v, |r| {
            r.was_rejected = true;
            r.st = st::REIMPRIMI.into();
            r.dp = Some(d.clone());
            r.date_reimp = Some(d.clone());
        })?;
        self.consume(n, &d, format!("Réimpression {n} carte(s)"))?;
        self.log("production", &cos, n as i64, format!("{n} carte(s) réimprimée(s) le {}", fd(Some(&d))))?;
        Ok(json!({ "n": n }))
    }
    fn send(&mut self, a: &Value) -> Res<Value> {
        self.need("trans")?;
        let v = self.pick(a, &[st::PRODUIT, st::REIMPRIMI], "Aucune carte prête sélectionnée.")?;
        let recip = os(a, "recip").ok_or("Entrez le nom du réceptionnaire.")?;
        let (d, n, cos, obs) = (date(a, "date"), v.len(), Self::names(&v), os(a, "obs"));
        let mut per = BTreeMap::<String, i64>::new();
        for r in &v {
            *per.entry(r.co.clone()).or_default() += 1;
        }
        self.update(v, |r| {
            r.st = st::TRANSMIS.into();
            r.dt = Some(d.clone());
            r.recip = Some(recip.clone());
            r.obs_tr = obs.clone();
        })?;
        for (co, nb) in per {
            self.s.put(Delivery { id: uid(), date: d.clone(), co, nb, recip: recip.clone(), obs: obs.clone().unwrap_or_default(), created: chrono::Utc::now().to_rfc3339() })?;
        }
        self.log("transmission", &cos, n as i64, format!("{n} carte(s) transmise(s) à {recip} le {}", fd(Some(&d))))?;
        Ok(json!({ "n": n }))
    }
    fn dup_decide(&mut self, a: &Value) -> Res<Value> {
        self.need("dup")?;
        let yes = a["confirm"].as_bool().ok_or("Décision manquante.")?;
        let v = self.pick(a, &[st::DOUBLON], "Aucun doublon sélectionné.")?;
        let (n, cos) = (v.len(), Self::names(&v));
        let (motif, obs) = (or(os(a, "motif"), "Non précisé"), os(a, "obs"));
        self.update(v, |r| {
            r.dup_motif = Some(motif.clone());
            r.dup_obs = obs.clone();
            r.dup_decision = Some(if yes { "confirme" } else { "infirme" }.into());
            if !yes {
                r.was_doublon = true;
                r.dup_infirme = true;
                r.st = st::ATTENTE.into();
            }
        })?;
        if yes {
            self.log("rejet", &cos, n as i64, format!("{n} doublon(s) confirmé(s), exclus de la production"))?;
        } else {
            self.log("production", &cos, n as i64, format!("{n} doublon(s) infirmé(s), remis en production"))?;
        }
        Ok(json!({ "n": n }))
    }

    // ---------- stock ----------
    fn stock(&self) -> Value {
        let t = &self.s.t;
        macro_rules! moves { ($t:expr) => {{
            let mut v: Vec<_> = $t.values().collect();
            v.sort_by(|a, b| a.date.cmp(&b.date));
            let mut run = 0;
            let mut out: Vec<Value> = v.iter().map(|m| {
                run += if m.t == "e" { m.q } else { -m.q };
                let mut j = json!(m);
                j["after"] = json!(run);
                j
            }).collect();
            out.reverse();
            out.truncate(300);
            out
        }} }
        json!({
            "mg": {"now": balance!(t.mg), "in": flow!(t.mg, "e"), "out": flow!(t.mg, "s"), "moves": moves!(t.mg)},
            "sru": {"now": balance!(t.sru), "in": flow!(t.sru, "e"), "out": flow!(t.sru, "s"), "moves": moves!(t.sru)},
        })
    }
    fn stock_receive(&mut self, a: &Value) -> Res<Value> {
        self.need("stock")?;
        let q = qty(a)?;
        self.s.put(MgMove { id: uid(), date: date(a, "date"), t: "e".into(), q, motif: or(os(a, "motif"), "Réception fournisseur"), obs: s(a, "obs").into() })?;
        self.log("stock", "Moyens Généraux", q, format!("Réception de {} cartes", nn(q)))?;
        Ok(Value::Null)
    }
    fn stock_grant(&mut self, a: &Value) -> Res<Value> {
        self.need("stock")?;
        let q = qty(a)?;
        let left = balance!(self.s.t.mg);
        if q > left {
            return Err(format!("Stock des Moyens Généraux insuffisant : {} cartes disponibles.", nn(left)));
        }
        let (d, obs) = (date(a, "date"), s(a, "obs").to_string());
        self.s.put(MgMove { id: uid(), date: d.clone(), t: "s".into(), q, motif: "Dotation SRU".into(), obs: obs.clone() })?;
        self.s.put(SruMove { id: uid(), date: d, t: "e".into(), q, motif: "Dotation reçue de MG".into(), obs })?;
        self.log("stock", "SRU / MG", q, format!("Dotation de {} cartes au SRU", nn(q)))?;
        Ok(Value::Null)
    }
    fn stock_edit(&mut self, a: &Value) -> Res<Value> {
        self.need("stock")?;
        let (q, id) = (qty(a)?, s(a, "id"));
        macro_rules! edit { ($t:ident) => {{
            let mut m = self.s.t.$t.get(id).cloned().ok_or("Mouvement introuvable.")?;
            if stringify!($t) == "sru" && m.t != "e" {
                return Err("Les consommations sont automatiques.".into());
            }
            (m.q, m.date, m.motif, m.obs) = (q, date(a, "date"), s(a, "motif").into(), s(a, "obs").into());
            self.s.put(m)?;
        }} }
        if s(a, "src") == "mg" { edit!(mg) } else { edit!(sru) }
        self.log("stock", "--", q, "Mouvement de stock modifié".into())?;
        Ok(Value::Null)
    }
    fn stock_delete(&mut self, a: &Value) -> Res<Value> {
        self.need("stock")?;
        let id = s(a, "id").to_string();
        if s(a, "src") == "mg" {
            self.s.delete::<MgMove>(&id)?;
        } else {
            if self.s.t.sru.get(&id).is_some_and(|m| m.t != "e") {
                return Err("Les consommations sont automatiques.".into());
            }
            self.s.delete::<SruMove>(&id)?;
        }
        self.log("stock", "--", 0, "Mouvement de stock supprimé".into())?;
        Ok(Value::Null)
    }

    // ---------- imports ----------
    fn import_preview(&mut self, a: &Value) -> Res<Value> {
        self.need("prod")?;
        let name = s(a, "name");
        let rows = import::read(name, &bytes(a)?)?;
        if rows.is_empty() {
            return Err("Ce fichier ne contient aucun assuré.".into());
        }
        let refs: HashSet<String> = self.s.t.refs.values().map(|r| nrm(&r.nc)).collect();
        let known: HashSet<String> = self.s.t.records.values().filter(|r| r.st != st::DOUBLON).map(|r| nrm(&r.nc)).collect();
        let mut seen = HashSet::new();
        let dup: Vec<Option<&'static str>> = rows.iter().map(|r| {
            let k = nrm(&r.nc);
            if k.is_empty() { None }
            else if refs.contains(&k) { Some("Base de référence") }
            else if known.contains(&k) { Some("Lot précédent") }
            else if !seen.insert(k) { Some("Deux fois dans ce fichier") }
            else { None }
        }).collect();
        let co = import::company_of(name);
        let row = |i: usize| json!({"i": i, "nc": rows[i].nc, "nom": rows[i].nom, "prenom": rows[i].prenom, "why": dup[i]});
        let dups: Vec<Value> = (0..rows.len()).filter(|i| dup[*i].is_some()).map(row).collect();
        let news: Vec<Value> = (0..rows.len()).filter(|i| dup[*i].is_none()).take(50).map(row).collect();
        let out = json!({"co": co, "total": rows.len(), "fresh": rows.len() - dups.len(), "dups": dups, "sample": news});
        self.import = Some(PendingImport { co, rows, dup });
        Ok(out)
    }
    fn import_confirm(&mut self, a: &Value) -> Res<Value> {
        self.need("prod")?;
        // Gardé en mémoire tant que l'enregistrement n'a pas réussi.
        let (co, rows, dup) = {
            let p = self.import.as_ref().ok_or("Aucun import en cours.")?;
            (os(a, "co").unwrap_or_else(|| p.co.clone()), p.rows.clone(), p.dup.clone())
        };
        let keep: HashSet<u64> = a["dups"].as_array().map(|v| v.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
        let (total, mut dups) = (rows.len(), 0);
        for (i, r) in rows.into_iter().enumerate() {
            let why = dup[i].filter(|_| keep.contains(&(i as u64)));
            dups += why.is_some() as usize;
            self.s.put(Record { id: uid(), co: co.clone(), nc: r.nc, nom: r.nom, prenom: r.prenom, st: if why.is_some() { st::DOUBLON } else { st::ATTENTE }.into(), di: Some(today()), dup_source: why.map(String::from), ..Default::default() })?;
        }
        self.log("import", &co, total as i64, format!("{} nouveaux, {dups} doublon(s)", total - dups))?;
        self.import = None;
        Ok(json!({"co": co, "added": total - dups, "dups": dups}))
    }
    fn import_refs(&mut self, a: &Value) -> Res<Value> {
        self.need("base")?;
        let rows = import::read(s(a, "name"), &bytes(a)?)?;
        let mut known: HashSet<String> = self.s.t.refs.values().map(|r| nrm(&r.nc)).collect();
        let mut n = 0;
        for r in rows.into_iter().filter(|r| !r.nc.is_empty()) {
            if known.insert(nrm(&r.nc)) {
                self.s.put(RefRow { id: uid(), nc: r.nc, nom: r.nom, prenom: r.prenom, co: r.co })?;
                n += 1;
            }
        }
        self.log("base", "Base réf.", n, format!("{n} ligne(s) ajoutée(s) à la base de référence"))?;
        Ok(json!({ "added": n }))
    }

    // ---------- sauvegarde et fusion ----------
    #[allow(non_snake_case)]
    fn backup(&self) -> Backup {
        let t = &self.s.t;
        macro_rules! all { ($f:ident) => { t.$f.values().cloned().collect() } }
        Backup { records: all!(records), refBase: all!(refs), transmLog: all!(deliveries), history: all!(events), stockMG: Moves::new(all!(mg)), stockSRU: Moves::new(all!(sru)), stock: None }
    }
    fn replace_all(&mut self, b: Backup) -> Res<()> {
        self.s.replace(b.records)?;
        self.s.replace(b.refBase)?;
        self.s.replace(b.transmLog)?;
        self.s.replace(b.history)?;
        self.s.replace(b.stockMG.movements)?;
        self.s.replace(b.stockSRU.movements)
    }
    fn merge_preview(&mut self, a: &Value) -> Res<Value> {
        self.need_admin()?;
        let b = Backup::parse(&bytes(a)?)?;
        let t = &self.s.t;
        let conflicts: Vec<Value> = b.records.iter().filter_map(|r| {
            let l = t.records.get(&r.id)?;
            (l.st != r.st).then(|| json!({"id": r.id, "nc": r.nc, "nom": format!("{} {}", r.nom, r.prenom).trim(), "co": r.co, "here": l.st, "there": r.st}))
        }).collect();
        let fresh = b.records.iter().filter(|r| !t.records.contains_key(&r.id)).count();
        let out = json!({
            "conflicts": conflicts, "fresh": fresh,
            "here": {"records": t.records.len(), "deliveries": t.deliveries.len(), "mg": t.mg.len(), "sru": t.sru.len(), "history": t.events.len()},
            "there": {"records": b.records.len(), "deliveries": b.transmLog.len(), "mg": b.stockMG.movements.len(), "sru": b.stockSRU.movements.len(), "history": b.history.len()},
        });
        self.merge = Some((s(a, "name").to_string(), b));
        Ok(out)
    }
    fn merge_apply(&mut self, a: &Value) -> Res<Value> {
        self.need_admin()?;
        let (name, b) = self.merge.take().ok_or("Aucune fusion en cours.")?;
        let rank = |x: &str| st::ORDER.iter().position(|o| *o == x);
        let (mut fresh, mut solved) = (0, 0);
        for r in b.records {
            match self.s.t.records.get(&r.id) {
                None => {
                    fresh += 1;
                    self.s.put(r)?;
                }
                Some(l) if l.st != r.st => {
                    solved += 1;
                    let take = match a["choices"][&r.id].as_str().unwrap_or("recent") {
                        "there" => true,
                        "here" => false,
                        _ => rank(&r.st) > rank(&l.st),
                    };
                    if take {
                        self.s.put(r)?;
                    }
                }
                _ => {}
            }
        }
        let mut known: HashSet<String> = self.s.t.refs.values().map(|r| nrm(&r.nc)).collect();
        for r in b.refBase {
            if known.insert(nrm(&r.nc)) {
                self.s.put(r)?;
            }
        }
        macro_rules! add { ($v:expr, $t:ident) => { for x in $v { if !self.s.t.$t.contains_key(&x.id) { self.s.put(x)?; } } } }
        add!(b.transmLog, deliveries);
        add!(b.stockMG.movements, mg);
        add!(b.stockSRU.movements, sru);
        add!(b.history, events);
        self.log("production", "Fusion", fresh, format!("Fusion avec {name} : {fresh} nouveau(x), {solved} conflit(s) réglé(s)"))?;
        Ok(json!({"fresh": fresh, "solved": solved}))
    }
}
