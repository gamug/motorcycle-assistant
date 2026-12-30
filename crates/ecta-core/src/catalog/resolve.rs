//! Rules 4 to 12 of the resolution of the motorcycle a message names (`adr-017`, the design
//! record of WI-009, which numbers the rules and lists the steps a to d).

use std::collections::{BTreeSet, HashMap, HashSet};

use super::normalize::{Group, mask, normalize, split, split_joined};
use super::{Catalog, Entry};

/// Never the start of a name, unless typed joined to the next group (rule 7).
const STOP: &str = "a y o u e de del en el la lo al es se le me un que con por sin no si su mi us \
    on or be to of in is it para una los las ya va da ni tu te ha he";

/// Words that do not identify a family alone (rule 7).
const GENERIC: &str = "access activ advance adventure africa baja best black brute caliber \
    carburada cargo city classic click dash dawn deluxe digital downtown dream dynamic elite \
    enduro evolution excel explorer falcon flex force glamour king komfort lead like mach magna \
    monster motorcycle movie naked neon new next passion platino quad rocket runner scooter \
    special sport star storm super switch tank thriller tiger titan titanium track twin twins \
    volta wave wind";

/// Ordinary words that are never corrected (rule 8).
const NOT_TYPOS: &str = "baja bajan bajar bajas bajo block bota botan bruta bruto calibre carburado \
    carga cargos carro crack electro especial fonda guide largo libera litro move moves onda ondas \
    patina patinan platino platinos pulsa pulsan pulsas rocker ronda short slide socket sonda \
    sondas spot store supera supero tener tenerle tenerse timer torneado trace traces traer trick \
    truck volt voltea volts";

/// Words that, directly after a name, mean another version of it (rule 11).
const VARIANT: &str = "adventure black cafe classic cross custom dakar deluxe edition elite enduro \
    limited max motard naked plus racer racing rally scrambler special sport street supermoto \
    tourer touring trail";

/// Brands the catalog does not have (rule 6). Naming one is an unknown mention.
const NOT_COVERED: &str = "vespa piaggio peugeot guzzi agusta derbi gilera lambretta norton jawa \
    ural gasgas sherco husaberg buell daelim hyosung lifan loncin zontes voge haojue jialing \
    shineray";

/// Well-known models the catalog does not have (rule 6), listed by an agent that had not seen the
/// labelled questions. Naming one is an unknown mention.
const NOT_COVERED_MODELS: &str = "transalp forza goldwing supra varadero fireblade deauville fazer aerox virago \
    cygnus dragstar fascino scorpio passol eliminator zephyr burgman hayate hayabusa katana \
    marauder skywave vanvan avenis rouser chetak kristal destini jupiter scooty starcity radeon \
    supermoto freeride grandink maxxer sento joymax maxsym symba leoncino imperiale \
    ninet xcountry xchallenge softail fatboy roadking panamerica nightster fortyeight vegas \
    highball bonneville speedmaster thruxton daytona ryker panigale multistrada diavel \
    hypermotard streetfighter xdiavel vitpilen svartpilen norden tuono tuareg dorsoduro scarabeo \
    caponord thunderbird supermeteor superlight";

/// The numbers that, after a brand without them, stand for a motorcycle of it (rule 9).
const MODEL_NUMBERS: std::ops::RangeInclusive<u32> = 50..=2500;
/// The most letter groups between that brand and number.
const BETWEEN: usize = 3;

/// The longest span of rule 9, in groups.
const SPAN: usize = 9;
/// The most readings of a message with mistyped words (rule 8).
const READINGS: usize = 8;
/// The shortest word or brand a mistyped word can be corrected to.
const CORRECTABLE: usize = 5;
/// The shortest word that may stand anywhere in a name (rule 4).
const ANYWHERE: usize = 4;

/// Why the mechanic is asked to choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceReason {
    /// The message has more than one mention of a motorcycle.
    Ambiguous,
    /// What was typed does not tell one motorcycle apart.
    Incomplete,
    /// Something typed had to be corrected or left out.
    Corrected,
}

/// What a message says about the motorcycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// The ID of the motorcycle to answer about at once.
    Match(String),
    /// The IDs to offer, the likeliest first. One is possible.
    Choose {
        candidates: Vec<String>,
        reason: ChoiceReason,
    },
    /// A motorcycle was named and is not covered.
    Unknown,
    /// No motorcycle was recognized.
    NotNamed,
}

fn listed(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|listed| listed == word)
}

