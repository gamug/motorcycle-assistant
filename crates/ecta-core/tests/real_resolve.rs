//! Resolution on the catalog of the repository (TASK-031).

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

use ecta_core::{Catalog, Entry, Resolution};

const STOP: &str = "a y o u e de del en el la lo al es se le me un que con por sin no si su mi us \
    on or be to of in is it para una los las ya va da ni tu te ha he";

const GENERIC: &str = "access activ advance adventure africa baja best black brute caliber \
    carburada cargo city classic click dash dawn deluxe digital downtown dream dynamic elite \
    enduro evolution excel explorer falcon flex force glamour king komfort lead like mach magna \
    monster motorcycle movie naked neon new next passion platino quad rocket runner scooter \
    special sport star storm super switch tank thriller tiger titan titanium track twin twins \
    volta wave wind";

fn catalog() -> Catalog {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/catalog.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    Catalog::from_json(&text).expect("a catalog the loader accepts")
}

fn listed(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|listed| listed == word)
}

fn full_names(entry: &Entry) -> impl Iterator<Item = &String> {
    std::iter::once(&entry.model).chain(&entry.aliases)
}

/// Whether the result answers with the entry or offers it.
fn offers(result: &Resolution, id: &str) -> bool {
    match result {
        Resolution::Match(found) => found == id,
        Resolution::Choose { candidates, .. } => candidates.iter().any(|c| c == id),
        Resolution::Unknown | Resolution::NotNamed => false,
    }
}

