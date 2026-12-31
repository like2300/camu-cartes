//! Les noms de champs JSON sont ceux de l'ancien programme HTML :
//! une ancienne sauvegarde se charge telle quelle.
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use serde_json::Value;

fn text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    })
}
fn opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    text(d).map(|s| if s.is_empty() { None } else { Some(s) })
}
fn int<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_i64().or(n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Value::String(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    })
}
fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(matches!(Value::deserialize(d)?, Value::Bool(true)))
}
fn no(b: &bool) -> bool {
    !b
}

pub trait Doc: Serialize + DeserializeOwned + Clone {
    const KIND: &'static str;
    fn id(&self) -> &str;
}
macro_rules! doc {
    ($t:ty, $k:literal) => {
        impl Doc for $t {
            const KIND: &'static str = $k;
            fn id(&self) -> &str {
                &self.id
            }
        }
    };
}

pub mod st {
    pub const ATTENTE: &str = "en_attente";
    pub const PRODUIT: &str = "produit";
    pub const REJETE: &str = "rejete";
    pub const EN_REIMP: &str = "en_reimp";
    pub const REIMPRIMI: &str = "reimprimi";
    pub const DOUBLON: &str = "doublon";
    pub const TRANSMIS: &str = "transmis";
    /// Ordre d'avancement, utilisé pour « le plus récent » lors d'une fusion.
    pub const ORDER: [&str; 7] = [ATTENTE, DOUBLON, REJETE, EN_REIMP, PRODUIT, REIMPRIMI, TRANSMIS];
    pub fn label(s: &str) -> &str {
        match s {
            ATTENTE => "En attente",
            PRODUIT => "Produit",
            REJETE => "Rejeté",
            EN_REIMP => "Réimp. en cours",
            REIMPRIMI => "Réimprimé",
            DOUBLON => "Doublon",
            TRANSMIS => "Transmis",
            o => o,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Record {
    #[serde(deserialize_with = "text")] pub id: String,
    #[serde(deserialize_with = "text")] pub co: String,
    #[serde(deserialize_with = "text")] pub nc: String,
    #[serde(deserialize_with = "text")] pub nom: String,
    #[serde(deserialize_with = "text")] pub prenom: String,
    #[serde(deserialize_with = "text")] pub st: String,
    #[serde(deserialize_with = "opt")] pub di: Option<String>,
    #[serde(deserialize_with = "opt")] pub dp: Option<String>,
    #[serde(deserialize_with = "opt")] pub dt: Option<String>,
    #[serde(deserialize_with = "opt")] pub recip: Option<String>,
    #[serde(deserialize_with = "opt")] pub motif: Option<String>,
    #[serde(deserialize_with = "opt")] pub action: Option<String>,
    #[serde(deserialize_with = "opt")] pub obs: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub date_rejet: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub date_reimp: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub obs_reimp: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub obs_tr: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub dup_source: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub dup_motif: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub dup_obs: Option<String>,
    #[serde(deserialize_with = "opt", skip_serializing_if = "Option::is_none")] pub dup_decision: Option<String>,
    #[serde(deserialize_with = "flag", skip_serializing_if = "no")] pub was_rejected: bool,
    #[serde(deserialize_with = "flag", skip_serializing_if = "no")] pub was_doublon: bool,
    #[serde(deserialize_with = "flag", skip_serializing_if = "no")] pub dup_infirme: bool,
}
impl Record {
    pub fn is_done(&self) -> bool {
        [st::PRODUIT, st::TRANSMIS, st::REIMPRIMI].contains(&self.st.as_str())
    }
    pub fn ever_rejected(&self) -> bool {
        [st::REJETE, st::EN_REIMP, st::REIMPRIMI].contains(&self.st.as_str()) || self.was_rejected
    }
    pub fn dup_pending(&self) -> bool {
        self.st == st::DOUBLON && self.dup_decision.is_none()
    }
    pub fn dup_confirmed(&self) -> bool {
        self.st == st::DOUBLON && self.dup_decision.as_deref() == Some("confirme")
    }
    pub fn dup_cleared(&self) -> bool {
        self.was_doublon && self.dup_decision.as_deref() == Some("infirme")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct RefRow {
    #[serde(deserialize_with = "text")] pub id: String,
    #[serde(deserialize_with = "text")] pub nc: String,
    #[serde(deserialize_with = "text")] pub nom: String,
    #[serde(deserialize_with = "text")] pub prenom: String,
    #[serde(deserialize_with = "text")] pub co: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Delivery {
    #[serde(deserialize_with = "text")] pub id: String,
    #[serde(deserialize_with = "text")] pub date: String,
    #[serde(deserialize_with = "text")] pub co: String,
    #[serde(deserialize_with = "int")] pub nb: i64,
    #[serde(deserialize_with = "text")] pub recip: String,
    #[serde(deserialize_with = "text")] pub obs: String,
    #[serde(deserialize_with = "text")] pub created: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Event {
    #[serde(deserialize_with = "text")] pub id: String,
    #[serde(deserialize_with = "text")] pub date: String,
    #[serde(rename = "type", deserialize_with = "text")] pub kind: String,
    #[serde(deserialize_with = "text")] pub company: String,
    #[serde(deserialize_with = "int")] pub nb: i64,
    #[serde(deserialize_with = "text")] pub detail: String,
    /// Auteur de l'action (absent des anciennes sauvegardes).
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")] pub by: String,
}

macro_rules! movement {
    ($n:ident) => {
        #[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
        #[serde(default)]
        pub struct $n {
            #[serde(deserialize_with = "text")] pub id: String,
            #[serde(deserialize_with = "text")] pub date: String,
            /// « e » = entrée, « s » = sortie
            #[serde(deserialize_with = "text")] pub t: String,
            #[serde(deserialize_with = "int")] pub q: i64,
            #[serde(deserialize_with = "text")] pub motif: String,
            #[serde(deserialize_with = "text")] pub obs: String,
        }
    };
}
movement!(MgMove);
movement!(SruMove);

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct User {
    pub id: String,
    pub name: String,
    pub role: String,
    pub perms: Vec<String>,
    /// Empreinte Argon2id du code PIN.
    pub pin: String,
}
impl User {
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }
    pub fn can(&self, tab: &str) -> bool {
        self.is_admin() || self.perms.iter().any(|p| p == tab)
    }
}

doc!(Record, "record");
doc!(RefRow, "ref");
doc!(Delivery, "delivery");
doc!(Event, "event");
doc!(MgMove, "mg");
doc!(SruMove, "sru");
doc!(User, "user");

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Moves<T> {
    pub movements: Vec<T>,
}
impl<T> Moves<T> {
    pub fn new(movements: Vec<T>) -> Self {
        Moves { movements }
    }
}

/// Fichier de sauvegarde (.json), compatible avec l'ancien programme.
#[derive(Serialize, Deserialize, Default)]
#[serde(default, bound(deserialize = ""))]
#[allow(non_snake_case)]
pub struct Backup {
    pub records: Vec<Record>,
    pub refBase: Vec<RefRow>,
    pub transmLog: Vec<Delivery>,
    pub history: Vec<Event>,
    pub stockMG: Moves<MgMove>,
    pub stockSRU: Moves<SruMove>,
    /// Très anciennes versions : un seul stock.
    #[serde(skip_serializing)]
    pub stock: Option<Moves<MgMove>>,
}
impl Backup {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let v: Value = serde_json::from_slice(bytes).map_err(|_| "Ce fichier n'est pas une sauvegarde lisible.".to_string())?;
        if v.get("records").and_then(Value::as_array).is_none() {
            return Err("Ce fichier n'est pas une sauvegarde CAMU.".into());
        }
        let mut b: Backup = serde_json::from_value(v).map_err(|e| format!("Sauvegarde illisible : {e}"))?;
        if b.stockMG.movements.is_empty() {
            if let Some(old) = b.stock.take() {
                b.stockMG = old;
            }
        }
        // Un identifiant vide écraserait les autres lignes.
        macro_rules! ids { ($($v:expr),*) => { $(for x in $v.iter_mut() { if x.id.is_empty() { x.id = crate::util::uid(); } })* } }
        ids!(b.records, b.refBase, b.transmLog, b.history, b.stockMG.movements, b.stockSRU.movements);
        Ok(b)
    }
}
