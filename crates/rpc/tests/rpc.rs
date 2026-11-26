use std::io::{self, BufReader, ErrorKind, Read};

use tx0_json::{Number, Value};
use tx0_rpc::{Error, HeaderReader, Id, LineReader, Message, codes, write_header_framed, write_line_framed};
use tx0_testkit::{Rng, for_each_seed};

/// A reader that hands out its data in pieces of random size, as pipes do.
struct Chunked {
    data: Vec<u8>,
    at: usize,
    rng: Rng,
}

impl Read for Chunked {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let rest = self.data.len() - self.at;
        let n = rest.min(buf.len()).min(1 + self.rng.index(7));
        buf[..n].copy_from_slice(&self.data[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

fn chunked(data: Vec<u8>, seed: u64) -> BufReader<Chunked> {
    BufReader::with_capacity(16, Chunked { data, at: 0, rng: Rng::new(seed) })
}

fn random_message(rng: &mut Rng) -> Message {
    let id = if rng.chance(1, 2) {
        Id::Number(rng.next_u64().cast_signed())
    } else {
        Id::String(format!("r{}", rng.below(9)))
    };
    let params = rng.chance(1, 2).then(|| {
        Value::Object(vec![
            ("text".into(), Value::String("line\nbreak \"q\" ü".into())),
            ("n".into(), Value::Number(Number::from(rng.below(1000)))),
        ])
    });
    match rng.below(4) {
        0 => Message::Request { id, method: "textDocument/didOpen".into(), params },
        1 => Message::Notification { method: "exit".into(), params },
        2 => {
            Message::Response { id: Some(id), result: Ok(Value::Array(vec![Value::Null, Value::Bool(true)])) }
        }
        _ => Message::Response {
            id: None,
            result: Err(Error { code: codes::PARSE_ERROR, message: "bad".into(), data: params }),
        },
    }
}

#[test]
fn messages_round_trip() {
    for_each_seed(3_000, |seed| {
        let message = random_message(&mut Rng::new(seed));
        assert_eq!(Message::parse(&message.to_json()).unwrap(), message);
    });
}

#[test]
fn both_framings_survive_arbitrary_chunking() {
    for_each_seed(500, |seed| {
        let mut rng = Rng::new(seed);
        let messages: Vec<Message> = (0..rng.below(6)).map(|_| random_message(&mut rng)).collect();
        let mut headed = Vec::new();
        let mut lined = Vec::new();
        for m in &messages {
            write_header_framed(&mut headed, &m.to_json()).unwrap();
            write_line_framed(&mut lined, &m.to_json()).unwrap();
            if rng.chance(1, 3) {
                lined.extend_from_slice(b"\r\n");
            }
        }
        let mut by_header = HeaderReader::new(chunked(headed, seed));
        let mut by_line = LineReader::new(chunked(lined, seed + 1));
        for m in &messages {
            assert_eq!(Message::parse(&by_header.read().unwrap().unwrap()).unwrap(), *m);
            assert_eq!(Message::parse(&by_line.read().unwrap().unwrap()).unwrap(), *m);
        }
        assert!(by_header.read().unwrap().is_none());
        assert!(by_line.read().unwrap().is_none());
    });
}

#[test]
fn malformed_frames_are_errors() {
    let cases: [&[u8]; 6] = [
        b"Content-Length: 5\r\n\r\nabc",
        b"Content-Type: x\r\n\r\n{}",
        b"Content-Length: nope\r\n\r\n",
        b"Content-Length 5\r\n\r\nhello",
        b"Content-Length: 99999999999\r\n\r\n",
        b"Content-Length: 2\r\n\r\n\xff\xfe",
    ];
    for case in cases {
        assert!(HeaderReader::new(case).read().is_err(), "{:?}", String::from_utf8_lossy(case));
    }
    let header = "content-length: 2\r\nX-Other: y\r\n\r\n{}";
    assert_eq!(HeaderReader::new(header.as_bytes()).read().unwrap().as_deref(), Some("{}"));
    assert_eq!(LineReader::new(&b"{}"[..]).read().unwrap_err().kind(), ErrorKind::UnexpectedEof);
}

#[test]
fn random_bytes_never_panic() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut data = b"Content-Length: 10\r\n\r\n".to_vec();
        data.truncate(rng.index(data.len() + 1));
        let mut tail = vec![0; rng.index(40)];
        rng.fill(&mut tail);
        data.extend(tail);
        let _ = HeaderReader::new(&data[..]).read();
        let _ = LineReader::new(&data[..]).read();
        if let Ok(text) = String::from_utf8(data) {
            let _ = Message::parse(&text);
        }
    });
}

#[test]
fn invalid_messages_have_standard_codes() {
    for (text, code) in [
        ("not json", codes::PARSE_ERROR),
        ("[]", codes::INVALID_REQUEST),
        (r#"{"jsonrpc":"1.0","method":"x"}"#, codes::INVALID_REQUEST),
        (r#"{"jsonrpc":"2.0","id":1.5,"method":"x"}"#, codes::INVALID_REQUEST),
        (r#"{"jsonrpc":"2.0","id":null,"method":"x"}"#, codes::INVALID_REQUEST),
        (r#"{"jsonrpc":"2.0","method":"x","params":3}"#, codes::INVALID_REQUEST),
        (r#"{"jsonrpc":"2.0","id":1,"result":1,"error":{"code":1,"message":""}}"#, codes::INVALID_REQUEST),
    ] {
        assert_eq!(Message::parse(text).unwrap_err().code, code, "{text}");
    }
}