/// The small letters and digits of a name.
fn squashed(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

#[track_caller]
fn assert_none(failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn every_full_name_with_its_brand_is_answered_or_offered() {
    let catalog = catalog();
    let mut failures = Vec::new();
    for entry in catalog.entries() {
        for name in full_names(entry) {
            let message = format!("{} {name}", entry.brand);
            let result = catalog.resolve(&message);
            if !offers(&result, &entry.id) {
                failures.push(format!("{message}: {result:?}"));
            }
        }
    }
    assert_none(&failures);
}

#[test]
fn every_full_name_without_its_brand_is_offered_or_is_too_little_to_be_one() {
    let catalog = catalog();
    let mut failures = Vec::new();
    for entry in catalog.entries() {
        for name in full_names(entry) {
            let result = catalog.resolve(name);
            let number = name.chars().all(|c| c.is_ascii_digit());
            let generic = listed(GENERIC, &name.to_lowercase());
            let short = name.chars().filter(|c| c.is_alphabetic()).count() < 4;
            let allowed = offers(&result, &entry.id)
                || (result == Resolution::NotNamed && (number || generic || short));
            if !allowed {
                failures.push(format!("{} | {name}: {result:?}", entry.brand));
            }
        }
    }
    assert_none(&failures);
}

/// One mistake of each kind in a word of five letters or more.
fn mistakes(word: &str) -> Vec<String> {
    let letters: Vec<char> = word.chars().collect();
    let middle = letters.len() / 2;
    let mut all = Vec::new();
    let mut dropped = letters.clone();
    dropped.remove(middle);
    all.push(dropped);
    let mut doubled = letters.clone();
    doubled.insert(middle, letters[middle]);
    all.push(doubled);
    let mut swapped = letters.clone();
    swapped.swap(middle - 1, middle);
    all.push(swapped);
    for wrong in ['x', 'e'] {
        let mut substituted = letters.clone();
        substituted[middle] = wrong;
        all.push(substituted);
    }
    let mut first = letters.clone();
    first.remove(0);
    all.push(first);
    all.into_iter()
        .map(String::from_iter)
        .filter(|mistaken| mistaken != word)
        .collect()
}

/// The text with one mistake in one of its long words, in every way of [`mistakes`].
fn mistaken(text: &str) -> Vec<String> {
    // "é" is the only accented letter of the catalog. An accent left out is not a mistake.
    let text = text.to_lowercase().replace('é', "e");
    let mut all = Vec::new();
    let mut start = 0;
    for run in text.split_inclusive(|c: char| !c.is_alphabetic()) {
        let word = run.trim_end_matches(|c: char| !c.is_alphabetic());
        if word.chars().count() >= 5 {
            for wrong in mistakes(word) {
                let mut message = text.clone();
                message.replace_range(start..start + word.len(), &wrong);
                all.push(message);
            }
        }
        start += run.len();
    }
    all
}

// A long word is a word of a full name with five letters or more, the shortest rule 8 corrects.
#[test]
fn one_mistake_in_a_long_word_is_never_answered_at_once() {
    let catalog = catalog();
    let names: HashSet<String> = catalog
        .entries()
        .iter()
        .flat_map(|entry| full_names(entry).map(|name| squashed(name)))
        .collect();
    let mut failures = Vec::new();
    let (mut tried, mut offered) = (0, 0);
    for entry in catalog.entries() {
        for name in full_names(entry) {
            for wrong in mistaken(name) {
                for message in [format!("{} {wrong}", entry.brand), wrong.clone()] {
                    let result = catalog.resolve(&message);
                    tried += 1;
                    offered += usize::from(offers(&result, &entry.id));
                    if matches!(result, Resolution::Match(_)) && !names.contains(&squashed(&wrong))
                    {
                        failures.push(format!("{message}: {result:?}"));
                    }
                }
            }
        }
    }
    println!("{offered} of {tried} mistaken names still offer their entry");
    assert_none(&failures);
}

#[test]
fn one_mistake_in_a_long_word_of_a_brand_is_never_answered_at_once() {
    let catalog = catalog();
    let mut failures = Vec::new();
    for entry in catalog.entries() {
        for name in full_names(entry) {
            for brand in mistaken(&entry.brand) {
                let message = format!("{brand} {name}");
                let result = catalog.resolve(&message);
                if matches!(result, Resolution::Match(_)) {
                    failures.push(format!("{message}: {result:?}"));
                }
            }
        }
    }
    assert_none(&failures);
}

const WORKSHOP: [&str; 48] = [
    "no prende en frio",
    "se apaga cuando acelero",
    "como cambio las pastillas de freno",
    "cual es el torque de la culata",
    "que aceite de motor lleva",
    "cuanto aceite le pongo al motor",
    "aceite 10w40 o 20w50",
    "que liquido dot 4 sirve",
    "la bateria de 12 v no carga",
    "calibracion de valvulas admision 0.10 mm",
    "presion de llantas 32 psi",
    "el embrague patina en tercera",
    "hace un ruido en la cadena",
    "bota humo blanco por el escape",
    "se recalienta subiendo la loma",
    "el ralenti queda muy alto",
    "como sincronizo los carburadores",
    "no da chispa la bujia",
    "cambio de filtro de aire cada cuantos km",
    "tiene 45000 km y vibra mucho",
    "el velocimetro no marca",
    "las direccionales no encienden",
    "se funde el fusible principal",
    "donde va el sensor de oxigeno",
    "como mido la compresion del cilindro",
    "que medida tienen los anillos",
    "la suspension delantera bota aceite",
    "necesito el diagrama electrico",
    "parpadea el testigo de inyeccion",
    "codigo de falla 12 en el tablero",
    "como purgo el freno trasero",
    "la palanca de cambios quedo dura",
    "gasta demasiada gasolina",
    "el arranque gira pero no enciende",
    "cada cuanto se cambia el refrigerante",
    "torque del piñon de salida 90 nm",
    "la onda del sensor sale cortada",
    "baja la potencia despues de media hora",
    "revisar la sonda lambda",
    "se le bajan las revoluciones al frenar",
    "el platino esta quemado",
    "modelo 2019, falla al encender",
    "juego de la direccion muy flojo",
    "como tensiono la cadena de distribucion",
    "que voltaje debe dar el regulador a 5000 rpm",
    "no entra neutro con el motor caliente",
    "huele a gasolina por debajo del tanque",
    "hola, me puedes ayudar con una duda",
];

#[test]
fn a_copy_number_after_a_name_is_left_out_and_confirmed() {
    let result = catalog().resolve("yamaha fzs10x (3c3l) (2)");
    assert!(
        matches!(result, Resolution::Choose { .. }) && offers(&result, "yamaha-fzs10x-3c3l"),
        "{result:?}"
    );
}

const VARIANT: &str = "adventure black cafe classic cross custom dakar deluxe edition elite enduro \
    limited max motard naked plus racer racing rally scrambler special sport street supermoto \
    tourer touring trail";

#[test]
fn a_version_word_after_a_full_name_is_never_answered_at_once() {
    let catalog = catalog();
    let names: HashSet<String> = catalog
        .entries()
        .iter()
        .flat_map(|entry| full_names(entry).map(|name| squashed(name)))
        .collect();
    let mut failures = Vec::new();
    for entry in catalog.entries() {
        // "(Hero)" is a brand, so it stands between its name and the word, and rule 11 does not
        // reach over a brand.
        for name in full_names(entry).filter(|name| *name != "ECO Deluxe CD100 (Hero)") {
            for variant in VARIANT.split_whitespace() {
                let longer = format!("{name} {variant}");
                let message = format!("{} {longer}", entry.brand);
                let result = catalog.resolve(&message);
                if matches!(result, Resolution::Match(_)) && !names.contains(&squashed(&longer)) {
                    failures.push(format!("{message}: {result:?}"));
                }
            }
        }
    }
    assert_none(&failures);
}

#[test]
fn workshop_sentences_without_a_motorcycle_name_none() {
    let catalog = catalog();
    let mut failures = Vec::new();
    for message in WORKSHOP {
        let result = catalog.resolve(message);
        if result != Resolution::NotNamed {
            failures.push(format!("{message}: {result:?}"));
        }
    }
    assert_none(&failures);
}

#[test]
fn a_message_of_10000_characters_is_resolved_within_a_second() {
    let catalog = catalog();
    let names: String = catalog
        .entries()
        .iter()
        .map(|entry| format!("{} {} y ", entry.brand, entry.model))
        .collect();
    let typos: String = catalog
        .entries()
        .iter()
        .flat_map(|entry| mistaken(&entry.model))
        .map(|message| format!("{message} "))
        .collect();
    let messages = [
        names,
        typos,
        WORKSHOP.join(" y "),
        "pulzar 200 ".repeat(1_000),
        "honda cb 1 2 3 4 5 6 7 8 9 ".repeat(400),
        "a".repeat(10_000),
        (0..3_000).map(|n| format!("cb{n} ")).collect(),
        // Numbers and short words that one mention can run over.
        "1 ".repeat(5_000),
        "3 v 5 ".repeat(2_000),
        "gn 125 r 1 2 ".repeat(800),
        // Words that are all different, and mentions that are all different and in no name.
        (0..2_000_u32)
            .map(|n| {
                let letter = |shift| char::from(b'a' + (n / shift % 26) as u8);
                format!("mo{}{}{}r ", letter(676), letter(26), letter(1))
            })
            .collect(),
        (0..1_500)
            .map(|n| format!("pulsar {} ", 3_000 + n))
            .collect(),
        (0..1_500)
            .map(|n| format!("honda xq {} ", 3_000 + n))
            .collect(),
    ];
    for message in messages {
        let message: String = message.chars().cycle().take(10_000).collect();
        let start = Instant::now();
        catalog.resolve(&message);
        let took = start.elapsed();
        let begin: String = message.chars().take(40).collect();
        println!("{took:?} {begin}");
        assert!(took < Duration::from_secs(1), "{took:?}: {begin}");
    }
}

#[test]
fn a_name_that_starts_with_a_stop_word_has_it_joined() {
    let catalog = catalog();
    let mut failures = Vec::new();
    for entry in catalog.entries() {
        for name in full_names(entry) {
            let lower = name.to_lowercase();
            let word: String = lower.chars().take_while(|c| c.is_alphabetic()).collect();
            if listed(STOP, &word) {
                let after = &lower[word.len()..];
                let after = after.strip_prefix('-').unwrap_or(after);
                if !after.starts_with(char::is_alphanumeric) {
                    failures.push(name.clone());
                }
            }
        }
    }
    assert_none(&failures);
}
