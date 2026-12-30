//! The invented PDF that accuracy is measured on: the only pages whose text is known. It has
//! Spanish and English text, a torque table, two columns, noisy and tilted scans of them, and a
//! blank page. Every word and value is made up.

use std::fmt::Write as _;

use pdfium_render::prelude::Pdfium;

use crate::pipeline::render;

/// A5, in points.
const WIDTH: f32 = 420.0;
const HEIGHT: f32 = 595.0;

pub struct Page {
    pub kind: &'static str,
    /// The text in the order a person reads it.
    pub reference: Option<String>,
}

pub struct Invented {
    pub pdf: Vec<u8>,
    pub pages: Vec<Page>,
}

const SPANISH: &[&str] = &[
    "Revisión del sistema de alimentación",
    "Antes de desmontar el carburador, cierre la llave de gasolina y",
    "espere a que el motor esté frío. ¿Hay pérdidas? Límpielas con un",
    "paño. La holgura del acelerador debe quedar entre 2 y 3 mm.",
    "Presión del neumático delantero: 1,75 bar. Trasero: 2,25 bar.",
    "Régimen de ralentí: 1450 rpm, con una tolerancia de ±100 rpm.",
    "La compresión mínima admisible es de 9,8 kg/cm² a 500 rpm.",
    "Cambie el aceite cada 3.000 km; la capacidad es de 1,2 litros.",
    "Añada líquido de frenos únicamente de un envase nuevo y señale",
    "la fecha. La bujía se ajusta a 0,7 mm de separación.",
    "Nunca reutilice las arandelas de cobre: sustitúyalas siempre.",
    "Si el piñón está dañado, cambie también la cadena y la corona.",
];

const ENGLISH: &[&str] = &[
    "Fuel system inspection",
    "Before removing the carburetor, close the fuel valve and wait",
    "until the engine is cold. Are there any leaks? Wipe them with",
    "a cloth. Throttle free play must be between 2 and 3 mm.",
    "Front tire pressure: 25 psi. Rear tire pressure: 33 psi.",
    "Idle speed: 1450 rpm, with a tolerance of 100 rpm either way.",
    "The minimum compression is 139 psi at 500 rpm when warm.",
    "Change the oil every 3,000 km; the capacity is 1.2 liters.",
    "Add brake fluid from a new container only and write down the",
    "date. Set the spark plug gap to 0.7 mm before fitting it.",
    "Never reuse the copper washers: always replace them.",
    "If the sprocket is damaged, replace the chain as well.",
];

const TABLE: &[[&str; 4]] = &[
    ["Pieza / Part", "Rosca", "Nm", "kgf·m"],
    ["Culata", "M8", "22", "2,2"],
    ["Cilindro", "M6", "10", "1,0"],
    ["Bujía", "M10", "12", "1,2"],
    ["Tapón de aceite", "M12", "24", "2,4"],
    ["Eje delantero", "M14", "45", "4,6"],
    ["Eje trasero", "M16", "98", "10,0"],
    ["Pinza de freno", "M8", "26", "2,7"],
    ["Volante", "M12", "55", "5,6"],
    ["Piñón de salida", "M6", "11", "1,1"],
    ["Manillar", "M8", "28", "2,9"],
    ["Escape", "M8", "18", "1,8"],
    ["Amortiguador", "M10", "39", "4,0"],
];

const LEFT: &[&str] = &[
    "Desmontaje",
    "Retire el asiento y los",
    "dos tornillos laterales.",
    "Suelte el conector de la",
    "batería, primero el polo",
    "negativo. Afloje las 4",
    "tuercas del depósito y",
    "levántelo con cuidado.",
    "Guarde las juntas en una",
    "bandeja limpia y seca.",
];

const RIGHT: &[&str] = &[
    "Refitting",
    "Fit the fuel tank and",
    "tighten the 4 nuts to",
    "12 Nm in a cross pattern.",
    "Connect the positive",
    "terminal first, then the",
    "negative one. Check the",
    "lights and the horn.",
    "Refit both side covers",
    "and close the seat.",
];

/// One run of text at a place on the page.
struct Run {
    x: f32,
    y: f32,
    text: &'static str,
}

struct Drawn {
    runs: Vec<Run>,
    /// Horizontal rules, by height.
    rules: Vec<f32>,
}

enum Content {
    Text(Drawn),
    Scan {
        width: u32,
        height: u32,
        gray: Vec<u8>,
    },
}

