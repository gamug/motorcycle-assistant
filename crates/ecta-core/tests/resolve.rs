//! Resolution of the motorcycle a message names. Every brand and model here is invented.

use std::time::{Duration, Instant};

use ecta_core::{Catalog, ChoiceReason, Resolution};
use ecta_testkit::CATALOG_JSON;

use ChoiceReason::{Ambiguous, Corrected, Incomplete};
use Resolution::{NotNamed, Unknown};

fn invented() -> Catalog {
    Catalog::from_json(CATALOG_JSON).expect("a valid catalog")
}

/// A catalog of these brands and models, with the ID `brand-model`.
fn of(motorcycles: &[(&str, &str)]) -> Catalog {
    let entries: Vec<String> = motorcycles
        .iter()
        .map(|(brand, model)| {
            format!(
                r#"{{"id":"{brand}-{model}","brand":"{brand}","model":"{model}","aliases":[],"sources":[]}}"#
            )
        })
        .collect();
    let text = format!(
        r#"{{"schema":1,"version":1,"entries":[{}]}}"#,
        entries.join(",")
    );
    Catalog::from_json(&text).expect("a valid catalog")
}

fn found(id: &str) -> Resolution {
    Resolution::Match(id.to_owned())
}

fn choose(reason: ChoiceReason, ids: &[&str]) -> Resolution {
    Resolution::Choose {
        candidates: ids.iter().map(|&id| id.to_owned()).collect(),
        reason,
    }
}

#[track_caller]
fn check(catalog: &Catalog, message: &str, expected: Resolution) {
    assert_eq!(catalog.resolve(message), expected, "{message}");
}

const TRAIL: &str = "norvik-trail-250";
const NS: &str = "norvik-trail-ns250";
const CARGO: &str = "lumo-cargo-150";
const CARGO_S: &str = "lumo-cargo-150s";
const VSTRIKE: &str = "tal-vex-vstrike-400";
const KESTREL_200: &str = "kestrel-200";
const KESTREL_400: &str = "kestrel-sport-400";

#[test]
fn a_full_unique_name_is_answered_at_once() {
    let catalog = invented();
    for message in ["norvik tr 250", "no prende mi TR250", "TR-250 cc"] {
        check(&catalog, message, found(TRAIL));
    }
    check(&catalog, "trail ns 250", found(NS));
    check(&catalog, "la AGUILA 150 se apaga", found(CARGO));
    check(&catalog, "águila-150", found(CARGO));
    check(&catalog, "lumo cargo 150 (s)", found(CARGO_S));
}

#[test]
fn groups_join_and_a_brand_may_have_two_words() {
    let catalog = invented();
    for message in ["vstrike 400", "tal vex vstrike 400", "talvex vstrike 400"] {
        check(&catalog, message, found(VSTRIKE));
    }
    check(&catalog, "tal-vex", choose(Incomplete, &[VSTRIKE]));
    // "strike" alone is no catalog word, so rule 8 corrects it, although "v strike" is one.
    check(&catalog, "v strike 400", choose(Corrected, &[VSTRIKE]));

    // One typed group equals two of a name, and two equal one.
    let catalog = of(&[("Lumo", "V-Strike 400")]);
    for message in ["vstrike 400", "v strike 400", "V-Strike400"] {
        check(&catalog, message, found("Lumo-V-Strike 400"));
    }
}

#[test]
fn a_name_in_more_than_one_motorcycle_is_asked() {
    let catalog = invented();
    check(
        &catalog,
        "norvik trail 250",
        choose(Incomplete, &[TRAIL, NS]),
    );
    check(&catalog, "cargo 150", choose(Incomplete, &[CARGO, CARGO_S]));
    check(&catalog, "vstrike", choose(Incomplete, &[VSTRIKE]));
}