/// A full name: the model or an alias, without brand words (rule 5).
#[derive(Debug, Clone)]
struct Name {
    entry: usize,
    groups: Vec<Group>,
    /// The letters and digits of the name: no contained mention has more groups.
    length: usize,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Index {
    names: Vec<Name>,
    /// Where a group starting with a character is: the name and the position in it.
    starts: HashMap<char, Vec<(usize, usize)>>,
    /// The brand of each entry, as one word.
    brand_of: Vec<String>,
    brands: HashSet<String>,
    /// Each word of a brand.
    brand_words: HashSet<String>,
    /// The numbers in the full names of each brand's entries.
    brand_numbers: HashMap<String, HashSet<String>>,
    /// The number of groups of each model, for the order of candidates.
    model_length: Vec<usize>,
    /// Every letter group of a full name.
    words: HashSet<String>,
    /// Consecutive letter groups of a full name written as one, with those groups.
    joined: HashMap<String, Vec<String>>,
    numbers: HashSet<String>,
    /// The letters and digits of the longest full name.
    longest: usize,
    /// The words and brands a mistyped word can become, folded, in alphabetical order.
    targets: Vec<(String, String)>,
}

fn letters(group: &Group) -> Option<&str> {
    match group {
        Group::Letters(word) => Some(word),
        _ => None,
    }
}

fn number(group: &Group) -> Option<&str> {
    match group {
        Group::Number(number) => Some(number),
        _ => None,
    }
}

fn text(group: &Group) -> &str {
    match group {
        Group::Letters(text) | Group::Number(text) => text,
        Group::Break => "",
    }
}

/// A brand word starting at `at`: how many groups it takes, and the brand.
fn brand_at<'a>(
    brands: &'a HashSet<String>,
    groups: &[Group],
    at: usize,
) -> Option<(usize, &'a String)> {
    let first = letters(&groups[at])?;
    if let Some(second) = groups.get(at + 1).and_then(letters)
        && let Some(brand) = brands.get(&format!("{first}{second}"))
    {
        return Some((2, brand));
    }
    brands.get(first).map(|brand| (1, brand))
}

fn without_brands(brands: &HashSet<String>, name: &str) -> Vec<Group> {
    let groups = split(&normalize(name));
    let mut kept = Vec::new();
    let mut at = 0;
    while at < groups.len() {
        match brand_at(brands, &groups, at) {
            Some((length, _)) => at += length,
            None => {
                kept.push(groups[at].clone());
                at += 1;
            }
        }
    }
    kept
}

/// Rule 8: the spellings Spanish speakers confuse are made equal.
fn fold(word: &str) -> String {
    word.replace("ll", "y").replace('z', "s").replace('v', "b")
}

/// Whether one insertion, deletion, substitution or swap of neighbours is enough.
fn within_one(a: &str, b: &str) -> bool {
    if a.len().abs_diff(b.len()) > 2 {
        return false;
    }
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    let at = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    match long.len() - short.len() {
        0 if at == short.len() => true,
        0 => {
            short[at + 1..] == long[at + 1..]
                || (at + 1 < short.len()
                    && short[at] == long[at + 1]
                    && short[at + 1] == long[at]
                    && short[at + 2..] == long[at + 2..])
        }
        1 => short[at..] == long[at + 1..],
        _ => false,
    }
}

/// How much of what was typed a name holds.
struct Reach {
    /// The most typed groups, from the first, that are in the name.
    typed: usize,
    /// Whether all of one is all of the other.
    equal: bool,
}

/// Whether `whole` is the letter groups of `parts` written as one; if so, how many it took.
fn written_as_one(whole: &str, parts: &[Group]) -> Option<usize> {
    let mut rest = whole;
    for (index, part) in parts.iter().enumerate() {
        rest = rest.strip_prefix(letters(part)?)?;
        if rest.is_empty() {
            return (index > 0).then_some(index + 1);
        }
    }
    None
}

/// Rule 4: goes through `name` with the typed groups, from the positions of `name` in `first`.
/// Other groups of the name may stand between them when `gaps` is true.
fn reach(typed: &[Group], name: &[Group], first: std::ops::Range<usize>, gaps: bool) -> Reach {
    let mut reach = Reach {
        typed: 0,
        equal: false,
    };
    let mut seen = HashSet::new();
    let mut open = vec![(0, 0)];
    while let Some((at, from)) = open.pop() {
        reach.typed = reach.typed.max(at);
        reach.equal |= at == typed.len() && from == name.len();
        if at == typed.len() {
            continue;
        }
        let positions = if at == 0 {
            first.clone()
        } else if gaps {
            from..name.len()
        } else {
            from..name.len().min(from + 1)
        };
        for k in positions {
            let mut step = |next: (usize, usize)| {
                if seen.insert(next) {
                    open.push(next);
                }
            };
            if typed[at] == name[k] && typed[at] != Group::Break {
                step((at + 1, k + 1));
            }
            if let Some(word) = letters(&typed[at])
                && let Some(taken) = written_as_one(word, &name[k..])
            {
                step((at + 1, k + taken));
            }
            if let Some(word) = letters(&name[k])
                && let Some(taken) = written_as_one(word, &typed[at..])
            {
                step((at + taken, k + 1));
            }
        }
    }
    reach
}

