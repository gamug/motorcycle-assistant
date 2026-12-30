//! Rules 1 and 3 of the resolution of names (`adr-017`, the design record of WI-009). Loading
//! compares names with them; resolution applies them to names and messages.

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

/// Rule 3, for a text that [`normalize`] made: runs of letters and runs of digits, without "cc",
/// and with a break in place of each number that has a unit.
pub(crate) fn split(normalized: &str) -> Vec<Group> {
    let mut groups = Vec::new();
    let mut rest = normalized;
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let letters = first.is_alphabetic();
        let same = |c: char| {
            if digits {
                c.is_ascii_digit()
            } else if letters {
                c.is_alphabetic()
            } else {
                !c.is_ascii_digit() && !c.is_alphabetic()
            }
        };
        let end = rest.find(|c| !same(c)).unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        rest = after;
        if digits {
            groups.push(Group::Number(run.to_owned()));
        } else if letters && run != "cc" {
            match groups.last_mut() {
                Some(last) if is_unit_of(run, last) => *last = Group::Break,
                _ => groups.push(Group::Letters(run.to_owned())),
            }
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
