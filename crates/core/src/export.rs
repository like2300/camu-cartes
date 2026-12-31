//! Exports Excel, rapport Word et guide.
use crate::{docx::{Doc as Word, Style, GREEN, GREY, NAVY}, model::*, store::Tables, util::*, Res};
use rust_xlsxwriter::{Color, Format, Workbook};

const COLS: [&str; 12] = ["N° CAMU", "Nom", "Prénom", "Entreprise", "Statut", "Date import", "Date production", "Date transmission", "Réceptionnaire", "Motif rejet", "Action rejet", "Observations"];

fn o(s: &Option<String>) -> String {
    s.clone().unwrap_or_default()
}
fn rec_row(r: &Record) -> Vec<String> {
    vec![r.nc.clone(), r.nom.clone(), r.prenom.clone(), r.co.clone(), st::label(&r.st).into(), o(&r.di), o(&r.dp), o(&r.dt), o(&r.recip), o(&r.motif), o(&r.action), o(&r.obs)]
}

/// `num` : colonnes à écrire comme nombres.
fn sheet(wb: &mut Workbook, name: &str, cols: &[&str], num: &[usize], rows: impl Iterator<Item = Vec<String>>) -> Res<()> {
    let x = |e: rust_xlsxwriter::XlsxError| format!("Export Excel : {e}");
    let head = Format::new().set_bold().set_font_color(Color::White).set_background_color(Color::RGB(0x1F3864));
    let ws = wb.add_worksheet().set_name(name).map_err(x)?;
    let mut width: Vec<usize> = cols.iter().map(|c| c.chars().count()).collect();
    for (c, t) in cols.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *t, &head).map_err(x)?;
    }
    let mut last = 0;
    for (i, row) in rows.enumerate() {
        last = i as u32 + 1;
        for (c, v) in row.iter().enumerate() {
            match v.parse::<f64>() {
                Ok(n) if num.contains(&c) => ws.write_number(last, c as u16, n).map_err(x)?,
                _ => ws.write_string(last, c as u16, v).map_err(x)?,
            };
            width[c] = width[c].max(v.chars().count());
        }
    }
    for (c, w) in width.iter().enumerate() {
        ws.set_column_width(c as u16, (*w as f64 + 3.0).min(48.0)).map_err(x)?;
    }
    ws.set_freeze_panes(1, 0).map_err(x)?;
    ws.autofilter(0, 0, last.max(1), cols.len() as u16 - 1).map_err(x)?;
    Ok(())
}

pub fn base_xlsx(recs: &[&Record]) -> Res<Vec<u8>> {
    let mut wb = Workbook::new();
    sheet(&mut wb, "Base assurés", &COLS, &[], recs.iter().map(|r| rec_row(r)))?;
    wb.save_to_buffer().map_err(|e| e.to_string())
}

pub fn all_xlsx(t: &Tables) -> Res<Vec<u8>> {
    let mut wb = Workbook::new();
    let w = &mut wb;
    sheet(w, "Base individuelle", &COLS, &[], t.records.values().map(rec_row))?;
    for (name, s) in [("Rejets", st::REJETE), ("Doublons", st::DOUBLON), ("Transmissions", st::TRANSMIS), ("Réimprimés", st::REIMPRIMI)] {
        if t.records.values().any(|r| r.st == s) {
            sheet(w, name, &COLS, &[], t.records.values().filter(|r| r.st == s).map(rec_row))?;
        }
    }
    if !t.deliveries.is_empty() {
        sheet(w, "Registre livraisons", &["Entreprise", "Nb cartes", "Date livraison", "Réceptionnaire", "Observations"], &[1],
            t.deliveries.values().map(|d| vec![d.co.clone(), d.nb.to_string(), d.date.clone(), d.recip.clone(), d.obs.clone()]))?;
    }
    if !t.refs.is_empty() {
        sheet(w, "Base référence", &COLS[..4], &[], t.refs.values().map(|r| vec![r.nc.clone(), r.nom.clone(), r.prenom.clone(), r.co.clone()]))?;
    }
    let sc = ["Date", "Type", "Quantité", "Motif", "Observations"];
    if !t.mg.is_empty() {
        sheet(w, "Stock MG", &sc, &[2], t.mg.values().map(|m| vec![m.date.clone(), if m.t == "e" { "Réception" } else { "Dotation SRU" }.into(), m.q.to_string(), m.motif.clone(), m.obs.clone()]))?;
    }
    if !t.sru.is_empty() {
        sheet(w, "Stock SRU", &sc, &[2], t.sru.values().map(|m| vec![m.date.clone(), if m.t == "e" { "Dotation reçue" } else { "Consommation" }.into(), m.q.to_string(), m.motif.clone(), m.obs.clone()]))?;
    }
    if !t.events.is_empty() {
        sheet(w, "Historique", &["Date", "Type", "Entreprise", "Nb", "Détail", "Par"], &[3],
            t.events.values().map(|h| vec![h.date.clone(), h.kind.clone(), h.company.clone(), h.nb.to_string(), h.detail.clone(), h.by.clone()]))?;
    }
    wb.save_to_buffer().map_err(|e| e.to_string())
}