fn paragraph(lines: &[&'static str]) -> Drawn {
    let runs = lines.iter().enumerate().map(|(row, text)| Run {
        x: 36.0,
        y: 540.0 - 24.0 * row as f32,
        text,
    });
    Drawn {
        runs: runs.collect(),
        rules: Vec::new(),
    }
}

fn table(by_row: bool) -> Drawn {
    let columns = [40.0, 200.0, 270.0, 330.0];
    let at = |row: usize, column: usize| Run {
        x: columns[column],
        y: 530.0 - 22.0 * row as f32,
        text: TABLE[row][column],
    };
    let rows = 0..TABLE.len();
    let runs = if by_row {
        rows.flat_map(|row| (0..4).map(move |column| at(row, column)))
            .collect()
    } else {
        (0..4)
            .flat_map(|column| (0..TABLE.len()).map(move |row| at(row, column)))
            .collect()
    };
    Drawn {
        runs,
        rules: (0..=TABLE.len())
            .map(|row| 546.0 - 22.0 * row as f32)
            .collect(),
    }
}

fn columns(column_by_column: bool) -> Drawn {
    let at = |column: usize, row: usize| Run {
        x: [36.0, 228.0][column],
        y: 540.0 - 22.0 * row as f32,
        text: [LEFT, RIGHT][column][row],
    };
    let runs = if column_by_column {
        (0..2)
            .flat_map(|column| (0..LEFT.len()).map(move |row| at(column, row)))
            .collect()
    } else {
        (0..LEFT.len())
            .flat_map(|row| (0..2).map(move |column| at(column, row)))
            .collect()
    };
    Drawn {
        runs,
        rules: Vec::new(),
    }
}

fn joined(lines: &[&str]) -> String {
    lines.join("\n")
}

fn table_text() -> String {
    let rows: Vec<String> = TABLE.iter().map(|row| row.join(" ")).collect();
    rows.join("\n")
}

fn columns_text() -> String {
    format!("{}\n{}", joined(LEFT), joined(RIGHT))
}

/// A page stream in WinAnsi, which matches Unicode for every character used here.
fn stream(page: &Drawn) -> Vec<u8> {
    let mut out = Vec::new();
    for y in &page.rules {
        out.extend_from_slice(format!("0.5 w 36 {y} m 384 {y} l S\n").as_bytes());
    }
    for run in &page.runs {
        out.extend_from_slice(format!("BT /F1 11 Tf {} {} Td (", run.x, run.y).as_bytes());
        for c in run.text.chars() {
            if matches!(c, '(' | ')' | '\\') {
                out.push(b'\\');
            }
            out.push(u8::try_from(u32::from(c)).unwrap_or(b'?'));
        }
        out.extend_from_slice(b") Tj ET\n");
    }
    out
}

fn object(pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, dictionary: &str, data: Option<&[u8]>) {
    offsets.push(pdf.len());
    let number = offsets.len();
    pdf.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
    match data {
        None => pdf.extend_from_slice(format!("<< {dictionary} >>\n").as_bytes()),
        Some(data) => {
            let head = format!("<< {dictionary} /Length {} >>\nstream\n", data.len());
            pdf.extend_from_slice(head.as_bytes());
            pdf.extend_from_slice(data);
            pdf.extend_from_slice(b"\nendstream\n");
        }
    }
    pdf.extend_from_slice(b"endobj\n");
}

/// A PDF with one page per content. Objects 1 to 3 are the catalog, the page tree and the font;
/// each page then takes three: the page, its stream and its image, which is empty for text.
fn pdf(contents: &[Content]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    let mut kids = String::new();
    for index in 0..contents.len() {
        // Writing to a `String` cannot fail.
        let _ = write!(kids, "{} 0 R ", 4 + 3 * index);
    }
    object(&mut out, &mut offsets, "/Type /Catalog /Pages 2 0 R", None);
    let tree = format!("/Type /Pages /Count {} /Kids [{kids}]", contents.len());
    object(&mut out, &mut offsets, &tree, None);
    object(
        &mut out,
        &mut offsets,
        "/Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding",
        None,
    );
    for (index, content) in contents.iter().enumerate() {
        let number = 4 + 3 * index;
        let page = format!(
            "/Type /Page /Parent 2 0 R /MediaBox [0 0 {WIDTH} {HEIGHT}] /Contents {} 0 R \
             /Resources << /Font << /F1 3 0 R >> /XObject << /S {} 0 R >> >>",
            number + 1,
            number + 2,
        );
        object(&mut out, &mut offsets, &page, None);
        match content {
            Content::Text(drawn) => {
                object(&mut out, &mut offsets, "", Some(&stream(drawn)));
                object(
                    &mut out,
                    &mut offsets,
                    "/Type /XObject /Subtype /Form /BBox [0 0 1 1]",
                    Some(b""),
                );
            }
            Content::Scan {
                width,
                height,
                gray,
            } => {
                let show = format!("q {WIDTH} 0 0 {HEIGHT} 0 0 cm /S Do Q");
                object(&mut out, &mut offsets, "", Some(show.as_bytes()));
                let image = format!(
                    "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
                     /ColorSpace /DeviceGray /BitsPerComponent 8"
                );
                object(&mut out, &mut offsets, &image, Some(gray));
            }
        }
    }
    let table = out.len();
    let count = offsets.len() + 1;
    out.extend_from_slice(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    let trailer = format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n");
    out.extend_from_slice(trailer.as_bytes());
    out
}

/// How a page is spoiled on its way through the scanner.
struct Scanner {
    dpi: u32,
    degrees: f32,
    /// The standard deviation of the noise, in gray levels.
    noise: f32,
    /// What black and white become.
    black: f32,
    white: f32,
    blur: bool,
    /// Out of 10000 pixels, how many are black or white specks.
    specks: u32,
}

const FAIR: Scanner = Scanner {
    dpi: 300,
    degrees: 1.2,
    noise: 18.0,
    black: 30.0,
    white: 230.0,
    blur: false,
    specks: 10,
};

const WEAK: Scanner = Scanner {
    dpi: 150,
    degrees: -2.0,
    noise: 18.0,
    black: 55.0,
    white: 215.0,
    blur: true,
    specks: 20,
};

const POOR: Scanner = Scanner {
    dpi: 120,
    degrees: -2.5,
    noise: 34.0,
    black: 75.0,
    white: 200.0,
    blur: true,
    specks: 40,
};

/// A generator of its own, so that the noise is the same on every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1 << 24) as f32
    }
}