#[test]
fn two_motorcycles_in_one_message_are_ambiguous() {
    let catalog = invented();
    check(
        &catalog,
        "kestrel ks 400 y lumo cargo 150 (s)",
        choose(Ambiguous, &[KESTREL_400, CARGO_S]),
    );
    check(&catalog, "ks 400, ks 400", found(KESTREL_400));
}

#[test]
fn a_brand_alone_offers_all_its_motorcycles() {
    let catalog = invented();
    for message in [
        "kestrel",
        "mi kestrel no prende hace 3 dias",
        "que liquido dot 4 usa mi kestrel",
        "aceite sae 90 para kestrel",
    ] {
        check(
            &catalog,
            message,
            choose(Incomplete, &[KESTREL_200, KESTREL_400]),
        );
    }
}

#[test]
fn a_name_that_is_only_a_number_needs_its_brand_and_is_confirmed() {
    let catalog = invented();
    check(&catalog, "200", NotNamed);
    check(&catalog, "kestrel 200", choose(Incomplete, &[KESTREL_200]));
}

#[test]
fn a_typing_mistake_is_confirmed() {
    let catalog = invented();
    for message in ["vstrik 400", "bstrike 400", "vsrtike 400", "vstrikke 400"] {
        check(&catalog, message, choose(Corrected, &[VSTRIKE]));
    }
    check(&catalog, "norbik tr 250", choose(Corrected, &[TRAIL]));
    check(
        &catalog,
        "kestrl",
        choose(Corrected, &[KESTREL_200, KESTREL_400]),
    );
}

#[test]
fn workshop_words_are_never_corrected() {
    let catalog = of(&[("Londa", "Wave 100")]);
    check(&catalog, "ronda", NotNamed);
    check(&catalog, "konda", choose(Corrected, &["Londa-Wave 100"]));
}

#[test]
fn at_most_eight_corrections_are_offered() {
    let models: Vec<String> = "abcdefghij".chars().map(|c| format!("Zorr{c}")).collect();
    let motorcycles: Vec<(&str, &str)> = models.iter().map(|m| ("Lumo", m.as_str())).collect();
    let catalog = of(&motorcycles);
    let Resolution::Choose { candidates, reason } = catalog.resolve("zorrx") else {
        panic!("not a choice");
    };
    assert_eq!(reason, Corrected);
    assert_eq!(candidates.len(), 8);
    assert_eq!(candidates.last().map(String::as_str), Some("Lumo-Zorrh"));
}

#[test]
fn a_wrong_code_or_brand_offers_choices_to_confirm() {
    let catalog = invented();
    // Step a, after an unknown word.
    check(
        &catalog,
        "lumo cbz 150",
        choose(Incomplete, &[CARGO, CARGO_S]),
    );
    // Step b: another brand has the family.
    check(
        &catalog,
        "kestrel trail 250",
        choose(Corrected, &[TRAIL, NS]),
    );
    // Step c: the family and the number, without the code.
    check(
        &catalog,
        "norvik trail nz250",
        choose(Corrected, &[TRAIL, NS]),
    );
    // Step d: no family.
    check(&catalog, "lumo tr 250", choose(Corrected, &[TRAIL]));
    check(
        &catalog,
        "kestrel ks 200",
        choose(Corrected, &[KESTREL_200]),
    );
}

#[test]
fn a_motorcycle_that_is_not_covered_is_unknown() {
    let catalog = invented();
    for message in [
        "trail 205",
        "norvik trail 205",
        "kestrel sport zz 500",
        "kestrel 999",
        "kestrel zz 500",
        "ks 150",
        "kestrel sport 999",
    ] {
        check(&catalog, message, Unknown);
    }
    check(
        &catalog,
        "ks 400 y trail 205",
        choose(Ambiguous, &[KESTREL_400]),
    );
}

/// Brands and models as in the examples of rules 9 and 10. No Honda has a 250.
fn examples() -> Catalog {
    of(&[
        ("Honda", "CB190R"),
        ("Honda", "Wave 110"),
        ("Bajaj", "Pulsar 200 UG"),
        ("Yamaha", "XT250"),
    ])
}