/// Rule 4 for the words of four letters or more, which may stand anywhere in the name; the codes
/// and numbers left keep their order.
fn holds_anywhere(typed: &[Group], name: &[Group]) -> bool {
    let is_word = |group: &Group| letters(group).is_some_and(|w| w.chars().count() >= ANYWHERE);
    if !typed.iter().any(is_word) {
        return false;
    }
    // A quick refusal: a word of the name is a group of it, or starts with one.
    let started = |word: &str| name.iter().filter_map(letters).any(|g| word.starts_with(g));
    let mut words = typed
        .iter()
        .filter(|group| is_word(group))
        .filter_map(letters);
    if !words.all(started) {
        return false;
    }
    // What a word has taken cannot be taken again.
    let mut left = name.to_vec();
    let words = typed.iter().filter(|group| is_word(group));
    for word in words.filter_map(letters) {
        let taken = (0..left.len()).find_map(|k| match letters(&left[k]) {
            Some(whole) if whole == word => Some(k..k + 1),
            _ => written_as_one(word, &left[k..]).map(|taken| k..k + taken),
        });
        let Some(taken) = taken else {
            return false;
        };
        left[taken].fill(Group::Break);
    }
    let others: Vec<Group> = typed.iter().filter(|g| !is_word(g)).cloned().collect();
    others.is_empty() || reach(&others, &left, 0..left.len(), true).typed == others.len()
}

impl Name {
    /// Whether the name is a candidate for what was typed.
    fn contains(&self, typed: &[Group]) -> bool {
        // Numbers are compared whole, so the name must have each one: a quick refusal.
        let has_numbers = || {
            typed
                .iter()
                .all(|group| !matches!(group, Group::Number(_)) || self.groups.contains(group))
        };
        typed.len() <= self.length
            && has_numbers()
            && (reach(typed, &self.groups, 0..self.groups.len(), true).typed == typed.len()
                || holds_anywhere(typed, &self.groups))
    }

    fn equals(&self, typed: &[Group]) -> bool {
        typed.len() <= self.length
            && reach(typed, &self.groups, 0..self.groups.len().min(1), false).equal
    }
}

impl Index {
    pub(super) fn new(entries: &[Entry]) -> Self {
        let mut index = Self::default();
        for entry in entries {
            let words = split(&normalize(&entry.brand));
            let brand: String = words.iter().map(text).collect();
            let words = words.iter().filter_map(letters).map(str::to_owned);
            index.brand_words.extend(words);
            index.brands.insert(brand.clone());
            index.brand_of.push(brand);
        }
        for (position, entry) in entries.iter().enumerate() {
            let model = without_brands(&index.brands, &entry.model);
            index.model_length.push(model.len());
            let aliases: Vec<Vec<Group>> = entry
                .aliases
                .iter()
                .map(|alias| without_brands(&index.brands, alias))
                .collect();
            for groups in std::iter::once(model).chain(aliases) {
                if !groups.is_empty() {
                    index.add(position, groups);
                }
            }
        }
        let targets: BTreeSet<&String> = index
            .words
            .iter()
            .chain(&index.brands)
            .chain(&index.brand_words)
            .filter(|word| word.chars().count() >= CORRECTABLE)
            .collect();
        index.targets = targets
            .into_iter()
            .map(|word| (word.clone(), fold(word)))
            .collect();
        index
    }

    fn add(&mut self, entry: usize, groups: Vec<Group>) {
        for (k, group) in groups.iter().enumerate() {
            if let Some(first) = text(group).chars().next() {
                let starts = self.starts.entry(first).or_default();
                starts.push((self.names.len(), k));
            }
            match group {
                Group::Letters(word) => {
                    self.words.insert(word.clone());
                    let mut whole = word.clone();
                    let mut parts = vec![word.clone()];
                    for next in groups[k + 1..].iter().map_while(letters) {
                        whole.push_str(next);
                        parts.push(next.to_owned());
                        self.joined.insert(whole.clone(), parts.clone());
                    }
                }
                Group::Number(number) => {
                    self.numbers.insert(number.clone());
                    let of_brand = self.brand_numbers.entry(self.brand_of[entry].clone());
                    of_brand.or_default().insert(number.clone());
                }
                Group::Break => {}
            }
        }
        let length = groups.iter().map(|group| text(group).len()).sum();
        self.longest = self.longest.max(length);
        self.names.push(Name {
            entry,
            groups,
            length,
        });
    }

