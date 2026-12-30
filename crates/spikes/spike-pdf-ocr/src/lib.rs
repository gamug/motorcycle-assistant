//! Spike of TASK-025: text per page through PDFium, and OCR of pages without text through
//! `tesseract.exe`. Nothing here ships, and nothing here writes the text of a page anywhere.

pub mod invented;
pub mod measure;
pub mod ocr;
pub mod pipeline;