const CB: &str = "Honda-CB190R";
const WAVE: &str = "Honda-Wave 110";
const PULSAR: &str = "Bajaj-Pulsar 200 UG";

#[test]
fn a_brand_and_a_number_it_does_not_have_are_unknown() {
    let catalog = examples();
    for message in [
        "honda 250",
        "honda cbz 250",
        "honda 333",
        "honda-333",
        "honda 333cc",
        "honda 50",
        "honda 2500",
        "honda aa bb cc dd 333",
        "honda aa bb dd 333",
        "hnoda 333",
    ] {
        check(&catalog, message, Unknown);
    }
    check(&catalog, "honda cbz 190", choose(Incomplete, &[CB]));
    check(
        &catalog,
        "yamaha pulsar 200 ug",
        choose(Corrected, &[PULSAR]),
    );
}

#[test]
fn a_number_apart_from_the_brand_leaves_it_alone() {
    let catalog = examples();
    for message in [
        "mi honda no prende hace 60 dias",
        "mi honda no prende hace 3 dias",
        "honda 49",
        "honda 2501",
        "honda aa bb dd ee 333",
        "honda, 333",
        "honda de 333",
        "honda 12 v 333",
        "333 honda",
    ] {
        check(&catalog, message, choose(Incomplete, &[WAVE, CB]));
    }
}

#[test]
fn a_brand_that_is_not_covered_is_unknown() {
    let catalog = examples();
    for message in [
        "vespa 150",
        "mi vespa no prende",
        "moto guzzi v7",
        "gasgas 300",
    ] {
        check(&catalog, message, Unknown);
    }
    check(
        &catalog,
        "vespa 150 o pulsar 200 ug",
        choose(Ambiguous, &[PULSAR]),
    );
    check(&catalog, "vespa o honda", choose(Ambiguous, &[WAVE, CB]));
}

#[test]
fn a_brand_that_is_not_covered_is_never_corrected() {
    // "vespa" is one letter from "vespx".
    let catalog = of(&[("Lumo", "Vespx 150")]);
    check(&catalog, "vespa 150", Unknown);
}

/// The motorcycles of the examples of the later changes to rules 4, 6, 8 and 9.
fn workshop() -> Catalog {
    of(&[
        ("KTM", "Duke 390"),
        ("Bajaj", "Pulsar NS200"),
        ("Bajaj", "Pulsar 180"),
        ("Honda", "XR150L"),
        ("Honda", "Wave NF100"),
        ("Yamaha", "YZF-R15 (54C1)"),
        ("Lumo", "Sierra 125"),
        ("Lumo", "AK 125 SC Sierra"),
        ("Lumo", "B15"),
        ("Lumo", "R15 B"),
        ("Tal-Vexon", "Cometa 90"),
    ])
}

const DUKE: &str = "KTM-Duke 390";
const NS200: &str = "Bajaj-Pulsar NS200";
const P180: &str = "Bajaj-Pulsar 180";
const XR: &str = "Honda-XR150L";

#[test]
fn words_may_stand_anywhere_when_candidates_are_looked_for() {
    let catalog = workshop();
    check(
        &catalog,
        "sierra 125",
        choose(Incomplete, &["Lumo-Sierra 125", "Lumo-AK 125 SC Sierra"]),
    );
    check(&catalog, "b15", found("Lumo-B15"));
    check(
        &catalog,
        "yamaha r15",
        choose(Incomplete, &["Yamaha-YZF-R15 (54C1)"]),
    );
}

#[test]
fn a_word_of_a_brand_is_corrected() {
    let catalog = workshop();
    check(&catalog, "hondda xr150l", choose(Corrected, &[XR]));
    check(
        &catalog,
        "tal vexxon cometa 90",
        choose(Corrected, &["Tal-Vexon-Cometa 90"]),
    );
}

