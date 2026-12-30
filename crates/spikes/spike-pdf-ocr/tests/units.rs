//! The parts of the spike that need no saved progress. All text here is invented.

use std::path::PathBuf;
use std::time::Duration;

use spike_pdf_ocr::measure::{accuracy, count_text, sample_pages};
use spike_pdf_ocr::ocr::{Tesseract, parse_tsv};

#[test]
fn the_sample_is_evenly_spaced_and_never_more_than_asked() {
    assert_eq!(sample_pages(3, 20), [0, 1, 2]);
    assert_eq!(sample_pages(0, 20), Vec::<u32>::new());
    assert_eq!(sample_pages(40, 4), [5, 15, 25, 35]);
    let many = sample_pages(1001, 20);
    assert_eq!(many.len(), 20);
    assert!(many.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(many[19] < 1001);
}

#[test]
fn accuracy_compares_characters_numbers_accents_and_lines() {
    let exact = accuracy(
        "Par de apriete 12,5 Nm\nAño 7",
        "Par  de apriete 12,5 Nm \r\n\nAño 7",
    );
    assert_eq!(exact.char_percent, 100.0);
    assert_eq!((exact.numbers_found, exact.numbers_total), (2, 2));
    assert_eq!((exact.accented_found, exact.accented_total), (1, 1));
    assert_eq!((exact.lines_kept, exact.lines_total), (2, 2));

    let wrong = accuracy("abcd 12 12\néé", "abcx 12 72 e");
    assert!(wrong.char_percent < 100.0 && wrong.char_percent > 0.0);
    assert_eq!((wrong.numbers_found, wrong.numbers_total), (1, 2));
    assert_eq!((wrong.accented_found, wrong.accented_total), (0, 2));
    assert_eq!((wrong.lines_kept, wrong.lines_total), (0, 2));
}

#[test]
fn text_counts_tell_letters_digits_accents_and_unmapped_characters() {
    let counts = count_text("Añ 12\r\n\u{FFFD}\u{E000}");
    assert_eq!(
        (counts.chars, counts.words, counts.lines),
        (6, 3, 2),
        "{counts:?}"
    );
    assert_eq!((counts.letters, counts.digits), (2, 2));
    assert_eq!((counts.accented, counts.unmapped), (1, 2));
}

#[test]
fn the_tsv_of_tesseract_becomes_lines_and_confidence() {
    let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
               1\t1\t0\t0\t0\t0\t0\t0\t10\t10\t-1\t\n\
               5\t1\t1\t1\t1\t1\t0\t0\t1\t1\t90.000000\tuno\n\
               5\t1\t1\t1\t1\t2\t0\t0\t1\t1\t50.500000\tdos\n\
               5\t1\t1\t1\t2\t1\t0\t0\t1\t1\t80\ttres\n";
    let read = parse_tsv(tsv);
    assert_eq!(read.text, "uno dos\ntres");
    assert_eq!((read.words, read.low_words), (3, 1));
    assert_eq!(read.mean_confidence, Some(73.5));
    // Tesseract on Windows may end its lines either way.
    assert_eq!(parse_tsv(&tsv.replace('\n', "\r\n")), read);
    assert_eq!(parse_tsv("").mean_confidence, None);
}

#[tokio::test]
async fn a_page_that_takes_too_long_is_given_up() {
    let exe = std::env::var_os("TESSERACT_PATH").map_or_else(
        || PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
        PathBuf::from,
    );
    let white = [b"P5\n600 600\n255\n".to_vec(), vec![255; 360_000]].concat();
    let quick = Tesseract::new(exe.clone(), Duration::from_millis(1));
    assert_eq!(
        quick.read(&white, 300, "eng").await.map(|r| r.words),
        Err("ocr.timed_out")
    );
    let patient = Tesseract::new(exe, Duration::from_secs(60));
    assert_eq!(
        patient.read(&white, 300, "eng").await.map(|r| r.words),
        Ok(0)
    );
    let absent = Tesseract::new(PathBuf::from("no-such-program"), Duration::from_secs(5));
    assert_eq!(
        absent.read(&white, 300, "eng").await.map(|r| r.words),
        Err("ocr.not_started")
    );
}