pub struct ReportOpts {
    pub date: String,
    pub period: String,
    pub cos: Vec<String>,
    pub author: String,
    pub obs: String,
}

fn v(c: &[&str]) -> Vec<String> {
    c.iter().map(|s| s.to_string()).collect()
}
fn dash(s: &str) -> String {
    if s.is_empty() { "--".into() } else { s.into() }
}

/// Début de la période couverte (fin = date du rapport).
fn period_start(o: &ReportOpts) -> Option<String> {
    use chrono::Datelike;
    let d = parse_date(&o.date)?;
    match o.period.as_str() {
        "jour" => Some(d),
        "semaine" => Some(d - chrono::Days::new(d.weekday().num_days_from_monday() as u64)),
        "mois" => d.with_day(1),
        _ => None,
    }
    .map(|d| d.to_string())
}

pub fn report(t: &Tables, op: &ReportOpts) -> Res<Vec<u8>> {
    let from = period_start(op);
    let within = |d: &str| from.as_ref().is_none_or(|f| d >= f.as_str() && d <= op.date.as_str());
    let co_ok = |c: &str| op.cos.is_empty() || op.cos.iter().any(|x| x == c);
    // Une carte est dans la période si une étape a eu lieu pendant celle-ci.
    let recs: Vec<&Record> = t.records.values()
        .filter(|r| co_ok(&r.co) && (from.is_none() || [&r.di, &r.dp, &r.dt, &r.date_rejet, &r.date_reimp].iter().any(|d| d.as_deref().is_some_and(within))))
        .collect();
    let n = |f: &dyn Fn(&&Record) -> bool| recs.iter().copied().filter(|r| f(r)).count();
    let total = recs.len();
    let prod = n(&|r| r.is_done());
    let att = n(&|r| r.st == st::ATTENTE);
    let rej = n(&|r| r.st == st::REJETE);
    let rej_all = n(&|r| r.ever_rejected());
    let reimp = n(&|r| (r.st == st::REIMPRIMI || r.was_rejected) && r.date_reimp.is_some());
    let dup_wait = n(&|r| r.dup_pending());
    let dup_all = n(&|r| r.st == st::DOUBLON || r.was_doublon);
    let dup_yes = n(&|r| r.dup_confirmed());
    let dup_no = n(&|r| r.dup_cleared());
    let sent = n(&|r| r.st == st::TRANSMIS);
    let sum = |it: Vec<(&str, i64)>, k: &str| it.iter().filter(|m| m.0 == k).map(|m| m.1).sum::<i64>();
    let mg: Vec<(&str, i64)> = t.mg.values().map(|m| (m.t.as_str(), m.q)).collect();
    let sru: Vec<(&str, i64)> = t.sru.values().map(|m| (m.t.as_str(), m.q)).collect();
    let (mg_in, mg_out, sru_in, sru_out) = (sum(mg.clone(), "e"), sum(mg, "s"), sum(sru.clone(), "e"), sum(sru, "s"));
    let (stk, stk_mg) = (sru_in - sru_out, mg_in - mg_out);
    let conso = pct(sru_out.max(0) as usize, sru_in.max(0) as usize);
    let (tx_prod, tx_rej, tx_sent) = (pct(prod, total), pct(rej_all, total), pct(sent, prod));
    let i = |x: usize| nn(x as i64);
    let short = stk < att as i64 && att > 0;
    let when = fd_long(Some(&op.date));

    let mut d = Word::default();
    let c = Style { center: true, ..Default::default() };
    d.p("CAISSE D’ASSURANCE MALADIE UNIVERSELLE", Style { bold: true, size: 28, color: NAVY, before: 1200, ..c });
    d.p("Service Relation Users / DSI", Style { color: GREY, ..c });
    d.p("RAPPORT DE PRODUCTION DES CARTES DE SANTÉ", Style { bold: true, size: 36, color: GREEN, before: 300, ..c });
    d.p(&format!("Situation au {when}{}", if op.cos.len() == 1 { format!(" – Entreprise : {}", op.cos[0]) } else { String::new() }), Style { bold: true, size: 24, color: NAVY, ..c });
    if let Some(f) = &from {
        d.p(&format!("Période : du {} au {}", fd(Some(f)), fd(Some(&op.date))), Style { color: GREY, ..c });
    }
    d.p(&format!("Rédigé par : {}", op.author), Style { italic: true, color: GREY, ..c });
    d.p(&format!("Date d’édition : {}", fd_long(Some(&today()))), Style { italic: true, color: GREY, ..c });
    d.page();

    d.h("1. Résumé exécutif", 1);
    if !op.obs.is_empty() {
        d.note(&op.obs);
    }
    d.table(&[3500, 1800, 4300], &[
        v(&["Indicateur", "Valeur", "Commentaire"]),
        v(&["Total assurés reçus", &i(total), "Ensemble des lots importés"]),
        v(&["Cartes produites", &i(prod), &format!("{tx_prod} % du total")]),
        v(&["Cartes en attente", &i(att), "À traiter en priorité"]),
        v(&["Rejets au total", &i(rej_all), &format!("{rej} en cours, {reimp} réimprimés")]),
        v(&["Doublons détectés", &i(dup_all), &format!("{dup_yes} confirmés, {dup_no} infirmés, {dup_wait} à décider")]),
        v(&["Cartes transmises", &i(sent), &format!("{tx_sent} % des cartes produites")]),
        v(&["Stock SRU disponible", &nn(stk), &format!("{conso} % du stock doté est consommé")]),
        v(&["Stock Moyens Généraux", &nn(stk_mg), "Réserve centrale disponible"]),
    ]);
    if total == 0 {
        d.note("Aucune donnée disponible pour ce choix.");
    } else {
        let mut s = format!("Au {when}, {} assuré(s) ont été reçus. Le taux de production atteint {tx_prod} %, ce qui {}", i(total),
            if tx_prod >= 80 { "traduit une bonne avancée." } else if tx_prod >= 50 { "demande une accélération." } else { "indique un démarrage en cours." });
        if rej_all > 0 {
            s += &format!(" Le taux de rejet est de {tx_rej} %.");
        }
        if short {
            s += &format!(" ATTENTION : le stock SRU ({}) ne couvre pas les {} cartes en attente.", nn(stk), i(att));
        }
        d.note(&s);
    }

    d.h("2. Progression par entreprise", 1);
    let mut cos: Vec<&str> = recs.iter().map(|r| r.co.as_str()).collect();
    cos.sort_unstable();
    cos.dedup();
    let mut rows = vec![v(&["Entreprise", "Total", "Produits", "En attente", "Rejetés", "Transmis"])];
    let mut top = ("", 0);
    for co in &cos {
        let k = |f: &dyn Fn(&&Record) -> bool| i(recs.iter().copied().filter(|r| r.co == *co && f(r)).count());
        let all = recs.iter().filter(|r| r.co == *co).count();
        if all > top.1 {
            top = (co, all);
        }
        rows.push(v(&[co, &i(all), &k(&|r| r.is_done()), &k(&|r| r.st == st::ATTENTE), &k(&|r| r.st == st::REJETE), &k(&|r| r.st == st::TRANSMIS)]));
    }
    d.table(&[3600, 1200, 1200, 1200, 1200, 1200], &rows);
    if !cos.is_empty() {
        d.note(&format!("La production est répartie sur {} entreprise(s). Le lot le plus important est {} avec {} assuré(s).", cos.len(), top.0, i(top.1)));
    }

    d.h("3. Registre des rejets", 1);
    let rejs: Vec<&&Record> = recs.iter().filter(|r| r.ever_rejected()).collect();
    if rejs.is_empty() {
        d.note("Aucun rejet enregistré.");
    } else {
        d.h("3.1. Synthèse", 2);
        d.table(&[5600, 4000], &[
            v(&["Indicateur", "Valeur"]),
            v(&["Total des rejets", &i(rej_all)]),
            v(&["Rejets en cours de traitement", &i(rej)]),
            v(&["Cartes réimprimées après rejet", &i(reimp)]),
            v(&["Taux de rejet global", &format!("{tx_rej} %")]),
        ]);
        d.h("3.2. Registre nominatif", 2);
        let mut rows = vec![v(&["N° CAMU", "Nom", "Entreprise", "Date rejet", "Motif", "Action", "Statut"])];
        let mut motifs = std::collections::BTreeMap::<&str, usize>::new();
        for r in &rejs {
            *motifs.entry(r.motif.as_deref().unwrap_or("Non précisé")).or_default() += 1;
            rows.push(vec![dash(&r.nc), dash(&format!("{} {}", r.nom, r.prenom).trim()), r.co.clone(), fd(r.date_rejet.as_deref()), dash(&o(&r.motif)), dash(&o(&r.action)), st::label(&r.st).into()]);
        }
        d.table(&[1500, 1800, 1500, 1100, 1500, 1200, 1000], &rows);
        let top = motifs.iter().max_by_key(|m| m.1).unwrap();
        d.note(&format!("{} rejet(s), soit {tx_rej} % des assurés reçus. Le motif le plus fréquent est « {} » ({} cas). {}", i(rej_all), top.0, top.1,
            if tx_rej <= 5 { "Taux acceptable." } else if tx_rej <= 15 { "Vigilance recommandée." } else { "Taux élevé : le processus est à revoir." }));
    }

    d.h("4. Registre des transmissions", 1);
    let del: Vec<&Delivery> = t.deliveries.values().filter(|x| co_ok(&x.co) && within(&x.date)).collect();
    if del.is_empty() {
        d.note("Aucune transmission effectuée.");
    } else {
        let mut rows = vec![v(&["Entreprise", "Nb cartes", "Date livraison", "Réceptionnaire", "Observations"])];
        rows.extend(del.iter().map(|x| vec![x.co.clone(), nn(x.nb), fd(Some(&x.date)), dash(&x.recip), dash(&x.obs)]));
        d.table(&[2600, 1200, 1500, 2300, 2000], &rows);
        d.note(&format!("{} livraison(s) pour un total de {} cartes.", del.len(), nn(del.iter().map(|x| x.nb).sum())));
    }

    d.h("5. Doublons détectés", 1);
    let dups: Vec<&&Record> = recs.iter().filter(|r| r.st == st::DOUBLON).collect();
    if dups.is_empty() {
        d.note("Aucun doublon en cours.");
    } else {
        let mut rows = vec![v(&["N° CAMU", "Nom", "Prénom", "Entreprise", "Détecté le", "Décision"])];
        rows.extend(dups.iter().map(|r| vec![dash(&r.nc), dash(&r.nom), dash(&r.prenom), r.co.clone(), fd(r.di.as_deref()), if r.dup_confirmed() { "Confirmé" } else { "À décider" }.into()]));
        d.table(&[1900, 1700, 1700, 1900, 1200, 1200], &rows);
        d.note(&format!("{dup_all} doublon(s) détecté(s) au total : {dup_yes} confirmé(s), {dup_no} infirmé(s) et remis en production, {dup_wait} à décider."));
    }

    d.h("6. Situation du stock", 1);
    d.table(&[3600, 2000, 2000, 2000], &[
        v(&["Stock", "Entrées", "Sorties", "Disponible"]),
        v(&["Moyens Généraux", &nn(mg_in), &nn(mg_out), &nn(stk_mg)]),
        v(&["Service Relation Users", &nn(sru_in), &nn(sru_out), &nn(stk)]),
    ]);
    d.note(if short { "ATTENTION : stock insuffisant pour les cartes en attente. Une dotation des Moyens Généraux est nécessaire." } else { "Le niveau de stock couvre les cartes en attente." });

    d.h("Conclusion et recommandations", 1);
    d.li("•", &format!("Production à {tx_prod} % : {}.", if tx_prod >= 80 { "niveau satisfaisant" } else { "accélération nécessaire" }));
    if att > 0 {
        d.li("•", &format!("{} carte(s) en attente de production.", i(att)));
    }
    if rej > 0 {
        d.li("•", &format!("{} rejet(s) à traiter.", i(rej)));
    }
    if dup_wait > 0 {
        d.li("•", &format!("{} doublon(s) à vérifier avec les entreprises concernées.", i(dup_wait)));
    }
    d.li("•", &if short { "URGENT : demander une dotation de cartes aux Moyens Généraux.".to_string() } else { format!("Stock SRU : {} cartes disponibles.", nn(stk)) });
    d.p(&format!("Rapport établi le {} par {} – CAMU / Service Relation Users – DSI", fd_long(Some(&today())), op.author), Style { italic: true, color: GREY, before: 400, ..c });
    d.build()
}

