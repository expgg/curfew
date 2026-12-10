use std::borrow::Cow;

use wry::http::{Request, Response, header::CONTENT_TYPE};

struct EmbeddedAsset {
    path: &'static str,
    mime: &'static str,
    bytes: &'static [u8],
}

const ASSETS: &[EmbeddedAsset] = &[
    EmbeddedAsset {
        path: "index.html",
        mime: "text/html; charset=utf-8",
        bytes: include_bytes!("../ui/index.html"),
    },
    EmbeddedAsset {
        path: "styles/tokens.css",
        mime: "text/css; charset=utf-8",
        bytes: include_bytes!("../ui/styles/tokens.css"),
    },
    EmbeddedAsset {
        path: "styles/chassis.css",
        mime: "text/css; charset=utf-8",
        bytes: include_bytes!("../ui/styles/chassis.css"),
    },
    EmbeddedAsset {
        path: "styles/flip-clock.css",
        mime: "text/css; charset=utf-8",
        bytes: include_bytes!("../ui/styles/flip-clock.css"),
    },
    EmbeddedAsset {
        path: "styles/controls.css",
        mime: "text/css; charset=utf-8",
        bytes: include_bytes!("../ui/styles/controls.css"),
    },
    EmbeddedAsset {
        path: "styles/overlay.css",
        mime: "text/css; charset=utf-8",
        bytes: include_bytes!("../ui/styles/overlay.css"),
    },
    EmbeddedAsset {
        path: "scripts/bridge.js",
        mime: "application/javascript; charset=utf-8",
        bytes: include_bytes!("../ui/scripts/bridge.js"),
    },
    EmbeddedAsset {
        path: "scripts/audio.js",
        mime: "application/javascript; charset=utf-8",
        bytes: include_bytes!("../ui/scripts/audio.js"),
    },
    EmbeddedAsset {
        path: "scripts/flip-digit.js",
        mime: "application/javascript; charset=utf-8",
        bytes: include_bytes!("../ui/scripts/flip-digit.js"),
    },
    EmbeddedAsset {
        path: "scripts/timer-engine.js",
        mime: "application/javascript; charset=utf-8",
        bytes: include_bytes!("../ui/scripts/timer-engine.js"),
    },
    EmbeddedAsset {
        path: "scripts/input-handler.js",
        mime: "application/javascript; charset=utf-8",
        bytes: include_bytes!("../ui/scripts/input-handler.js"),
    },
    EmbeddedAsset {
        path: "scripts/main.js",
        mime: "application/javascript; charset=utf-8",
        bytes: include_bytes!("../ui/scripts/main.js"),
    },
];

pub fn handle_protocol(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let raw_path = request.uri().path();
    let rel_path = match raw_path.trim_start_matches('/') {
        "" => "index.html",
        other => other,
    };

    if let Some(asset) = ASSETS.iter().find(|a| a.path == rel_path) {
        return Response::builder()
            .status(200)
            .header(CONTENT_TYPE, asset.mime)
            .body(Cow::Borrowed(asset.bytes))
            .expect("valid asset response");
    }

    Response::builder()
        .status(404)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Cow::Borrowed(&b"Not Found"[..]))
        .expect("valid 404 response")
}
