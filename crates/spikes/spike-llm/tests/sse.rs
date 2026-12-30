//! The event-stream parser on invented streams.

use spike_llm::sse::{Broken, Parser};

/// Everything a stream gives when it arrives in pieces of this length.
fn events(stream: &[u8], piece: usize) -> Vec<String> {
    let mut parser = Parser::default();
    stream
        .chunks(piece)
        .flat_map(|bytes| parser.push(bytes).expect("a sound stream"))
        .collect()
}

#[test]
fn keep_alive_comments_and_other_fields_give_no_event() {
    let stream =
        b": keep-alive\n\n: keep-alive\n\nevent: message\nid: 1\ndata: one\n\n: x\ndata:two\n\n";
    assert_eq!(events(stream, stream.len()), ["one", "two"]);
}

#[test]
fn a_stream_split_anywhere_even_inside_a_character_reads_the_same() {
    let stream = "data: par ¿de apriete? ñ€🏍\r\n\r\ndata: [DONE]\r\n\r\n".as_bytes();
    for piece in 1..=stream.len() {
        assert_eq!(
            events(stream, piece),
            ["par ¿de apriete? ñ€🏍", "[DONE]"],
            "pieces of {piece}"
        );
    }
}

#[test]
fn a_byte_order_mark_at_the_start_is_skipped() {
    let stream = b"\xef\xbb\xbfdata: one\n\n";
    for piece in 1..=stream.len() {
        assert_eq!(events(stream, piece), ["one"], "pieces of {piece}");
    }
}

#[test]
fn each_kind_of_line_ending_ends_a_line() {
    for stream in [
        &b"data: a\ndata: b\n\n"[..],
        b"data: a\r\ndata: b\r\n\r\n",
        b"data: a\rdata: b\r\r",
    ] {
        for piece in 1..=stream.len() {
            assert_eq!(events(stream, piece), ["a\nb"], "pieces of {piece}");
        }
    }
}

#[test]
fn an_event_cut_off_before_its_blank_line_is_not_given() {
    assert_eq!(events(b"data: one\n\ndata: tw", 4), ["one"]);
    assert_eq!(events(b"data: one\n\ndata: two\n", 4), ["one"]);
}

#[test]
fn bytes_that_are_not_text_are_refused() {
    let mut parser = Parser::default();
    assert_eq!(parser.push(b"data: \xff\n\n"), Err(Broken));
}

#[test]
fn a_line_without_an_end_is_refused_before_it_fills_the_memory() {
    let mut parser = Parser::default();
    let piece = vec![b'a'; 64 * 1024];
    assert!((0..64).any(|_| parser.push(&piece).is_err()));
}
