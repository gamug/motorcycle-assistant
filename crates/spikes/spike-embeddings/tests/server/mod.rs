//! A local server that stands in for the model's host, with faults on request.
// Each test program uses a part of it.
#![allow(dead_code)]

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};

/// What happens to the next request for a file. Without one the file is served as asked.
pub enum Fault {
    /// Sends this many bytes of the body and closes the connection.
    Cut(usize),
    /// Sends this many bytes of the body and then nothing, keeping the connection open.
    Stall(usize),
    /// Answers 200 with the whole file although a range was asked for.
    IgnoreRange,
    /// Answers 206 with a range that starts at the beginning.
    WrongRange,
    Status(u16),
    /// Sends the file without saying its length, ending it by closing the connection.
    NoLength,
    /// Announces one byte more than it sends and keeps the connection open.
    Overstated,
    /// Ends the answer in order after this many bytes of the body, and announces that length.
    Short(usize),
    /// The same without saying any length.
    ShortUnannounced(usize),
    /// Answers 200 with these bytes, whatever was asked.
    Whole(Vec<u8>),
    /// Never answers.
    Silent,
    /// Sends the body in eight pieces with this wait before each.
    Trickle(Duration),
}

#[derive(Default)]
struct Plan {
    files: BTreeMap<String, Vec<u8>>,
    faults: BTreeMap<String, VecDeque<Fault>>,
    requests: Vec<String>,
}

pub struct Server {
    address: SocketAddr,
    plan: Arc<Mutex<Plan>>,
}

/// Invented content that differs with the seed.
pub fn bytes(seed: u32, length: usize) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect()
}

pub fn sha256(content: &[u8]) -> String {
    Sha256::digest(content)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Server {
    pub fn start(revision: &str, files: Vec<(&str, Vec<u8>)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listens");
        let address = listener.local_addr().expect("an address");
        let plan = Arc::new(Mutex::new(Plan {
            files: files
                .into_iter()
                .map(|(path, content)| (path.to_owned(), content))
                .collect(),
            ..Plan::default()
        }));
        let shared = plan.clone();
        let prefix = format!("/resolve/{revision}/");
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (plan, prefix) = (shared.clone(), prefix.clone());
                thread::spawn(move || answer(stream, &plan, &prefix));
            }
        });
        Self { address, plan }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn serve(&self, path: &str, content: Vec<u8>) {
        let mut plan = self.plan.lock().expect("the plan");
        plan.files.insert(path.to_owned(), content);
    }

    pub fn fault(&self, path: &str, fault: Fault) {
        let mut plan = self.plan.lock().expect("the plan");
        plan.faults
            .entry(path.to_owned())
            .or_default()
            .push_back(fault);
    }

    /// The head of every request so far.
    pub fn requests(&self) -> Vec<String> {
        self.plan.lock().expect("the plan").requests.clone()
    }
}

fn answer(mut stream: TcpStream, plan: &Mutex<Plan>, prefix: &str) {
    let mut head = String::new();
    let mut reader = BufReader::new(stream.try_clone().expect("clones"));
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head).unwrap_or(0) == 0 {
            return;
        }
    }
    let path = head.split_whitespace().nth(1).unwrap_or_default();
    let path = path.strip_prefix(prefix).unwrap_or_default().to_owned();
    let start = head
        .lines()
        .filter_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("range: bytes=")
                .map(str::to_owned)
        })
        .find_map(|range| range.trim_end_matches('-').parse::<usize>().ok());
    let (content, fault) = {
        let mut plan = plan.lock().expect("the plan");
        plan.requests.push(head);
        let fault = plan.faults.get_mut(&path).and_then(VecDeque::pop_front);
        (plan.files.get(&path).cloned(), fault)
    };
    let status = |stream: &mut TcpStream, code: u16| {
        let _ = write!(
            stream,
            "HTTP/1.1 {code} Invented\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
    };
    let Some(content) = content else {
        return status(&mut stream, 404);
    };
    if let Some(Fault::Silent) = fault {
        return thread::sleep(Duration::from_secs(60));
    }
    if let Some(Fault::Status(code)) = fault {
        return status(&mut stream, code);
    }
    if let Some(Fault::Whole(body)) = &fault {
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(body);
        return;
    }
    let from = match fault {
        Some(Fault::IgnoreRange) => None,
        Some(Fault::WrongRange) => Some(0),
        _ => start,
    };
    let (line, body) = match from {
        Some(from) if from < content.len() => (
            format!(
                "206 Partial Content\r\ncontent-range: bytes {from}-{}/{}",
                content.len() - 1,
                content.len()
            ),
            &content[from..],
        ),
        Some(_) => return status(&mut stream, 416),
        None => ("200 OK".to_owned(), &content[..]),
    };
    if let Some(Fault::Overstated) = fault {
        let _ = write!(
            stream,
            "HTTP/1.1 {line}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len() + 1
        );
        let _ = stream.write_all(body);
        let _ = stream.flush();
        return thread::sleep(Duration::from_secs(60));
    }
    let (body, fault) = match fault {
        Some(Fault::Short(sent)) => (&body[..sent.min(body.len())], None),
        Some(Fault::ShortUnannounced(sent)) => {
            (&body[..sent.min(body.len())], Some(Fault::NoLength))
        }
        fault => (body, fault),
    };
    if let Some(Fault::NoLength) = fault {
        let _ = write!(stream, "HTTP/1.1 {line}\r\nconnection: close\r\n\r\n");
        let _ = stream.write_all(body);
        // The end of the body is the end of the stream: closed in order, so that it is not
        // taken for a broken connection.
        let _ = stream.shutdown(Shutdown::Write);
        let _ = std::io::copy(&mut stream, &mut std::io::sink());
        return;
    }
    let header = format!(
        "HTTP/1.1 {line}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }
    match fault {
        Some(Fault::Cut(sent)) => {
            let _ = stream.write_all(&body[..sent.min(body.len())]);
        }
        Some(Fault::Stall(sent)) => {
            let _ = stream.write_all(&body[..sent.min(body.len())]);
            let _ = stream.flush();
            thread::sleep(Duration::from_secs(60));
        }
        Some(Fault::Trickle(wait)) => {
            for piece in body.chunks(body.len().div_ceil(8).max(1)) {
                thread::sleep(wait);
                if stream.write_all(piece).is_err() {
                    return;
                }
            }
        }
        _ => {
            let _ = stream.write_all(body);
        }
    }
}
