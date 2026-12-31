//! Données en mémoire, doublées dans SQLite. Chaque ligne porte une horloge
//! (ts, dev) : à la synchronisation, la version la plus récente gagne.
use crate::{model::*, util, Res};
use indexmap::IndexMap;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub type Table<T> = IndexMap<String, T>;

#[derive(Default)]
pub struct Tables {
    pub records: Table<Record>,
    pub refs: Table<RefRow>,
    pub deliveries: Table<Delivery>,
    pub events: Table<Event>,
    pub mg: Table<MgMove>,
    pub sru: Table<SruMove>,
    pub users: Table<User>,
}

pub trait Slot: Doc {
    fn table(t: &mut Tables) -> &mut Table<Self>;
}
macro_rules! slot { ($($t:ty => $f:ident),*) => { $(impl Slot for $t { fn table(t: &mut Tables) -> &mut Table<Self> { &mut t.$f } })* } }
slot!(Record => records, RefRow => refs, Delivery => deliveries, Event => events, MgMove => mg, SruMove => sru, User => users);

pub struct RawDoc {
    pub kind: String,
    pub id: String,
    pub json: String,
    pub ts: i64,
    pub dev: String,
    pub deleted: bool,
}

pub struct Store {
    con: Connection,
    pub t: Tables,
    pub dev: String,
    last_ts: i64,
    mark: u64,
}

fn e(err: rusqlite::Error) -> String {
    format!("Base locale : {err}")
}

impl Store {
    pub fn open(path: &Path) -> Res<Self> {
        Self::init(Connection::open(path).map_err(e)?)
    }
    pub fn memory() -> Res<Self> {
        Self::init(Connection::open_in_memory().map_err(e)?)
    }
    fn init(con: Connection) -> Res<Self> {
        con.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS docs(
               n INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, id TEXT NOT NULL, json TEXT NOT NULL,
               ts INTEGER NOT NULL, dev TEXT NOT NULL, deleted INTEGER NOT NULL DEFAULT 0, dirty INTEGER NOT NULL DEFAULT 1,
               UNIQUE(kind,id));
             CREATE INDEX IF NOT EXISTS docs_dirty ON docs(dirty) WHERE dirty=1;
             CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);",
        )
        .map_err(e)?;
        let mut s = Store { con, t: Tables::default(), dev: String::new(), last_ts: 0, mark: 0 };
        s.dev = match s.meta("dev")? {
            Some(d) => d,
            None => {
                let d = util::hex(&util::random::<8>());
                s.set_meta("dev", Some(&d))?;
                d
            }
        };
        s.reload()?;
        Ok(s)
    }

    pub fn reload(&mut self) -> Res<()> {
        let mut t = Tables::default();
        {
            let mut q = self.con.prepare("SELECT kind,json FROM docs WHERE deleted=0 ORDER BY n").map_err(e)?;
            let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(e)?;
            for row in rows {
                let (kind, json) = row.map_err(e)?;
                put_raw(&mut t, &kind, &json)?;
            }
        }
        self.last_ts = self.con.query_row("SELECT COALESCE(MAX(ts),0) FROM docs", [], |r| r.get(0)).map_err(e)?;
        self.t = t;
        Ok(())
    }

    pub fn begin(&mut self) -> Res<()> {
        self.mark = self.con.total_changes();
        self.con.execute_batch("BEGIN IMMEDIATE").map_err(e)
    }
    pub fn commit(&self) -> Res<()> {
        self.con.execute_batch("COMMIT").map_err(e)
    }
    pub fn rollback(&mut self) {
        let touched = self.con.total_changes() != self.mark;
        let _ = self.con.execute_batch("ROLLBACK");
        if touched {
            let _ = self.reload();
        }
    }

    fn tick(&mut self) -> i64 {
        self.last_ts = util::now_ms().max(self.last_ts + 1);
        self.last_ts
    }

    pub fn put<T: Slot>(&mut self, v: T) -> Res<()> {
        let ts = self.tick();
        let json = serde_json::to_string(&v).map_err(|x| x.to_string())?;
        self.con
            .prepare_cached(
                "INSERT INTO docs(kind,id,json,ts,dev) VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(kind,id) DO UPDATE SET json=excluded.json,ts=excluded.ts,dev=excluded.dev,deleted=0,dirty=1",
            )
            .and_then(|mut q| q.execute(params![T::KIND, v.id(), json, ts, self.dev]))
            .map_err(e)?;
        T::table(&mut self.t).insert(v.id().to_string(), v);
        Ok(())
    }

    pub fn delete<T: Slot>(&mut self, id: &str) -> Res<bool> {
        if !T::table(&mut self.t).contains_key(id) {
            return Ok(false);
        }
        self.tombstone(T::KIND, id)?;
        T::table(&mut self.t).shift_remove(id);
        Ok(true)
    }

    fn tombstone(&mut self, kind: &str, id: &str) -> Res<()> {
        let ts = self.tick();
        self.con
            .prepare_cached("UPDATE docs SET json='null',ts=?3,dev=?4,deleted=1,dirty=1 WHERE kind=?1 AND id=?2")
            .and_then(|mut q| q.execute(params![kind, id, ts, self.dev]))
            .map_err(e)?;
        Ok(())
    }

    /// Remplace une table entière ; les lignes absentes sont supprimées.
    pub fn replace<T: Slot>(&mut self, rows: Vec<T>) -> Res<()> {
        let old: Vec<String> = T::table(&mut self.t).keys().cloned().collect();
        let keep: std::collections::HashSet<&str> = rows.iter().map(|r| r.id()).collect();
        for id in old.iter().filter(|i| !keep.contains(i.as_str())) {
            self.tombstone(T::KIND, id)?;
        }
        T::table(&mut self.t).clear();
        for r in rows {
            self.put(r)?;
        }
        Ok(())
    }

    pub fn meta(&self, k: &str) -> Res<Option<String>> {
        self.con.query_row("SELECT v FROM meta WHERE k=?1", [k], |r| r.get(0)).optional().map_err(e)
    }
    pub fn set_meta(&self, k: &str, v: Option<&str>) -> Res<()> {
        match v {
            Some(v) => self.con.execute("INSERT INTO meta VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [k, v]),
            None => self.con.execute("DELETE FROM meta WHERE k=?1", [k]),
        }
        .map(|_| ())
        .map_err(e)
    }

    // --- synchronisation ---
    pub fn dirty_count(&self) -> Res<i64> {
        self.con.query_row("SELECT COUNT(*) FROM docs WHERE dirty=1", [], |r| r.get(0)).map_err(e)
    }
    pub fn mark_all_dirty(&self) -> Res<()> {
        self.con.execute("UPDATE docs SET dirty=1", []).map(|_| ()).map_err(e)
    }
    pub fn dirty(&self, limit: usize) -> Res<Vec<RawDoc>> {
        let mut q = self.con.prepare_cached("SELECT kind,id,json,ts,dev,deleted FROM docs WHERE dirty=1 ORDER BY n LIMIT ?1").map_err(e)?;
        let v = q
            .query_map([limit as i64], |r| {
                Ok(RawDoc { kind: r.get(0)?, id: r.get(1)?, json: r.get(2)?, ts: r.get(3)?, dev: r.get(4)?, deleted: r.get(5)? })
            })
            .and_then(|m| m.collect())
            .map_err(e);
        v
    }
    /// Ne nettoie que la version envoyée : une modification faite entre-temps reste à envoyer.
    pub fn mark_clean(&self, docs: &[RawDoc]) -> Res<()> {
        let mut q = self.con.prepare_cached("UPDATE docs SET dirty=0 WHERE kind=?1 AND id=?2 AND ts=?3 AND dev=?4").map_err(e)?;
        for d in docs {
            q.execute(params![d.kind, d.id, d.ts, d.dev]).map_err(e)?;
        }
        Ok(())
    }
    /// Applique une version reçue si elle est plus récente que la nôtre.
    pub fn apply_remote(&mut self, d: &RawDoc) -> Res<bool> {
        let cur: Option<(i64, String)> = self
            .con
            .prepare_cached("SELECT ts,dev FROM docs WHERE kind=?1 AND id=?2")
            .and_then(|mut q| q.query_row([&d.kind, &d.id], |r| Ok((r.get(0)?, r.get(1)?))).optional())
            .map_err(e)?;
        if let Some((ts, dev)) = cur {
            if (d.ts, d.dev.as_str()) <= (ts, dev.as_str()) {
                return Ok(false);
            }
        }
        if d.deleted {
            del_raw(&mut self.t, &d.kind, &d.id);
        } else {
            put_raw(&mut self.t, &d.kind, &d.json)?;
        }
        self.con
            .prepare_cached(
                "INSERT INTO docs(kind,id,json,ts,dev,deleted,dirty) VALUES(?1,?2,?3,?4,?5,?6,0)
                 ON CONFLICT(kind,id) DO UPDATE SET json=excluded.json,ts=excluded.ts,dev=excluded.dev,deleted=excluded.deleted,dirty=0",
            )
            .and_then(|mut q| q.execute(params![d.kind, d.id, d.json, d.ts, d.dev, d.deleted]))
            .map_err(e)?;
        self.last_ts = self.last_ts.max(d.ts);
        Ok(true)
    }
}

