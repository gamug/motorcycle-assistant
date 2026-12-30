//! Rules 1 to 3 of the resolution of names (`adr-017`, the design record of WI-009). Loading
//! compares names with rules 1 and 3; resolution applies them to names, and all three to messages.

use std::collections::HashSet;

/// The accented letters rule 1 replaces, and the plain letter of each.
const PLAIN_LETTERS: [(&str, char); 7] = [
    ("áàâäãå", 'a'),
    ("éèêë", 'e'),
    ("íìîï", 'i'),
    ("óòôöõ", 'o'),
    ("úùûü", 'u'),
    ("ñ", 'n'),
    ("ç", 'c'),
];

/// The units of rule 3. "v" is one only after the numbers of [`VOLTAGES`].
const UNITS: [&str; 25] = [
    "km", "kms", "mm", "cm", "nm", "kg", "kgf", "lb", "lbs", "psi", "bar", "rpm", "ohm", "ohms",
    "ml", "hz", "mil", "volt", "volts", "voltios", "amp", "amperios", "litros", "grados", "v",
];

const VOLTAGES: [&str; 6] = ["5", "6", "9", "12", "14", "24"];

/// What rule 2 leaves in place of a masked part.
const MASK: char = '\0';

/// The words after which a number is a grade or a standard.
const BEFORE_GRADE: [&str; 4] = ["sae", "dot", "api", "iso"];

const YEARS: std::ops::RangeInclusive<u32> = 1970..=2039;

/// A part of a normalized text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Group {
    /// A run of letters.
    Letters(String),
    /// A run of digits, compared whole.
    Number(String),
    /// What no name can cross.
    Break,
}

/// Rule 1: small letters, plain letters for the accented ones, no combining marks.
pub(crate) fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| !is_combining_mark(c))
        .map(|c| {
            PLAIN_LETTERS
                .iter()
                .find(|(accented, _)| accented.contains(c))
                .map_or(c, |&(_, plain)| plain)
        })
        .collect()
}

/// The blocks of combining diacritical marks.
fn is_combining_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}'
        | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Digits,
    Letters,
    Other,
}

fn kind(c: char) -> Kind {
    if c.is_ascii_digit() {
        Kind::Digits
    } else if c.is_alphabetic() {
        Kind::Letters
    } else {
        Kind::Other
    }
}

/// A text as its runs of digits, of letters and of anything else.
fn runs(text: &str) -> Vec<(Kind, &str)> {
    let mut runs = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let of_first = kind(first);
        let end = rest.find(|c| kind(c) != of_first).unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        runs.push((of_first, run));
        rest = after;
    }
    runs
}

/// Rule 2, for a message that [`normalize`] made: oil grades, numbers after "sae", "dot", "api"
/// or "iso", decimals, years that no name has, punctuation and new lines become breaks. Hyphens
/// and parentheses are parts of names and stay.
pub(crate) fn mask(normalized: &str, name_numbers: &HashSet<String>) -> String {
    let runs = runs(normalized);
    let text = |i: usize| runs.get(i).map_or("", |&(_, run)| run);
    let is = |i: usize, wanted: Kind| runs.get(i).is_some_and(|&(kind, _)| kind == wanted);
    let mut masked = vec![false; runs.len()];
    for (i, &(kind, run)) in runs.iter().enumerate() {
        match kind {
            Kind::Other => {
                masked[i] |= run.chars().any(|c| {
                    !(c == '-' || c == '(' || c == ')' || c.is_whitespace())
                        || matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
                });
            }
            Kind::Letters => {
                let number = if is(i + 1, Kind::Digits) {
                    i + 1
                } else {
                    i + 2
                };
                let apart = number == i + 1 || text(i + 1).chars().all(|c| c == ' ' || c == '-');
                if BEFORE_GRADE.contains(&run) && apart && is(number, Kind::Digits) {
                    masked[number] = true;
                }
            }
            Kind::Digits => {
                if matches!(text(i + 1), "." | ",") && is(i + 2, Kind::Digits) {
                    masked[i..i + 3].fill(true);
                }
                // An oil grade, such as 10w40 or 20w-50, that is a word of its own.
                let alone = i == 0 || is(i - 1, Kind::Other);
                let second = if text(i + 2) == "-" { i + 3 } else { i + 2 };
                if alone
                    && run.len() <= 2
                    && text(i + 1) == "w"
                    && is(second, Kind::Digits)
                    && text(second).len() == 2
                    && !is(second + 1, Kind::Letters)
                {
                    masked[i..=second].fill(true);
                }
                let year = run.len() == 4 && run.parse().is_ok_and(|n: u32| YEARS.contains(&n));
                masked[i] |= year && !name_numbers.contains(run);
            }
        }
    }
    runs.iter()
        .zip(masked)
        .map(|(&(_, run), masked)| {
            if masked {
                MASK.to_string()
            } else {
                run.to_owned()
            }
        })
        .collect()
}