    /// The entries of the names that `wanted` accepts.
    fn entries_where(&self, wanted: impl Fn(&Name) -> bool) -> BTreeSet<usize> {
        let names = self.names.iter().filter(|name| wanted(name));
        names.map(|name| name.entry).collect()
    }

    /// The named brands' entries with this number, if it is 50 or more.
    fn with_number(&self, brands: &BTreeSet<String>, number: &str) -> BTreeSet<usize> {
        if !at_least(number, 50) {
            return BTreeSet::new();
        }
        self.entries_where(|name| {
            brands.contains(&self.brand_of[name.entry])
                && name
                    .groups
                    .iter()
                    .any(|group| matches!(group, Group::Number(n) if n == number))
        })
    }

    /// Rule 10: steps a to d, with step e tried directly after step a.
    fn candidates(&self, typed: &[Group], brands: &BTreeSet<String>) -> (BTreeSet<usize>, bool) {
        let (entries, fallback) = self.steps_a_to_d(typed, brands);
        // Step e: a small number after another one is left out, and the choice is confirmed.
        if (fallback || entries.is_empty())
            && let Some((last, rest)) = typed.split_last()
            && number(last).is_some_and(|n| !at_least(n, 50))
            && rest.iter().any(|group| number(group).is_some())
        {
            let (without_it, _) = self.steps_a_to_d(rest, brands);
            if !without_it.is_empty() {
                return (without_it, true);
            }
        }
        (entries, fallback)
    }

    /// Steps a to d of rule 10, each only when the ones before give nothing, and whether the
    /// candidates come from a step that marks them as corrected.
    fn steps_a_to_d(&self, typed: &[Group], brands: &BTreeSet<String>) -> (BTreeSet<usize>, bool) {
        let in_brand =
            |name: &Name| brands.is_empty() || brands.contains(&self.brand_of[name.entry]);
        let containing = self.entries_where(|name| in_brand(name) && name.contains(typed));
        if !containing.is_empty() {
            return (containing, false);
        }
        let words = self.words_of(typed);
        let families: Vec<&String> = words.iter().filter(|w| self.is_family(w)).collect();
        let anywhere = || self.entries_where(|name| name.contains(typed));
        if !families.is_empty() {
            let found = anywhere();
            if !found.is_empty() {
                return (found, true);
            }
            let needed: Vec<Group> = families
                .iter()
                .map(|word| Group::Letters((*word).clone()))
                .chain(
                    typed
                        .iter()
                        .filter(|g| matches!(g, Group::Number(_)))
                        .cloned(),
                )
                .collect();
            let found = self.entries_where(|name| {
                let has = |group| name.contains(std::slice::from_ref(group));
                in_brand(name) && needed.iter().all(has)
            });
            return (found, true);
        }
        if !typed.iter().any(|group| letters(group).is_some()) {
            return (BTreeSet::new(), true);
        }
        let mut found = anywhere();
        let numbers: BTreeSet<&str> = typed.iter().filter_map(number).collect();
        for number in numbers {
            found.extend(self.with_number(brands, number));
        }
        (found, true)
    }

    fn is_family(&self, word: &str) -> bool {
        self.words.contains(word)
            && word.chars().count() >= 4
            && !listed(STOP, word)
            && !listed(GENERIC, word)
    }

    /// The catalog letter groups that typed letter groups stand for (rule 7).
    fn words_of(&self, typed: &[Group]) -> BTreeSet<String> {
        let mut words = BTreeSet::new();
        for (at, group) in typed.iter().enumerate() {
            let Some(word) = letters(group) else {
                continue;
            };
            if self.words.contains(word) {
                words.insert(word.to_owned());
            } else if let Some(parts) = self.joined.get(word) {
                words.extend(parts.iter().cloned());
            }
            let mut whole = word.to_owned();
            for next in typed[at + 1..].iter().take(SPAN).map_while(letters) {
                whole.push_str(next);
                if self.words.contains(&whole) {
                    words.insert(whole.clone());
                }
            }
        }
        words
    }

    /// Whether the groups after a brand give it a number that none of its entries has (rule 9).
    fn lacks_number(&self, brand: &str, after: &[Group]) -> bool {
        for group in after.iter().take(BETWEEN + 1) {
            match group {
                Group::Letters(word) if !listed(STOP, word) => {}
                Group::Number(number) => {
                    return number.parse().is_ok_and(|n| MODEL_NUMBERS.contains(&n))
                        && !self
                            .brand_numbers
                            .get(brand)
                            .is_some_and(|numbers| numbers.contains(number));
                }
                _ => return false,
            }
        }
        false
    }

