-- The first schema, exactly as adr-015 sets it.

CREATE TABLE manual (
    id TEXT NOT NULL PRIMARY KEY,
    file TEXT NOT NULL,
    general INTEGER NOT NULL
);

CREATE TABLE manual_motorcycle (
    manual_id TEXT NOT NULL REFERENCES manual (id) ON DELETE CASCADE,
    catalog_entry_id TEXT NOT NULL,
    PRIMARY KEY (manual_id, catalog_entry_id)
);

CREATE TABLE passage (
    manual_id TEXT NOT NULL REFERENCES manual (id) ON DELETE CASCADE,
    page INTEGER NOT NULL,
    chunk INTEGER NOT NULL,
    text TEXT NOT NULL,
    ocr INTEGER NOT NULL,
    PRIMARY KEY (manual_id, page, chunk)
);

CREATE TABLE passage_vector (
    manual_id TEXT NOT NULL,
    page INTEGER NOT NULL,
    chunk INTEGER NOT NULL,
    data BLOB NOT NULL,
    PRIMARY KEY (manual_id, page, chunk),
    FOREIGN KEY (manual_id, page, chunk) REFERENCES passage (manual_id, page, chunk) ON DELETE CASCADE
);

CREATE TABLE index_settings (
    id INTEGER NOT NULL PRIMARY KEY CHECK (id = 1),
    embedding_model TEXT NOT NULL,
    dimensions INTEGER NOT NULL,
    quantization TEXT NOT NULL
);