pub fn guide() -> Res<Vec<u8>> {
    let mut d = Word::default();
    let c = Style { center: true, ..Default::default() };
    d.p("CAISSE D’ASSURANCE MALADIE UNIVERSELLE", Style { bold: true, size: 28, color: NAVY, before: 1200, ..c });
    d.p("GUIDE D’UTILISATION", Style { bold: true, size: 40, color: GREEN, before: 300, ..c });
    d.p("CAMU Cartes : gestion de la production des cartes de santé", Style { bold: true, size: 24, color: NAVY, ..c });
    d.page();
    let sections: [(&str, &str, &[&str]); 9] = [
        ("1. Démarrer", "Au premier lancement, créez l’espace de travail et le compte administrateur avec un code PIN à 6 chiffres.", &["Importez la base de référence dans Réglages.", "Enregistrez le stock reçu dans Stock.", "Dotez le SRU depuis les Moyens Généraux.", "Importez le premier lot."]),
        ("2. Importer un lot", "Le fichier Excel ou CSV contient les colonnes Numéro CAMU, Nom et Prénom. Le nom du fichier devient le nom de l’entreprise.", &["Cliquez sur Importer un lot.", "Vérifiez les doublons trouvés et décochez ceux à garder comme nouveaux.", "Confirmez."]),
        ("3. Production", "La page Production liste les assurés en attente.", &["Cochez les cartes produites, ou toute la liste.", "Choisissez la date et confirmez.", "Chaque carte produite retire 1 carte du stock SRU."]),
        ("4. Rejets et réimpressions", "Cycle : Rejeté, puis Réimpression en cours, puis Réimprimé, puis Transmis.", &["Cochez les cartes défectueuses, choisissez le motif et confirmez le rejet (1 carte de stock).", "Marquez les cartes à réimprimer.", "Une fois réimprimées, confirmez (1 carte de stock de plus). Elles passent dans Transmission."]),
        ("5. Doublons", "Un doublon est un numéro CAMU déjà connu.", &["Confirmez le doublon : il reste exclu de la production.", "Ou infirmez-le : il retourne en production."]),
        ("6. Transmission", "La page Transmission liste les cartes prêtes.", &["Cochez les cartes à livrer.", "Indiquez le réceptionnaire et la date.", "La livraison s’ajoute au registre."]),
        ("7. Stock", "Il y a deux stocks : les Moyens Généraux (central) et le SRU (opérationnel).", &["Enregistrez chaque réception du fournisseur.", "Dotez le SRU selon les besoins.", "Les consommations du SRU sont automatiques."]),
        ("8. Connecter un téléphone", "La synchronisation envoie des données chiffrées. Seuls vos appareils peuvent les lire.", &["Sur l’ordinateur : Réglages, Synchronisation, Connecter un appareil.", "Sur le téléphone : Rejoindre un espace, puis scannez le QR code ou tapez le code.", "Le code marche une seule fois, pendant 10 minutes."]),
        ("9. Sauvegarder", "Une sauvegarde est un fichier .json complet. Gardez-le dans un endroit sûr : il contient les données des assurés.", &["Réglages, Sauvegarder.", "Restaurer remplace toutes les données.", "Fusionner ajoute les données d’un autre poste et montre les conflits."]),
    ];
    for (title, intro, steps) in sections {
        d.h(title, 1);
        d.text(intro);
        for (k, s) in steps.iter().enumerate() {
            d.li(&format!("{}.", k + 1), s);
        }
    }
    d.build()
}