#[test]
fn an_ordinary_word_before_a_mention_can_be_its_brand() {
    let catalog = workshop();
    check(&catalog, "la onda xr150l", choose(Corrected, &[XR]));
    check(&catalog, "la onda se corta en la duke 390", found(DUKE));
    check(&catalog, "la onda duke 390", found(DUKE));
}

#[test]
fn one_corrected_word_beside_another_mention_is_dropped() {
    let catalog = workshop();
    check(
        &catalog,
        "la duke 390 no prende, toca oprimir pulsra dos veces",
        found(DUKE),
    );
    check(&catalog, "pulzar", choose(Corrected, &[P180, NS200]));
    check(
        &catalog,
        "pulzar 200 o duke 390",
        choose(Corrected, &[DUKE, NS200]),
    );
}

#[test]
fn a_repeated_mention_is_dropped() {
    let catalog = workshop();
    check(
        &catalog,
        "la pulsar ns200 no prende, la pulsar tiene chispa",
        found(NS200),
    );
    check(
        &catalog,
        "pulsar ns200 o pulsar 200",
        choose(Ambiguous, &[NS200]),
    );
}

#[test]
fn a_word_beside_the_brand_is_a_mention() {
    let catalog = workshop();
    check(
        &catalog,
        "honda wave",
        choose(Incomplete, &["Honda-Wave NF100"]),
    );
    check(
        &catalog,
        "honda xr150l, revisar la wave del escape",
        found(XR),
    );
}

#[test]
fn a_model_that_is_not_covered_is_unknown_with_what_follows_it() {
    let catalog = of(&[("Yamaha", "NMAX155"), ("Bajaj", "Pulsar 200 UG")]);
    for message in [
        "yamaha aerox 155",
        "aerox 155",
        "mi yamaha aerox no prende",
        "forza 300 abs",
    ] {
        check(&catalog, message, Unknown);
    }
    check(
        &catalog,
        "aerox 155 o pulsar 200 ug",
        choose(Ambiguous, &["Bajaj-Pulsar 200 UG"]),
    );
}

#[test]
fn a_model_that_is_not_covered_is_never_corrected() {
    // "aerox" is one letter from "aerux".
    let catalog = of(&[("Lumo", "Aerux 150")]);
    check(&catalog, "aerox 150", Unknown);
}

#[test]
fn a_small_last_number_beside_another_is_left_out_and_confirmed() {
    let catalog = of(&[
        ("Bajaj", "Pulsar NS200"),
        ("Bajaj", "Pulsar 200 UG"),
        ("Yamaha", "FZ 25"),
    ]);
    check(
        &catalog,
        "la pulsar ns200 3 meses parada",
        choose(Corrected, &["Bajaj-Pulsar NS200"]),
    );
    check(
        &catalog,
        "pulsar 200 ug 2",
        choose(Corrected, &["Bajaj-Pulsar 200 UG"]),
    );
    for message in ["fz 16", "pulsar 205", "pulsar 205 3 meses parada"] {
        check(&catalog, message, Unknown);
    }
}

#[test]
fn a_version_word_after_a_full_name_is_confirmed() {
    let catalog = of(&[("KTM", "Duke 390"), ("Honda", "XR150L")]);
    check(
        &catalog,
        "ktm duke 390 adventure",
        choose(Incomplete, &["KTM-Duke 390"]),
    );
    check(
        &catalog,
        "honda xr150l rally",
        choose(Incomplete, &["Honda-XR150L"]),
    );
    check(
        &catalog,
        "honda xr150l pierde aceite",
        found("Honda-XR150L"),
    );
    check(
        &catalog,
        "la duke 390 de rally no prende",
        found("KTM-Duke 390"),
    );
    check(
        &catalog,
        "honda xr150l, sport o normal",
        found("Honda-XR150L"),
    );
}