    /// The word of [`NOT_TYPOS`] written just before the group at `at`, if there is one.
    fn ordinary_word_before<'a>(&self, typed: &'a [Typed], at: usize) -> Option<&'a str> {
        let before = typed.get(at.checked_sub(1)?)?;
        if typed[at].brand_before.is_some() {
            return None;
        }
        letters(&before.group).filter(|word| listed(NOT_TYPOS, word))
    }

    /// The brands of these entries that are one mistake away from the word.
    fn mistaken_for(&self, word: &str, entries: &BTreeSet<usize>) -> BTreeSet<String> {
        let word = fold(word);
        entries
            .iter()
            .map(|&entry| &self.brand_of[entry])
            .filter(|brand| within_one(&word, &fold(brand)))
            .cloned()
            .collect()
    }

    /// The words and brands a typed word can be a mistake for, in alphabetical order.
    fn corrections(&self, word: &str) -> Vec<&str> {
        if listed(STOP, word)
            || listed(NOT_TYPOS, word)
            || listed(NOT_COVERED, word)
            || listed(NOT_COVERED_MODELS, word)
            || self.words.contains(word)
            || self.joined.contains_key(word)
            || self.brands.contains(word)
            || self.brand_words.contains(word)
        {
            return Vec::new();
        }
        let folded = fold(word);
        self.targets
            .iter()
            .filter(|(_, target)| within_one(&folded, target))
            .map(|(word, _)| word.as_str())
            .collect()
    }
}

/// A group of the message, without the brand words.
#[derive(Debug, Clone)]
struct Typed {
    group: Group,
    /// The next group is written against this one.
    joined: bool,
    corrected: bool,
    /// What was typed is a [`VARIANT`] word, whether or not a reading corrects it.
    variant: bool,
    /// The brand written just before this group, and the one just after.
    brand_before: Option<String>,
    brand_after: Option<String>,
}

/// A message with one choice of correction for each mistyped word.
struct Reading {
    typed: Vec<Typed>,
    brands: BTreeSet<String>,
    brand_corrected: bool,
    /// The named brands followed by a number they do not have.
    lacking: BTreeSet<String>,
    /// The named brands of [`NOT_COVERED`].
    not_covered: BTreeSet<String>,
}

/// What a mention of a motorcycle can be.
#[derive(Debug, Clone, Default)]
struct Found {
    entries: BTreeSet<usize>,
    /// The entries that have the mention as a full name.
    named: BTreeSet<usize>,
    /// It was found only by leaving something out.
    fallback: bool,
    unknown: bool,
}

/// A mention of one reading.
struct Mention {
    groups: Vec<Group>,
    found: Found,
    corrected: bool,
    exact: bool,
    /// A [`VARIANT`] word follows it directly.
    another_version: bool,
}

#[derive(Default)]
struct Outcome {
    entries: BTreeSet<usize>,
    named: BTreeSet<usize>,
    mentions: usize,
    inexact: bool,
    unknown: bool,
    corrected: bool,
}

/// The work of one message, which keeps what it has already looked up.
struct Resolver<'a> {
    index: &'a Index,
    spans: HashMap<Vec<Group>, usize>,
    mentions: HashMap<Asked, Option<Found>>,
}

/// What a mention depends on: its groups, the named brands and those written next to it.
type Asked = (Vec<Group>, BTreeSet<String>, BTreeSet<String>);

/// Whether a run of digits is `least` or more, however long it is.
fn at_least(number: &str, least: u32) -> bool {
    number.parse().map_or(true, |n: u32| n >= least)
}