fn tilt(width: usize, height: usize, gray: &[u8], degrees: f32) -> Vec<u8> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
    let at = |x: isize, y: isize| {
        let inside = x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height;
        if inside {
            f32::from(gray[y as usize * width + x as usize])
        } else {
            255.0
        }
    };
    let mut out = Vec::with_capacity(gray.len());
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let (sx, sy) = (cos * dx + sin * dy + cx, cos * dy - sin * dx + cy);
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            let (x0, y0) = (x0 as isize, y0 as isize);
            let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
            let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
            out.push((top * (1.0 - fy) + bottom * fy).round() as u8);
        }
    }
    out
}

fn soften(width: usize, gray: &[u8]) -> Vec<u8> {
    let height = gray.len() / width;
    let mut out = Vec::with_capacity(gray.len());
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0;
            for row in [y.saturating_sub(1), y, (y + 1).min(height - 1)] {
                for column in [x.saturating_sub(1), x, (x + 1).min(width - 1)] {
                    sum += u32::from(gray[row * width + column]);
                }
            }
            out.push((sum / 9) as u8);
        }
    }
    out
}

fn scan(width: u32, height: u32, gray: &[u8], scanner: &Scanner, seed: u64) -> Content {
    let mut page = tilt(width as usize, height as usize, gray, scanner.degrees);
    if scanner.blur {
        page = soften(width as usize, &page);
    }
    let mut random = Random(seed);
    for pixel in &mut page {
        let level = scanner.black + f32::from(*pixel) * (scanner.white - scanner.black) / 255.0;
        // The sum of twelve even draws is close to a normal one.
        let noise: f32 = (0..12).map(|_| random.unit()).sum::<f32>() - 6.0;
        *pixel = (level + noise * scanner.noise).clamp(0.0, 255.0) as u8;
        if random.next() % 10_000 < u64::from(scanner.specks) {
            *pixel = if random.next().is_multiple_of(2) {
                0
            } else {
                255
            };
        }
    }
    Content::Scan {
        width,
        height,
        gray: page,
    }
}

/// Makes the PDF. The scans are pictures of the text pages, rendered by the same PDFium.
pub fn generate(pdfium: &Pdfium) -> Result<Invented, &'static str> {
    let drawn: [(&'static str, Drawn, String); 6] = [
        ("text-es", paragraph(SPANISH), joined(SPANISH)),
        ("text-en", paragraph(ENGLISH), joined(ENGLISH)),
        ("table-by-row", table(true), table_text()),
        ("table-by-column", table(false), table_text()),
        ("columns-by-column", columns(true), columns_text()),
        ("columns-across", columns(false), columns_text()),
    ];
    let mut pages = Vec::new();
    let mut contents = Vec::new();
    for (kind, content, reference) in drawn {
        pages.push(Page {
            kind,
            reference: Some(reference),
        });
        contents.push(Content::Text(content));
    }
    let source = pdf(&contents);
    let document = pdfium
        .load_pdf_from_byte_slice(&source, None)
        .map_err(|_| "pdfium.open")?;
    // Each scan: its name, the text page it pictures and the scanner.
    let scans: [(&'static str, usize, &Scanner); 10] = [
        ("scan-es", 0, &FAIR),
        ("scan-en", 1, &FAIR),
        ("scan-table", 2, &FAIR),
        ("scan-columns", 4, &FAIR),
        ("weak-scan-es", 0, &WEAK),
        ("weak-scan-en", 1, &WEAK),
        ("weak-scan-table", 2, &WEAK),
        ("poor-scan-es", 0, &POOR),
        ("poor-scan-en", 1, &POOR),
        ("poor-scan-table", 2, &POOR),
    ];
    for (number, (kind, source_page, scanner)) in scans.into_iter().enumerate() {
        let page = document
            .pages()
            .get(source_page as i32)
            .map_err(|_| "pdfium.page")?;
        let image = render(&page, scanner.dpi)?;
        contents.push(scan(
            image.width,
            image.height,
            &image.gray,
            scanner,
            0x9E37_79B9_7F4A_7C15 + number as u64,
        ));
        pages.push(Page {
            kind,
            reference: pages[source_page].reference.clone(),
        });
    }
    contents.push(Content::Text(Drawn {
        runs: Vec::new(),
        rules: Vec::new(),
    }));
    pages.push(Page {
        kind: "blank",
        reference: None,
    });
    Ok(Invented {
        pdf: pdf(&contents),
        pages,
    })
}
