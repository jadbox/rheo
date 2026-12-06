use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{SystemTime, UNIX_EPOCH};

const ROUTE: &str = "/roll";

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        let limit = u64::MAX - (u64::MAX % bound);
        loop {
            let value = self.next();
            if value < limit {
                return value % bound;
            }
        }
    }
}

fn roll(rng: &mut Rng, dice: usize, sides: u64) -> (Vec<u32>, u32) {
    let mut faces = Vec::with_capacity(dice);
    let mut total = 0;
    for _ in 0..dice {
        let face = (rng.below(sides) + 1) as u32;
        faces.push(face);
        total += face;
    }
    (faces, total)
}

fn detail(faces: &[u32]) -> String {
    faces
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" + ")
}

fn page(seed: u64) -> String {
    let mut rng = Rng(seed);
    let mut out = String::new();
    let mut notes = String::new();
    out.push_str("hello ");
    {
        let (faces, total) = roll(&mut rng, 2, 6);
        out.push_str(&total.to_string());
        notes.push_str(&format!("<!-- 2d6: {} = {}; seed {} -->\n", detail(&faces), total, seed));
    }
    out.push_str(" and ");
    {
        let (faces, total) = roll(&mut rng, 2, 8);
        out.push_str(&total.to_string());
        notes.push_str(&format!("<!-- 2d8: {} = {}; seed {} -->\n", detail(&faces), total, seed));
    }

    format!("<html>\n<body>\n<p>{out}</p>\n{notes}</body>\n</html>")
}

fn response(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
}

fn serve(stream: &mut TcpStream) -> std::io::Result<()> {
    let mut request = [0u8; 2048];
    let read = stream.read(&mut request)?;
    let request = String::from_utf8_lossy(&request[..read]);
    let path = request.split_whitespace().nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or(path);
    let (status, body) = if path == ROUTE {
        ("200 OK", page(seed()))
    } else {
        (
            "404 Not Found",
            "<html>\n<body>\n<p>not found</p>\n</body>\n</html>".to_string(),
        )
    };
    stream.write_all(response(status, &body).as_bytes())
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0)
}

fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:8080")?;
    for stream in listener.incoming() {
        if let Ok(mut stream) = stream {
            serve(&mut stream)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use std::thread;

    #[test]
    fn a_seed_rolls_the_declared_dice() {
        let mut rng = Rng(42);
        let (faces, total) = roll(&mut rng, 2, 6);
        assert_eq!(faces.len(), 2);
        assert!(faces.iter().all(|face| (1..=6).contains(face)));
        assert_eq!(total, faces.iter().sum());
    }

    #[test]
    fn the_page_is_deterministic_for_a_seed() {
        assert_eq!(page(42), page(42));
        assert!(page(42).contains("seed 42"));
    }



    #[test]
    fn the_route_serves_and_other_paths_do_not() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address: SocketAddr = listener.local_addr().expect("address");
        let server = thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    serve(&mut stream).expect("serve");
                }
            }
        });
        let get = |path: &str| {
            let mut client = TcpStream::connect(address).expect("connect");
            client
                .write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
                .expect("request");
            let mut reply = String::new();
            client.read_to_string(&mut reply).expect("reply");
            reply
        };
        assert!(get(ROUTE).contains("200 OK"));
        if ROUTE != "/" {
            assert!(get("/").contains("404 Not Found"));
        }
        server.join().expect("join");
    }
}