impl Resolver<'_> {
    /// Rule 9: how many groups from `at` are together in some name.
    fn span(&mut self, typed: &[Typed], at: usize) -> usize {
        let window: Vec<Group> = typed[at..]
            .iter()
            .take(SPAN)
            .take_while(|typed| typed.group != Group::Break)
            .map(|typed| typed.group.clone())
            .collect();
        let index = self.index;
        *self.spans.entry(window).or_insert_with_key(|window| {
            let first = window.first().and_then(|group| text(group).chars().next());
            let starts = first.and_then(|first| index.starts.get(&first));
            starts
                .into_iter()
                .flatten()
                .map(|&(name, k)| reach(window, &index.names[name].groups, k..k + 1, true).typed)
                .max()
                .unwrap_or(0)
        })
    }

    /// Whether the group after a span still belongs to the mention.
    fn extends(&self, group: &Group) -> bool {
        match group {
            Group::Number(_) => true,
            Group::Letters(word) => match word.chars().count() {
                1 | 2 => !listed(STOP, word),
                3 => self.index.words.contains(word),
                _ => false,
            },
            Group::Break => false,
        }
    }

    /// Rules 9 and 10: what these groups are, or nothing if they are no mention.
    fn mention(
        &mut self,
        typed: &[Group],
        brands: &BTreeSet<String>,
        beside: &BTreeSet<String>,
    ) -> Option<Found> {
        let key = (typed.to_vec(), brands.clone(), beside.clone());
        if let Some(found) = self.mentions.get(&key) {
            return found.clone();
        }
        let found = self.look_up(typed, brands, beside);
        self.mentions.insert(key, found.clone());
        found
    }

    fn look_up(
        &self,
        typed: &[Group],
        brands: &BTreeSet<String>,
        beside: &BTreeSet<String>,
    ) -> Option<Found> {
        let index = self.index;
        let words = index.words_of(typed);
        let families: Vec<&String> = words.iter().filter(|w| index.is_family(w)).collect();
        let numbers: BTreeSet<&str> = typed.iter().filter_map(number).collect();
        let only_letters: Vec<Group> = typed
            .iter()
            .filter(|group| letters(group).is_some())
            .cloned()
            .collect();
        let letter_count: usize = only_letters.iter().map(|g| text(g).chars().count()).sum();
        let characters: usize = typed.iter().map(|g| text(g).chars().count()).sum();
        let named = index.entries_where(|name| name.equals(typed));

        let one_generic = matches!(typed, [Group::Letters(word)] if listed(GENERIC, word));
        let full = !named.is_empty()
            && !one_generic
            && ((letter_count > 0 && !numbers.is_empty()) || characters >= 4);
        let with_brand = !brands.is_empty()
            && (matches!(typed, [Group::Number(n)] if !index.with_number(brands, n).is_empty())
                || (!only_letters.is_empty() && !numbers.is_empty())
                || (!only_letters.is_empty()
                    && !beside.is_empty()
                    && index.names.iter().any(|name| {
                        beside.contains(&index.brand_of[name.entry]) && name.contains(&only_letters)
                    })));
        let is_mention = !families.is_empty()
            || full
            || (!numbers.is_empty() && letter_count >= 2)
            || with_brand;
        if !is_mention {
            return None;
        }

        let (entries, fallback) = index.candidates(typed, brands);
        let mut found = Found {
            entries,
            named,
            fallback,
            unknown: false,
        };
        if found.entries.is_empty() {
            let code = words.iter().any(|w| (2..=3).contains(&w.chars().count()));
            found.unknown = !families.is_empty()
                || (!brands.is_empty() && numbers.iter().any(|n| at_least(n, 50)))
                || (code && numbers.iter().any(|n| at_least(n, 10)));
        }
        Some(found)
    }

    /// Rules 9 to 12 for one reading, added to the outcome.
    fn read(&mut self, reading: &Reading, outcome: &mut Outcome) {
        let typed = &reading.typed;
        // Where the extension of a span that ends before each group stops.
        let mut ends = vec![typed.len(); typed.len() + 1];
        for at in (0..typed.len()).rev() {
            ends[at] = if self.extends(&typed[at].group) {
                ends[at + 1]
            } else {
                at
            };
        }
        let mut found_here: Vec<Mention> = Vec::new();
        let mut at = 0;
        while at < typed.len() {
            let first = &typed[at];
            // Rule 6: a model that is not covered, with the numbers and codes after it.
            if letters(&first.group).is_some_and(|w| listed(NOT_COVERED_MODELS, w)) {
                let end = ends[at + 1];
                found_here.push(Mention {
                    groups: typed[at..end].iter().map(|t| t.group.clone()).collect(),
                    found: Found {
                        unknown: true,
                        ..Found::default()
                    },
                    corrected: reading.brand_corrected,
                    exact: false,
                    another_version: false,
                });
                at = end;
                continue;
            }
            let stopped = !first.joined && letters(&first.group).is_some_and(|w| listed(STOP, w));
            let span = if stopped { 0 } else { self.span(typed, at) };
            if span == 0 {
                at += 1;
                continue;
            }
            let end = ends[at + span];
            let groups: Vec<Group> = typed[at..end].iter().map(|t| t.group.clone()).collect();
            let before = typed[at].brand_before.iter();
            let beside: BTreeSet<String> =
                before.chain(&typed[end - 1].brand_after).cloned().collect();
            let Some(mut found) = self.mention(&groups, &reading.brands, &beside) else {
                at = next_start(&groups, at, self.index.longest);
                continue;
            };
            let mut corrected =
                reading.brand_corrected || typed[at..end].iter().any(|t| t.corrected);
            // Rule 6: an ordinary word just before, one mistake away from the brand.
            if let Some(word) = self.index.ordinary_word_before(typed, at) {
                let brands = self.index.mistaken_for(word, &found.entries);
                if !brands.is_empty() {
                    let named = reading.brands.union(&brands).cloned().collect();
                    if let Some(of_brand) = self.mention(&groups, &named, &brands) {
                        found = of_brand;
                        corrected = true;
                    }
                }
            }
            // Rule 11. A brand, a STOP word or a break before the word sets it apart.
            let another_version = typed
                .get(end)
                .is_some_and(|next| next.variant && next.brand_before.is_none());
            let exact = !corrected
                && !another_version
                && !found.fallback
                && found.entries.len() == 1
                && found.entries.is_subset(&found.named)
                && groups.iter().any(|group| letters(group).is_some());
            found_here.push(Mention {
                groups,
                found,
                corrected,
                exact,
                another_version,
            });
            at = end;
        }

        let mut mentions = 0;
        for mention in kept(&found_here) {
            let found = &mention.found;
            mentions += 1;
            outcome.inexact |= !mention.exact;
            outcome.unknown |= found.unknown;
            outcome.corrected |= mention.corrected || (found.fallback && !found.entries.is_empty());
            outcome.entries.extend(&found.entries);
            outcome.named.extend(&found.named);
        }
        // A brand with no other mention means every motorcycle of that brand.
        if mentions == 0 {
            for brand in &reading.brands {
                mentions += 1;
                outcome.inexact = true;
                if reading.lacking.contains(brand) {
                    outcome.unknown = true;
                    continue;
                }
                outcome.corrected |= reading.brand_corrected;
                let brand_of = self.index.brand_of.iter().enumerate();
                outcome.entries.extend(
                    brand_of
                        .filter(|(_, of)| *of == brand)
                        .map(|(entry, _)| entry),
                );
            }
        }
        // Added after, so that a brand that is covered is still offered beside one that is not.
        if !reading.not_covered.is_empty() {
            mentions += reading.not_covered.len();
            outcome.inexact = true;
            outcome.unknown = true;
        }
        outcome.mentions = outcome.mentions.max(mentions);
    }
}

