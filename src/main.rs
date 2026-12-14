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
        if path == "/analysis" || path.starts_with("/analysis/") {
            let (status, body) = analysis::page(path);
            return (status, "text/html; charset=utf-8", body);
        }
        if let Some((content_type, body)) = asset(path) {
            return (200, content_type, body.into());
        }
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
