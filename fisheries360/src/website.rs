use axum::{extract::Path, http::{header, StatusCode}, response::{IntoResponse, Response}};

// Explicit allowlist keeps the public website separate from the authenticated workspace.
pub async fn asset(Path(name): Path<String>) -> Response {
    let (mime, bytes): (&str, &'static [u8]) = match name.as_str() {
        "nl-access.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-access.html")),
        "nl-business.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-business.html")),
        "nl-demo.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-demo.html")),
        "nl-features.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-features.html")),
        "nl-fish.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-fish.html")),
        "nl-guide.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-guide.html")),
        "nl-index.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-index.html")),
        "nl-operations.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-operations.html")),
        "nl-reports.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-reports.html")),
        "nl-water.html" => ("text/html; charset=utf-8", include_bytes!("../website/nl-water.html")),
        "features.html" => ("text/html; charset=utf-8", include_bytes!("../website/features.html")),
        "fish.html" => ("text/html; charset=utf-8", include_bytes!("../website/fish.html")),
        "reports.html" => ("text/html; charset=utf-8", include_bytes!("../website/reports.html")),
        "cages.html" => ("text/html; charset=utf-8", include_bytes!("../website/cages.html")),
        "cages.webp" => ("image/webp", include_bytes!("../website/cages.webp")),
        "system.webp" => ("image/webp", include_bytes!("../website/system.webp")),
        "scene.htm" => ("text/html; charset=utf-8", include_bytes!("../website/scene.htm")),
        "access.html" => ("text/html; charset=utf-8", include_bytes!("../website/access.html")),
        "business.html" => ("text/html; charset=utf-8", include_bytes!("../website/business.html")),
        "demo.html" => ("text/html; charset=utf-8", include_bytes!("../website/demo.html")),
        "guide.html" => ("text/html; charset=utf-8", include_bytes!("../website/guide.html")),
        "index.html" => ("text/html; charset=utf-8", include_bytes!("../website/index.html")),
        "instrument-sans-400-normal.woff2" => ("font/woff2", include_bytes!("../website/instrument-sans-400-normal.woff2")),
        "instrument-sans-500-normal.woff2" => ("font/woff2", include_bytes!("../website/instrument-sans-500-normal.woff2")),
        "instrument-sans-600-normal.woff2" => ("font/woff2", include_bytes!("../website/instrument-sans-600-normal.woff2")),
        "mark.svg" => ("image/svg+xml", include_bytes!("../website/mark.svg")),
        "OFL.txt" => ("text/plain; charset=utf-8", include_bytes!("../website/OFL.txt")),
        "operations.html" => ("text/html; charset=utf-8", include_bytes!("../website/operations.html")),
        "ponds.webp" => ("image/webp", include_bytes!("../website/ponds.webp")),
        "rohu.webp" => ("image/webp", include_bytes!("../website/rohu.webp")),
        "site.css" => ("text/css; charset=utf-8", include_bytes!("../website/site.css")),
        "site.js" => ("text/javascript; charset=utf-8", include_bytes!("../website/site.js")),
        "water.html" => ("text/html; charset=utf-8", include_bytes!("../website/water.html")),
        "water.webp" => ("image/webp", include_bytes!("../website/water.webp")),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let mut response = ([(header::CONTENT_TYPE, mime)], bytes).into_response();
    if name == "scene.htm" {
        response.extensions_mut().insert(PondScene);
    }
    response
}

#[derive(Clone)]
pub struct PondScene;

// Only this non-interactive, opaque-origin frame can load remote artwork.
pub const SCENE_POLICY: &str = concat!(
    "sandbox allow-scripts; default-src 'none'; frame-ancestors 'self'; base-uri 'none'; ",
    "script-src 'unsafe-inline' https://cdn.jsdelivr.net/npm/three@0.170.0/; ",
    "style-src 'unsafe-inline'; img-src https://images.higgs.ai blob: data:; ",
    "media-src https://d8j0ntlcm91z4.cloudfront.net; ",
    "connect-src https://d8j0ntlcm91z4.cloudfront.net blob: data:"
);
