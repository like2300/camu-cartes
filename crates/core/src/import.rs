//! Lecture des fichiers Excel / CSV fournis par les entreprises.
use crate::{util::nrm, Res};
use calamine::{Data, Reader};
use std::io::Cursor;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Row {
    pub nc: String,
    pub nom: String,
    pub prenom: String,
    pub co: String,
}

fn cell(d: &Data) -> String {
    match d {
        // Excel stocke souvent le numéro CAMU comme un nombre : pas de « .0 » ni d'exposant.
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        d => d.to_string().trim().to_string(),
    }
}

fn is_csv(name: &str) -> bool {
    name.to_lowercase().ends_with(".csv")
}

pub fn company_of(file: &str) -> String {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let low = base.to_lowercase();
    let cut = [".xlsx", ".xls", ".csv"].iter().find(|x| low.ends_with(*x)).map_or(0, |x| x.len());
    base[..base.len() - cut].trim().to_string()
}

fn grid(name: &str, bytes: &[u8]) -> Res<Vec<Vec<String>>> {
    if is_csv(name) {
        let text = match std::str::from_utf8(bytes) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            Err(_) => bytes.iter().map(|b| *b as char).collect(), // Excel français : Latin-1
        };
        let first = text.lines().next().unwrap_or("");
        let sep = [b';', b'\t', b','].into_iter().max_by_key(|s| first.bytes().filter(|b| b == s).count()).unwrap_or(b',');
        let mut r = csv::ReaderBuilder::new().delimiter(sep).has_headers(false).flexible(true).from_reader(text.as_bytes());
        return r
            .records()
            .map(|l| l.map(|l| l.iter().map(|c| c.trim().to_string()).collect()).map_err(|e| format!("Fichier CSV illisible : {e}")))
            .collect();
    }
    let mut wb = calamine::open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|_| "Ce fichier Excel est illisible.".to_string())?;
    let sheet = wb.worksheet_range_at(0).ok_or("Le fichier Excel est vide.")?.map_err(|e| format!("Feuille illisible : {e}"))?;
    Ok(sheet.rows().map(|r| r.iter().map(cell).collect()).collect())
}

pub fn read(name: &str, bytes: &[u8]) -> Res<Vec<Row>> {
    let g = grid(name, bytes)?;
    // L'en-tête peut être précédé d'un titre : on cherche dans les 15 premières lignes.
    let find = |h: &[String]| {
        let h: Vec<String> = h.iter().map(|c| nrm(c)).collect();
        let nc = h
            .iter()
            .position(|c| c.contains("CAMU"))
            .or_else(|| h.iter().position(|c| c == "NUMERO" || c == "NUM"));
        let nom = h.iter().position(|c| c == "NOM" || c == "NOMS");
        let pre = h.iter().position(|c| c == "PRENOM" || c == "PRENOMS");
        let co = h.iter().position(|c| c.contains("ENTR") || c == "COMPANY");
        let filled = h.iter().filter(|c| !c.is_empty()).count();
        // Une seule cellule remplie sur une ligne large, c'est un titre.
        (nom.is_some() || nc.is_some() && (filled > 1 || h.len() == 1)).then_some((nc, nom, pre, co))
    };
    let (i, (nc, nom, pre, co)) = g
        .iter()
        .take(15)
        .enumerate()
        .find_map(|(i, h)| find(h).map(|c| (i, c)))
        .ok_or("Colonnes introuvables. Le fichier doit avoir : Numéro CAMU, Nom, Prénom.")?;
    let get = |r: &[String], c: Option<usize>| c.and_then(|c| r.get(c)).cloned().unwrap_or_default();
    Ok(g[i + 1..]
        .iter()
        .map(|r| Row { nc: get(r, nc), nom: get(r, nom), prenom: get(r, pre), co: get(r, co) })
        .filter(|r| !r.nc.is_empty() || !r.nom.is_empty())
        .collect())
}
