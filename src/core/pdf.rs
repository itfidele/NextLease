//! A small PDF writer (US Letter, built-in Helvetica) for receipts and
//! statements. Coordinates are points from the top-left corner.

pub const PAGE_W: f32 = 612.0;
pub const PAGE_H: f32 = 792.0;

#[derive(Clone, Copy)]
pub struct Rgb(pub f32, pub f32, pub f32);

impl Rgb {
    pub const fn hex(v: u32) -> Rgb {
        Rgb(((v >> 16) & 0xff) as f32 / 255.0, ((v >> 8) & 0xff) as f32 / 255.0, (v & 0xff) as f32 / 255.0)
    }
}

pub const INK: Rgb = Rgb::hex(0x0f172a);
pub const MUTED: Rgb = Rgb::hex(0x64748b);
pub const RULE: Rgb = Rgb::hex(0xdce2eb);
pub const ACCENT: Rgb = Rgb::hex(0x3f4cf0);
pub const TINT: Rgb = Rgb::hex(0xf3f5fa);
pub const WHITE: Rgb = Rgb::hex(0xffffff);

// Advance widths (1/1000 em) for ASCII 32..=126.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556,
    556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611,
    611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Maps a character to WinAnsiEncoding (the built-in fonts' encoding).
fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '€' => 0x80,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '−' => b'-',
        '\u{a0}' => b' ',
        c if (c as u32) >= 0xa0 && (c as u32) <= 0xff => c as u32 as u8,
        _ => b'?',
    }
}

fn char_width(b: u8, bold: bool) -> f32 {
    let table = if bold { &HELVETICA_BOLD } else { &HELVETICA };
    match b {
        32..=126 => table[(b - 32) as usize] as f32,
        0x80 => 556.0,
        0x85 => 1000.0,
        0x91 | 0x92 => if bold { 278.0 } else { 222.0 },
        0x93 | 0x94 => if bold { 500.0 } else { 333.0 },
        0x95 => 350.0,
        0x96 => 556.0,
        0x97 => 1000.0,
        0xa3 => 556.0,
        0xb7 => 278.0,
        _ => 556.0,
    }
}

pub fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    s.chars().map(|c| char_width(win_ansi(c), bold)).sum::<f32>() * size / 1000.0
}

/// Shortens text with an ellipsis to fit `max` points.
pub fn fit(s: &str, size: f32, bold: bool, max: f32) -> String {
    if text_width(s, size, bold) <= max {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        let mut next = out.clone();
        next.push(c);
        next.push('…');
        if text_width(&next, size, bold) > max {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

/// Word-wraps text to `max` points.
pub fn wrap(s: &str, size: f32, bold: bool, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_width(&candidate, size, bold) > max && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        lines.push(line);
    }
    lines
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let b = win_ansi(c);
        match b {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(b as char);
            }
            32..=126 => out.push(b as char),
            _ => out.push_str(&format!("\\{:03o}", b)),
        }
    }
    out
}

pub struct Pdf {
    pages: Vec<String>,
    cur: String,
    title: String,
}

impl Pdf {
    pub fn new(title: &str) -> Pdf {
        Pdf { pages: vec![], cur: String::new(), title: title.to_string() }
    }

    pub fn new_page(&mut self) {
        let page = std::mem::take(&mut self.cur);
        self.pages.push(page);
    }

    pub fn text(&mut self, x: f32, y: f32, size: f32, bold: bool, color: Rgb, s: &str) {
        let font = if bold { "F2" } else { "F1" };
        self.cur.push_str(&format!(
            "BT /{font} {size:.2} Tf {:.3} {:.3} {:.3} rg {x:.2} {:.2} Td ({}) Tj ET\n",
            color.0,
            color.1,
            color.2,
            PAGE_H - y,
            escape(s)
        ));
    }

    pub fn text_right(&mut self, right: f32, y: f32, size: f32, bold: bool, color: Rgb, s: &str) {
        let w = text_width(s, size, bold);
        self.text(right - w, y, size, bold, color, s);
    }

    pub fn text_center(&mut self, center: f32, y: f32, size: f32, bold: bool, color: Rgb, s: &str) {
        let w = text_width(s, size, bold);
        self.text(center - w / 2.0, y, size, bold, color, s);
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Rgb) {
        self.cur.push_str(&format!(
            "{:.3} {:.3} {:.3} RG {width:.2} w {x1:.2} {:.2} m {x2:.2} {:.2} l S\n",
            color.0,
            color.1,
            color.2,
            PAGE_H - y1,
            PAGE_H - y2
        ));
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgb) {
        self.cur.push_str(&format!(
            "{:.3} {:.3} {:.3} rg {x:.2} {:.2} {w:.2} {h:.2} re f\n",
            color.0,
            color.1,
            color.2,
            PAGE_H - y - h
        ));
    }

    pub fn finish(mut self) -> Vec<u8> {
        if !self.cur.is_empty() || self.pages.is_empty() {
            self.new_page();
        }
        let n = self.pages.len();
        // Objects: 1 catalog, 2 pages, 3 F1, 4 F2, 5 info, then (page, content) pairs.
        let mut objects: Vec<Vec<u8>> = Vec::new();
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 6 + i * 2)).collect();
        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objects.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
        objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
        objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
        objects.push(format!("<< /Title ({}) /Producer (NextLease by Nexttek) >>", escape(&self.title)).into_bytes());
        for (i, content) in self.pages.iter().enumerate() {
            objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                    7 + i * 2
                )
                .into_bytes(),
            );
            let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            stream.extend_from_slice(content.as_bytes());
            stream.extend_from_slice(b"\nendstream");
            objects.push(stream);
        }
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut offsets = Vec::new();
        for (i, obj) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(obj);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes(),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_valid_looking_pdf() {
        let mut pdf = Pdf::new("Test (1)");
        pdf.text(72.0, 72.0, 12.0, false, INK, "Rent — Dec (€1,000)");
        pdf.text_right(540.0, 90.0, 10.0, true, ACCENT, "$1,234.56");
        pdf.line(72.0, 100.0, 540.0, 100.0, 0.5, RULE);
        pdf.new_page();
        pdf.rect(72.0, 72.0, 100.0, 20.0, TINT);
        let bytes = pdf.finish();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"));
        assert!(text.contains("Rent \\227 Dec \\(\\2001,000\\)"));
        assert!(text.trim_end().ends_with("%%EOF"));
        // xref offsets point at object headers
        let tail = String::from_utf8_lossy(&bytes[bytes.len() - 40..]).to_string();
        let xref_at: usize = tail.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(bytes[xref_at..].starts_with(b"xref"));
    }

    #[test]
    fn widths_and_wrapping() {
        assert!((text_width("0000", 10.0, false) - 22.24).abs() < 0.01);
        let lines = wrap("one two three four five six seven", 10.0, false, 60.0);
        assert!(lines.len() > 1);
        assert!(fit("A very long property name indeed", 10.0, false, 60.0).ends_with('…'));
    }
}
