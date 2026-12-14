mod analysis;
mod validation;

use std::{env, error::Error, io::Read};
use tiny_http::{Header, Method, Request, Response, Server};
use validation::{validate, Replay};

const MAX_BODY: usize = 1024 * 1024;
const CSP: &str = "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";

fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    const JS: &str = "text/javascript; charset=utf-8";
    Some(match path {
        "/" => ("text/html; charset=utf-8", include_str!("../index.html")),
        "/styles.css" => ("text/css; charset=utf-8", include_str!("../styles.css")),
        "/app.js" => (JS, include_str!("../app.js")),
        "/position.js" => (JS, include_str!("../position.js")),
        "/feedback.js" => (JS, include_str!("../feedback.js")),
        "/package.json" => ("application/json", include_str!("../package.json")),
        _ => return None,
    })
}

fn handle(request: &mut Request) -> (u16, &'static str, String) {
    const TEXT: &str = "text/plain; charset=utf-8";
    let path = request.url().split('?').next().unwrap_or_default();
    if request.method() == &Method::Get {
        if path == "/native" {
            let sfen = request
                .url()
                .split_once('?')
                .and_then(|(_, q)| q.strip_prefix("sfen="))
                .map(form_decode);
            let (status, body) = analysis::native_page(sfen.as_deref());
            return (status, "text/html; charset=utf-8", body);
        }
        if path == "/analysis" || path.starts_with("/analysis/") {
            let (status, body) = analysis::page(path);
            return (status, "text/html; charset=utf-8", body);
        }
        if let Some((content_type, body)) = asset(path) {
            return (200, content_type, body.into());
        }
    }
    if request.method() == &Method::Post && path == "/native" {
        let mut body = Vec::new();
        if request
            .as_reader()
            .take((MAX_BODY + 1) as u64)
            .read_to_end(&mut body)
            .is_err()
            || body.len() > MAX_BODY
        {
            return (
                400,
                "text/html; charset=utf-8",
                analysis::native_page(None).1,
            );
        }
        let raw = String::from_utf8_lossy(&body);
        let value = raw.strip_prefix("sfen=").unwrap_or(&raw);
        let decoded = form_decode(value);
        let (status, html) = analysis::native_page(Some(&decoded));
        return (status, "text/html; charset=utf-8", html);
    }
    if request.method() != &Method::Post || path != "/api/validate" {
        return (404, TEXT, String::new());
    }

    let json_request = request.headers().iter().any(|header| {
        header.field.equiv("Content-Type")
            && header
                .value
                .as_str()
                .split(';')
                .next()
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"))
    });
    if !json_request {
        return (415, TEXT, "Expected application/json".into());
    }

    let mut body = Vec::new();
    if request
        .as_reader()
        .take((MAX_BODY + 1) as u64)
        .read_to_end(&mut body)
        .is_err()
    {
        return (400, TEXT, "Could not read request".into());
    }
    if body.len() > MAX_BODY {
        return (413, TEXT, "Request too large".into());
    }
    let Ok(replay) = serde_json::from_slice::<Replay>(&body) else {
        return (400, TEXT, "Invalid replay JSON".into());
    };
    match serde_json::to_string(&validate(&replay)) {
        Ok(json) => (200, "application/json", json),
        Err(_) => (500, TEXT, "Could not serialize validation result".into()),
    }
}

fn form_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(high), Some(low)) = (hex_digit(bytes[i + 1]), hex_digit(bytes[i + 2]))
                {
                    out.push(high * 16 + low);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod native_route_tests {
    use super::form_decode;
    #[test]
    fn form_encoding_round_trips_sfen_spaces() {
        assert_eq!(form_decode("3k5%2F9+4P4+b+-+1"), "3k5/9 4P4 b - 1");
    }

    #[test]
    fn malformed_escape_with_multibyte_text_does_not_panic() {
        assert_eq!(form_decode("%あ%G1%"), "%あ%G1%");
    }
}

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let port: u16 = env::var("PORT").unwrap_or_else(|_| "4173".into()).parse()?;
    let server = Server::http(("127.0.0.1", port))?;
    println!("tsume-lab http://{}", server.server_addr());

    for mut request in server.incoming_requests() {
        let (status, content_type, body) = handle(&mut request);
        let mut response = Response::from_string(body).with_status_code(status);
        for (name, value) in [
            ("Content-Type", content_type),
            ("Cache-Control", "no-store"),
            ("Content-Security-Policy", CSP),
            ("X-Content-Type-Options", "nosniff"),
        ] {
            response.add_header(Header::from_bytes(name, value).expect("valid response header"));
        }
        if let Err(error) = request.respond(response) {
            eprintln!("Could not send response: {error}");
        }
    }

    Ok(())
}