/// Rule 3, for a text that [`normalize`] made: runs of letters and runs of digits, without "cc",
/// and with a break in place of each number that has a unit.
pub(crate) fn split(normalized: &str) -> Vec<Group> {
    split_joined(normalized)
        .into_iter()
        .map(|(group, _)| group)
        .collect()
}

/// [`split`], saying also of each group whether the next one is written against it, directly or
/// with a hyphen. What [`mask`] masked is a break.
pub(crate) fn split_joined(normalized: &str) -> Vec<(Group, bool)> {
    let runs = runs(normalized);
    let mut groups: Vec<(Group, bool)> = Vec::new();
    for (i, &(kind, run)) in runs.iter().enumerate() {
        let next = if runs.get(i + 1).is_some_and(|&(_, run)| run == "-") {
            i + 2
        } else {
            i + 1
        };
        let joined = runs.get(next).is_some_and(|&(kind, _)| kind != Kind::Other);
        match kind {
            Kind::Digits => groups.push((Group::Number(run.to_owned()), joined)),
            Kind::Letters if run != "cc" => match groups.last_mut() {
                Some(last) if is_unit_of(run, &last.0) => *last = (Group::Break, false),
                _ => groups.push((Group::Letters(run.to_owned()), joined)),
            },
            Kind::Other if run.contains(MASK) => groups.push((Group::Break, false)),
            _ => {}
        }
    }
    groups
}

fn is_unit_of(unit: &str, before: &Group) -> bool {
    let Group::Number(number) = before else {
        return false;
    };
    UNITS.contains(&unit) && (unit != "v" || VOLTAGES.contains(&number.as_str()))
}

#[cfg(test)]
mod tests {
    use super::Group::{Break, Letters, Number};
    use super::*;

    fn letters(text: &str) -> Group {
        Letters(text.to_owned())
    }

    fn number(text: &str) -> Group {
        Number(text.to_owned())
    }

    fn groups(text: &str) -> Vec<Group> {
        split(&normalize(text))
    }

    #[test]
    fn capitals_and_accents_become_plain_small_letters() {
        assert_eq!(normalize("ÁÀÂÄÃÅ ÉÈÊË ÍÌÎÏ"), "aaaaaa eeee iiii");
        assert_eq!(normalize("ÓÒÔÖÕ ÚÙÛÜ ÑÇ"), "ooooo uuuu nc");
        assert_eq!(
            normalize("áàâäãå éèêë íìîï óòôöõ úùûü ñç"),
            "aaaaaa eeee iiii ooooo uuuu nc"
        );
        assert_eq!(normalize("Norvik Trail-250"), "norvik trail-250");
    }

    #[test]
    fn combining_marks_are_dropped() {
        assert_eq!(normalize("a\u{301}n\u{303}o\u{300}"), "ano");
        assert_eq!(normalize("İ"), "i");
        assert_eq!(normalize("a\u{1AB0}b\u{1DC0}c\u{20D0}d\u{FE20}"), "abcd");
    }

    #[test]
    fn text_is_split_into_runs_of_letters_and_of_digits() {
        assert_eq!(
            groups("Trail NS250(S), v-strom"),
            [
                letters("trail"),
                letters("ns"),
                number("250"),
                letters("s"),
                letters("v"),
                letters("strom"),
            ]
        );
        assert_eq!(groups("007"), [number("007")]);
        assert_eq!(groups(" -()¿?½ "), []);
    }

    #[test]
    fn cc_is_deleted() {
        assert_eq!(groups("250cc 150 CC"), [number("250"), number("150")]);
        assert_eq!(groups("ccm acc"), [letters("ccm"), letters("acc")]);
        // It is deleted first, so a unit after it follows the number.
        assert_eq!(groups("250 cc km"), [Break]);
    }

    #[test]
    fn a_number_followed_by_a_unit_becomes_a_break() {
        let units = "km kms mm cm nm kg kgf lb lbs psi bar rpm ohm ohms ml hz mil volt volts \
                     voltios amp amperios litros grados";
        for unit in units.split_whitespace() {
            assert_eq!(
                groups(&format!("a 30{unit} b")),
                [letters("a"), Break, letters("b")],
                "{unit}"
            );
        }
    }

    #[test]
    fn v_is_a_unit_only_after_a_battery_voltage() {
        for volts in ["5", "6", "9", "12", "14", "24"] {
            assert_eq!(groups(&format!("{volts}v")), [Break], "{volts}");
        }
        assert_eq!(groups("650 v"), [number("650"), letters("v")]);
    }

    #[test]
    fn a_unit_without_a_number_before_it_is_an_ordinary_group() {
        assert_eq!(groups("bar 5"), [letters("bar"), number("5")]);
        assert_eq!(groups("5 x km"), [number("5"), letters("x"), letters("km")]);
        assert_eq!(groups("5 km mm"), [Break, letters("mm")]);
    }
}
