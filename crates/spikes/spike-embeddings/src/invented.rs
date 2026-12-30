//! Passages and questions about a motorcycle that does not exist. Nothing comes from a manual.

pub struct Text {
    pub id: String,
    pub language: &'static str,
    pub text: String,
}

/// One passage for each topic, half in each language.
const TOPICS: [(&str, &str, &str); 8] = [
    (
        "brake-fluid",
        "es",
        "Sustitución del líquido de frenos de la Ferrata 300. Vacíe el depósito delantero por \
         el purgador de la pinza, rellene con líquido nuevo DOT 4 y purgue hasta que no salgan \
         burbujas. No mezcle líquidos ni deje que caiga sobre la pintura.",
    ),
    (
        "chain-slack",
        "en",
        "Drive chain slack of the Ferrata 300. With the motorcycle on its side stand, measure \
         the free play midway between the sprockets; it should be 30 to 40 mm. Loosen the rear \
         axle nut and turn both adjusters by the same amount.",
    ),
    (
        "spark-plug",
        "es",
        "Bujía de la Ferrata 300. Retire la pipa, limpie el alojamiento y extraiga la bujía con \
         la llave de 16 mm. La separación entre electrodos debe ser de 0,8 mm. Enrósquela a \
         mano antes de apretar.",
    ),
    (
        "oil-filter",
        "en",
        "Engine oil and filter change on the Ferrata 300. Warm the engine, remove the drain \
         plug and the filter cover, fit a new filter with its seal lightly oiled and refill \
         with 1.4 litres of 10W-40.",
    ),
    (
        "coolant",
        "es",
        "Purga del circuito de refrigeración de la Ferrata 300. Con el motor frío, llene el \
         radiador despacio, afloje el tornillo de purga de la bomba de agua hasta que salga \
         refrigerante sin aire y complete el vaso de expansión.",
    ),
    (
        "tyre-pressure",
        "en",
        "Tyre pressures of the Ferrata 300, measured cold: 2.0 bar at the front and 2.2 bar at \
         the rear when riding alone, 2.5 bar at the rear with a passenger or luggage.",
    ),
    (
        "valve-clearance",
        "es",
        "Reglaje de válvulas de la Ferrata 300. Ponga el pistón en el punto muerto superior en \
         compresión y mida con galgas: admisión 0,10 mm y escape 0,15 mm. Ajuste con el tornillo \
         y bloquee la contratuerca.",
    ),
    (
        "battery",
        "en",
        "Charging the battery of the Ferrata 300. Disconnect the negative lead first, charge the \
         12 V battery at no more than 0.9 A, and check after resting that it shows at least \
         12.6 V before fitting it again.",
    ),
];

/// A question for each topic in each language: the topic it asks about, and the question.
const QUERIES: [(&str, &str, &str); 16] = [
    ("brake-fluid", "es", "¿Cómo cambio el líquido de frenos?"),
    ("brake-fluid", "en", "How do I replace the brake fluid?"),
    ("chain-slack", "es", "¿Qué holgura debe tener la cadena?"),
    (
        "chain-slack",
        "en",
        "How much play should the drive chain have?",
    ),
    (
        "spark-plug",
        "es",
        "¿Qué separación llevan los electrodos de la bujía?",
    ),
    ("spark-plug", "en", "What is the spark plug gap?"),
    (
        "oil-filter",
        "es",
        "¿Cuánto aceite lleva el motor al cambiar el filtro?",
    ),
    (
        "oil-filter",
        "en",
        "How much oil does the engine take with a new filter?",
    ),
    ("coolant", "es", "¿Cómo se purga el aire del refrigerante?"),
    (
        "coolant",
        "en",
        "How do I bleed air from the cooling system?",
    ),
    ("tyre-pressure", "es", "¿Qué presión llevan los neumáticos?"),
    ("tyre-pressure", "en", "What tyre pressure should I use?"),
    (
        "valve-clearance",
        "es",
        "¿Cuál es la holgura de las válvulas?",
    ),
    ("valve-clearance", "en", "What are the valve clearances?"),
    ("battery", "es", "¿Cómo cargo la batería?"),
    ("battery", "en", "How should I charge the battery?"),
];

/// Sentences the longer passages are put together from, to time passages of a realistic length.
const SENTENCES: [(&str, &str); 2] = [
    (
        "es",
        "Antes de empezar, coloque la motocicleta sobre una superficie firme y plana.|Deje que \
         el motor se enfríe por completo.|Limpie la zona para que no entre suciedad.|Sustituya \
         las juntas y arandelas que haya retirado.|Apriete los tornillos en cruz y en dos \
         pasadas.|Compruebe que no haya fugas después de una prueba corta.|Guarde las piezas en \
         el orden en que las desmontó.|Use guantes y gafas de protección.|Anote el kilometraje \
         en la hoja de mantenimiento.|Si la pieza está deformada o gastada, cámbiela.",
    ),
    (
        "en",
        "Before starting, put the motorcycle on firm and level ground.|Let the engine cool down \
         completely.|Clean the area so that no dirt gets in.|Replace every gasket and washer you \
         removed.|Tighten the bolts crosswise in two passes.|Check for leaks after a short test \
         ride.|Keep the parts in the order you took them off.|Wear gloves and eye protection.|\
         Write the mileage on the maintenance sheet.|If the part is bent or worn, replace it.",
    ),
];

const BULK: usize = 256;
const BULK_CHARS: usize = 900;

pub fn topics() -> Vec<Text> {
    TOPICS
        .iter()
        .map(|&(id, language, text)| Text {
            id: id.to_owned(),
            language,
            text: text.to_owned(),
        })
        .collect()
}

/// Each with the topic that answers it.
pub fn queries() -> Vec<(Text, &'static str)> {
    QUERIES
        .iter()
        .map(|&(topic, language, text)| {
            let query = Text {
                id: format!("{topic}-{language}"),
                language,
                text: text.to_owned(),
            };
            (query, topic)
        })
        .collect()
}

/// The same passages every time: the order of the sentences comes from the passage's number.
pub fn bulk() -> Vec<Text> {
    (0..BULK)
        .map(|number| {
            let (language, sentences) = SENTENCES[number % 2];
            let sentences: Vec<&str> = sentences.split('|').collect();
            let mut state = number as u32 + 1;
            let mut text = format!("Procedimiento {number}.");
            while text.chars().count() < BULK_CHARS {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                text.push(' ');
                text.push_str(sentences[(state >> 16) as usize % sentences.len()]);
            }
            Text {
                id: format!("bulk-{number:03}"),
                language,
                text,
            }
        })
        .collect()
}