/// Where to look again after `groups`, which start at `at`, turned out to be no mention. It is
/// the next group, unless they are more than any name holds: then the starts that cannot be a
/// mention either are passed over, so that a long run of numbers is not read over and over. A
/// shorter run to the same end can only be a mention when it equals a name, is one number, or
/// has fewer letters than the longer one. (With a brand named, a long run with letters and
/// numbers is a mention, so the brand written next to a shorter one changes nothing.)
fn next_start(groups: &[Group], at: usize, longest: usize) -> usize {
    if groups.len() <= longest + 1 {
        return at + 1;
    }
    let short = at + groups.len() - longest;
    let numbers = groups.iter().any(|g| matches!(g, Group::Number(_)));
    match groups.iter().position(|g| letters(g).is_some()) {
        Some(letter) if numbers => short.min(at + letter + 1),
        _ => short,
    }
}

/// The mentions that count: not one corrected word beside a mention without a correction (rule
/// 8), and not a part without a number of an exact mention, which repeats it, unless it names
/// another version (rule 9).
fn kept(mentions: &[Mention]) -> impl Iterator<Item = &Mention> {
    let uncorrected = mentions.iter().any(|mention| !mention.corrected);
    let exact: Vec<HashSet<&Group>> = mentions
        .iter()
        .filter(|mention| mention.exact)
        .map(|mention| mention.groups.iter().collect())
        .collect();
    mentions.iter().filter(move |mention| {
        let lone_correction = mention.corrected && mention.groups.len() == 1;
        let repeats = !mention.exact
            && !mention.another_version
            && !mention.groups.iter().any(|g| matches!(g, Group::Number(_)))
            && exact
                .iter()
                .any(|of| mention.groups.iter().all(|group| of.contains(group)));
        !(lone_correction && uncorrected) && !repeats
    })
}