fn put_one<T: Slot>(t: &mut Tables, json: &str) -> Res<()> {
    let v: T = serde_json::from_str(json).map_err(|x| format!("Ligne illisible : {x}"))?;
    T::table(t).insert(v.id().to_string(), v);
    Ok(())
}
fn put_raw(t: &mut Tables, kind: &str, json: &str) -> Res<()> {
    match kind {
        Record::KIND => put_one::<Record>(t, json),
        RefRow::KIND => put_one::<RefRow>(t, json),
        Delivery::KIND => put_one::<Delivery>(t, json),
        Event::KIND => put_one::<Event>(t, json),
        MgMove::KIND => put_one::<MgMove>(t, json),
        SruMove::KIND => put_one::<SruMove>(t, json),
        User::KIND => put_one::<User>(t, json),
        _ => Ok(()), // type d'une version future : conservé sans être affiché
    }
}
fn del_raw(t: &mut Tables, kind: &str, id: &str) {
    match kind {
        Record::KIND => drop(t.records.shift_remove(id)),
        RefRow::KIND => drop(t.refs.shift_remove(id)),
        Delivery::KIND => drop(t.deliveries.shift_remove(id)),
        Event::KIND => drop(t.events.shift_remove(id)),
        MgMove::KIND => drop(t.mg.shift_remove(id)),
        SruMove::KIND => drop(t.sru.shift_remove(id)),
        User::KIND => drop(t.users.shift_remove(id)),
        _ => {}
    }
}
