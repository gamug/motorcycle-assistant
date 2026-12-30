//! What is counted on a page. Only numbers leave this module.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Accuracy {
    /// 100 minus the edit distance as a share of the reference, with spaces and line breaks
    /// counted as one space.
    pub char_percent: f64,
    pub numbers_found: u32,
    pub numbers_total: u32,
    pub accented_found: u32,
    pub accented_total: u32,
    /// Lines of the reference that come out whole, on a line of their own.
    pub lines_kept: u32,
    pub lines_total: u32,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct TextCounts {
    /// Characters that are not white space.
    pub chars: u32,
    pub words: u32,
    pub lines: u32,
    pub letters: u32,
    pub digits: u32,
    pub accented: u32,
    /// Characters with no meaning: replacement, private use and control characters.
    pub unmapped: u32,
}

/// Up to `max` pages, each in the middle of one of `max` equal parts of the document.
pub fn sample_pages(total: u32, max: u32) -> Vec<u32> {
    if total <= max {
        return (0..total).collect();
    }
    let (total, max) = (u64::from(total), u64::from(max));
    (0..max)
        .map(|part| ((2 * part + 1) * total / (2 * max)) as u32)
        .collect()
}

pub fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn is_accented(c: char) -> bool {
    "áéíóúüñÁÉÍÓÚÜÑ".contains(c)
}

fn is_unmapped(c: char) -> bool {
    matches!(
        c,
        '\u{FFFD}' | '\u{FFFE}' | '\u{FFFF}' | '\u{E000}'..='\u{F8FF}'
    ) || (c.is_control() && !c.is_whitespace())
}

fn count(chars: impl Iterator<Item = char>, wanted: impl Fn(char) -> bool) -> u32 {
    chars.filter(|c| wanted(*c)).count() as u32
}

pub fn count_text(text: &str) -> TextCounts {
    let visible = || text.chars().filter(|c| !c.is_whitespace());
    TextCounts {
        chars: visible().count() as u32,
        words: text.split_whitespace().count() as u32,
        lines: normal_lines(text).len() as u32,
        letters: count(visible(), char::is_alphabetic),
        digits: count(visible(), |c| c.is_ascii_digit()),
        accented: count(visible(), is_accented),
        unmapped: count(visible(), is_unmapped),
    }
}

/// The lines that hold something, with single spaces.
fn normal_lines(text: &str) -> Vec<String> {
    text.split(['\n', '\r'])
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}

/// Runs of digits, with the decimal and thousands marks inside them.
fn numbers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))
        .map(|token| token.trim_matches([',', '.']))
        .filter(|token| !token.is_empty())
}

/// How many of `wanted` are among `got`, each one used once, and how many are wanted.
fn found<K: Ord>(wanted: impl Iterator<Item = K>, got: impl Iterator<Item = K>) -> (u32, u32) {
    let mut left: BTreeMap<K, u32> = BTreeMap::new();
    for key in got {
        *left.entry(key).or_default() += 1;
    }
    wanted.fold((0, 0), |(found, total), key| match left.get_mut(&key) {
        Some(count) if *count > 0 => {
            *count -= 1;
            (found + 1, total + 1)
        }
        _ => (found, total + 1),
    })
}

fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let substitute = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = substitute.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

pub fn accuracy(reference: &str, got: &str) -> Accuracy {
    let (reference_lines, got_lines) = (normal_lines(reference), normal_lines(got));
    let wanted: Vec<char> = reference_lines.join(" ").chars().collect();
    let read: Vec<char> = got_lines.join(" ").chars().collect();
    let char_percent = if wanted.is_empty() {
        if read.is_empty() { 100.0 } else { 0.0 }
    } else {
        let wrong = edit_distance(&wanted, &read) as f64 / wanted.len() as f64;
        round2((100.0 * (1.0 - wrong)).max(0.0))
    };
    let (numbers_found, numbers_total) = found(numbers(reference), numbers(got));
    let (accented_found, accented_total) = found(
        reference.chars().filter(|c| is_accented(*c)),
        got.chars().filter(|c| is_accented(*c)),
    );
    let (lines_kept, lines_total) = found(reference_lines.iter(), got_lines.iter());
    Accuracy {
        char_percent,
        numbers_found,
        numbers_total,
        accented_found,
        accented_total,
        lines_kept,
        lines_total,
    }
}
