//! Petit générateur de documents Word (.docx).
use crate::Res;
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, ZipWriter};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const FONT: &str = r#"<w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/>"#;
pub const NAVY: &str = "1F3864";
pub const GREEN: &str = "048D3B";
pub const GREY: &str = "64748B";

fn esc(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[derive(Default)]
pub struct Doc {
    body: String,
}

#[derive(Clone, Copy)]
pub struct Style<'a> {
    pub bold: bool,
    pub italic: bool,
    pub size: u32,
    pub color: &'a str,
    pub center: bool,
    pub before: u32,
}
impl Default for Style<'_> {
    fn default() -> Self {
        Style { bold: false, italic: false, size: 22, color: "0F172A", center: false, before: 60 }
    }
}

fn run(t: &str, s: Style) -> String {
    format!(
        r#"<w:r><w:rPr>{FONT}{}{}<w:color w:val="{}"/><w:sz w:val="{}"/><w:szCs w:val="{}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
        if s.bold { "<w:b/><w:bCs/>" } else { "" },
        if s.italic { "<w:i/>" } else { "" },
        s.color, s.size, s.size, esc(t)
    )
}

impl Doc {
    pub fn p(&mut self, t: &str, s: Style) {
        self.body += &format!(
            r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="80" w:line="300" w:lineRule="auto"/>{}</w:pPr>{}</w:p>"#,
            s.before,
            if s.center { r#"<w:jc w:val="center"/>"# } else { "" },
            run(t, s)
        );
    }
    pub fn text(&mut self, t: &str) {
        self.p(t, Style::default());
    }
    pub fn note(&mut self, t: &str) {
        self.p(&crate::util::agree(t), Style { italic: true, color: "374151", before: 120, ..Default::default() });
    }
    pub fn h(&mut self, t: &str, level: u8) {
        let (size, color) = if level == 1 { (32, NAVY) } else { (26, GREEN) };
        self.body += &format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading{level}"/><w:keepNext/><w:pBdr><w:bottom w:val="single" w:sz="4" w:space="1" w:color="{color}"/></w:pBdr><w:spacing w:before="320" w:after="100"/></w:pPr>{}</w:p>"#,
            run(t, Style { bold: true, size, color, ..Default::default() })
        );
    }
    pub fn li(&mut self, mark: &str, t: &str) {
        self.body += &format!(
            r#"<w:p><w:pPr><w:spacing w:after="40" w:line="300" w:lineRule="auto"/><w:ind w:left="720" w:hanging="360"/></w:pPr>{}{}</w:p>"#,
            run(&format!("{mark} "), Style { bold: true, color: GREEN, ..Default::default() }),
            run(&crate::util::agree(t), Style::default())
        );
    }
    pub fn page(&mut self) {
        self.body += r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;
    }
    /// Tableau ; la première ligne est l'en-tête, répété sur chaque page.
    pub fn table(&mut self, widths: &[u32], rows: &[Vec<String>]) {
        let mut x = format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>{}</w:tblGrid>"#,
            widths.iter().sum::<u32>(),
            widths.iter().map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#)).collect::<String>()
        );
        for (i, row) in rows.iter().enumerate() {
            let hdr = i == 0;
            x += if hdr { "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>" } else { "<w:tr><w:trPr><w:cantSplit/></w:trPr>" };
            let fill = if hdr { NAVY } else if i % 2 == 0 { "F4F7FB" } else { "FFFFFF" };
            for (c, w) in row.iter().zip(widths) {
                let b: String = ["top", "left", "bottom", "right"]
                    .iter()
                    .map(|s| format!(r#"<w:{s} w:val="single" w:sz="2" w:space="0" w:color="D5DCE5"/>"#))
                    .collect();
                x += &format!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/><w:tcBorders>{b}</w:tcBorders><w:shd w:val="clear" w:color="auto" w:fill="{fill}"/></w:tcPr><w:p><w:pPr><w:spacing w:before="50" w:after="50"/></w:pPr>{}</w:p></w:tc>"#,
                    run(c, Style { bold: hdr, size: 18, color: if hdr { "FFFFFF" } else { "0F172A" }, ..Default::default() })
                );
            }
            x += "</w:tr>";
        }
        self.body += &x;
        self.body += "</w:tbl>";
        self.text("");
    }

    pub fn build(self) -> Res<Vec<u8>> {
        let heading = |n: u8| format!(r#"<w:style w:type="paragraph" w:styleId="Heading{n}"><w:name w:val="heading {n}"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="{}"/></w:pPr></w:style>"#, n - 1);
        let files = [
            ("[Content_Types].xml", format!(r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#)),
            ("_rels/.rels", format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#)),
            ("word/_rels/document.xml.rels", format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#)),
            ("word/styles.xml", format!(r#"{HEAD}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr>{FONT}<w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>{}{}</w:styles>"#, heading(1), heading(2))),
            ("word/document.xml", format!(r#"{HEAD}<w:document {NS}><w:body>{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#, self.body)),
        ];
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            z.start_file(name, SimpleFileOptions::default()).map_err(|e| e.to_string())?;
            z.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
    }
}