#[test]
fn a_mention_before_a_version_word_does_not_repeat_another() {
    let catalog = of(&[("Lumo", "Cometa")]);
    for message in [
        "lumo cometa, la cometa adventure",
        "lumo cometa adventure, la cometa",
    ] {
        check(&catalog, message, choose(Ambiguous, &["Lumo-Cometa"]));
    }
    check(&catalog, "lumo cometa, la cometa", found("Lumo-Cometa"));
}

#[test]
fn a_small_last_number_is_left_out_before_the_later_steps() {
    let catalog = of(&[
        ("Honda", "XR150L"),
        ("Honda", "CB150"),
        ("Bajaj", "Pulsar 200 UG"),
    ]);
    for message in ["honda xr 150 l 2", "honda xr150l 3 meses parada"] {
        check(&catalog, message, choose(Corrected, &["Honda-XR150L"]));
    }
    check(&catalog, "pulsar 205 3 meses parada", Unknown);
    // Only a number under 50 is left out.
    check(&catalog, "pulsar 200 ug 300", Unknown);
}

#[test]
fn numbers_of_the_workshop_are_not_motorcycles() {
    let catalog = of(&[
        ("Lumo", "RS 40"),
        ("Lumo", "AB 4"),
        ("Lumo", "W 250"),
        ("Lumo", "V 12"),
    ]);
    for message in [
        "aceite rs 10w40",
        "aceite rs 20w-40",
        "sae 40",
        "dot4 ab",
        "api-4 ab",
        "iso 4 ab",
        "rs 0.40",
        "rs 40,5",
        "rs del 2015",
        "w 250 km",
        "v 12 v",
        "rs, 40",
        "rs\n40",
        "rs. 40",
        "rs/40",
    ] {
        check(&catalog, message, NotNamed);
    }
    check(&catalog, "rs-40", found("Lumo-RS 40"));
    check(&catalog, "rs (40)", found("Lumo-RS 40"));
}

#[test]
fn a_year_that_a_name_has_is_not_masked() {
    let catalog = of(&[("Lumo", "GT 2000")]);
    check(&catalog, "gt 2000", found("Lumo-GT 2000"));
}

#[test]
fn a_stop_word_starts_a_name_only_when_joined() {
    let catalog = of(&[("Lumo", "EN125"), ("Lumo", "E-Storm")]);
    check(&catalog, "en125", found("Lumo-EN125"));
    check(&catalog, "en-125", found("Lumo-EN125"));
    check(&catalog, "e-storm", found("Lumo-E-Storm"));
    check(&catalog, "en 125", NotNamed);
    check(&catalog, "e storm", NotNamed);
}

#[test]
fn a_generic_word_alone_is_not_a_motorcycle() {
    let catalog = of(&[("Lumo", "Sport"), ("Lumo", "Boxer")]);
    check(&catalog, "sport", NotNamed);
    check(&catalog, "boxer", found("Lumo-Boxer"));
    check(&catalog, "lumo sport", found("Lumo-Sport"));
}

#[test]
fn brand_words_are_not_part_of_a_name() {
    let catalog = of(&[("Lumo", "Deluxe CD100 (Kestrel)"), ("Kestrel", "200")]);
    check(
        &catalog,
        "lumo deluxe cd100",
        found("Lumo-Deluxe CD100 (Kestrel)"),
    );
}

#[test]
fn text_without_a_motorcycle_names_none() {
    let catalog = invented();
    for message in [
        "",
        "  ¿? ",
        "como cambio las pastillas de freno",
        "12345678901234567890",
    ] {
        check(&catalog, message, NotNamed);
    }
}

#[test]
fn a_very_long_message_is_resolved_within_a_second() {
    let catalog = invented();
    for piece in [
        "norvik trail 250 y ",
        "vstrik 400 bstrike ",
        "v strike tr 1 2 3 ",
        "trail trail ",
        "a",
    ] {
        let message: String = piece.chars().cycle().take(10_000).collect();
        let start = Instant::now();
        catalog.resolve(&message);
        assert!(start.elapsed() < Duration::from_secs(1), "{piece}");
    }
}