/// Every reading of the message: one, or up to [`READINGS`] when words can be corrected.
fn readings(index: &Index, message: &str) -> Vec<Reading> {
    let split = split_joined(&mask(&normalize(message), &index.numbers));
    let groups: Vec<Group> = split.iter().map(|(group, _)| group.clone()).collect();

    // The mistyped words, in the order they are first typed, and what each can be.
    let mut mistyped: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut seen = HashSet::new();
    let mut at = 0;
    while at < groups.len() {
        if let Some((length, _)) = brand_at(&index.brands, &groups, at) {
            at += length;
            continue;
        }
        if let Some(word) = letters(&groups[at])
            && seen.insert(word)
        {
            let corrections = index.corrections(word);
            if !corrections.is_empty() {
                mistyped.push((word, corrections));
            }
        }
        at += 1;
    }

    let mut chosen = vec![0; mistyped.len()];
    let mut readings = Vec::new();
    loop {
        let replaced: HashMap<&str, &str> = mistyped
            .iter()
            .zip(&chosen)
            .map(|((word, corrections), &choice)| (*word, corrections[choice]))
            .collect();
        readings.push(reading(index, &split, &replaced));
        if readings.len() == READINGS {
            return readings;
        }
        // The next choice, the last word changing first.
        let Some(word) = (0..chosen.len())
            .rev()
            .find(|&word| chosen[word] + 1 < mistyped[word].1.len())
        else {
            return readings;
        };
        chosen[word] += 1;
        chosen[word + 1..].fill(0);
    }
}

/// The message with the chosen words replaced. Brands are recognized after that, so that a brand
/// of two words is found when one of them was mistyped.
fn reading(index: &Index, split: &[(Group, bool)], replaced: &HashMap<&str, &str>) -> Reading {
    let mut reading = Reading {
        typed: Vec::new(),
        brands: BTreeSet::new(),
        brand_corrected: false,
        lacking: BTreeSet::new(),
        not_covered: BTreeSet::new(),
    };
    let correction = |group: &Group| letters(group).and_then(|word| replaced.get(word));
    let groups: Vec<Group> = split
        .iter()
        .map(|(group, _)| {
            correction(group).map_or_else(|| group.clone(), |&word| Group::Letters(word.to_owned()))
        })
        .collect();
    let mut brand_before = None;
    let mut at = 0;
    while at < groups.len() {
        if let Some((length, brand)) = brand_at(&index.brands, &groups, at) {
            reading.brands.insert(brand.clone());
            reading.brand_corrected |= split[at..at + length]
                .iter()
                .any(|(group, _)| correction(group).is_some());
            if index.lacks_number(brand, &groups[at + length..]) {
                reading.lacking.insert(brand.clone());
            }
            if brand_before.is_none()
                && let Some(last) = reading.typed.last_mut()
            {
                last.joined = false;
                last.brand_after = Some(brand.clone());
            }
            brand_before = Some(brand.clone());
            at += length;
            continue;
        }
        let group = &groups[at];
        if let Some(word) = letters(group)
            && listed(NOT_COVERED, word)
        {
            reading.not_covered.insert(word.to_owned());
        }
        reading.typed.push(Typed {
            group: group.clone(),
            joined: split[at].1,
            corrected: correction(&split[at].0).is_some(),
            variant: letters(&split[at].0).is_some_and(|word| listed(VARIANT, word)),
            brand_before: brand_before.take(),
            brand_after: None,
        });
        at += 1;
    }
    reading
}

impl Catalog {
    /// Says which motorcycle a message names, if any.
    pub fn resolve(&self, message: &str) -> Resolution {
        let index = &self.index;
        let mut resolver = Resolver {
            index,
            spans: HashMap::new(),
            mentions: HashMap::new(),
        };
        let mut outcome = Outcome::default();
        for reading in readings(index, message) {
            resolver.read(&reading, &mut outcome);
        }

        let mut candidates: Vec<usize> = outcome.entries.into_iter().collect();
        candidates.sort_by_key(|&position| {
            let entry = &self.entries[position];
            (
                !outcome.named.contains(&position),
                index.model_length[position],
                &entry.brand,
                &entry.model,
            )
        });
        let ids: Vec<String> = candidates
            .into_iter()
            .map(|position| self.entries[position].id.clone())
            .collect();
        match ids.as_slice() {
            [] if outcome.unknown => Resolution::Unknown,
            [] => Resolution::NotNamed,
            [id] if !outcome.inexact && !outcome.unknown => Resolution::Match(id.clone()),
            _ => Resolution::Choose {
                reason: if outcome.corrected {
                    ChoiceReason::Corrected
                } else if outcome.mentions > 1 {
                    ChoiceReason::Ambiguous
                } else {
                    ChoiceReason::Incomplete
                },
                candidates: ids,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_listed_as_not_covered_is_in_the_catalog() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/catalog.json");
        let text = std::fs::read_to_string(path).expect("the catalog");
        let index = Catalog::from_json(&text).expect("a catalog").index;

        let found: Vec<&str> = NOT_COVERED
            .split_whitespace()
            .chain(NOT_COVERED_MODELS.split_whitespace())
            .filter(|&word| {
                index.brands.contains(word)
                    || index.words.contains(word)
                    || index.joined.contains_key(word)
                    || index.brand_words.contains(word)
            })
            .collect();
        assert!(found.is_empty(), "{found:?}");
    }
}
