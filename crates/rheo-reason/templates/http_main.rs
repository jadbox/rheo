use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

pub fn route_response(method: &str, path: &str) -> (u16, &'static str) {
    if method.eq_ignore_ascii_case("{method}") && path == "{path}" {
        (200, "{body}")
    } else {
        (404, "not found")
    }
}

fn handle(mut stream: TcpStream) {
    let mut buffer = [0u8; 2048];
    let read = stream.read(&mut buffer).unwrap_or(0);
    let request = String::from_utf8_lossy(&buffer[..read]);
    let line = request.lines().next().unwrap_or("");
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("").split('?').next().unwrap_or("");
    let (status, body) = route_response(method, path);
    let reason = if status == 200 { "OK" } else { "Not Found" };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn main() {
    if std::env::var_os("RHEO_DEMO").is_some() {
        let (status, body) = route_response("{method}", "{path}");
        println!("demo: HTTP {status} {body}");
        return;
    }
    let address = std::env::var("RHEO_HTTP_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let listener = TcpListener::bind(&address).expect("bind http listener");
    for stream in listener.incoming().flatten() {
        handle(stream);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_route_returns_its_body_and_unknown_route_is_404() {
        assert_eq!(route_response("{method}", "{path}"), (200, "{body}"));
        assert_eq!(route_response("{method}", "/missing"), (404, "not found"));
    }
}
