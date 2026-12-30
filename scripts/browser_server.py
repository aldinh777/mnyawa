"""Serve the local browser build with compression and conditional requests."""

from functools import lru_cache
import gzip
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re

DIST = Path(__file__).resolve().parents[1] / "apps/browser/dist"
TYPES = {
    "index.html": "text/html; charset=utf-8",
    "licenses.txt": "text/plain; charset=utf-8",
    "core.wasm": "application/wasm",
    "vault.wasm": "application/wasm",
    "app.js": "text/javascript; charset=utf-8",
    "app.css": "text/css",
    "themes.css": "text/css",
    "dosis.woff2": "font/woff2",
    "symbols.svg": "image/svg+xml",
    "mark.svg": "image/svg+xml",
}


@lru_cache(maxsize=24)
def representation(path, version, compressed):
    # The file version in the cache key lets a running server pick up rebuilds.
    data = path.read_bytes()
    if compressed:
        data = gzip.compress(data, compresslevel=6, mtime=0)
    return data, '"' + sha256(data).hexdigest() + '"'


def asset(name, encoding):
    path = DIST / name
    info = path.stat()
    compressed = name != "dosis.woff2" and any(
        re.fullmatch(r"gzip(?:\s*;\s*q=(?:1(?:\.0*)?|0\.\d*[1-9]\d*))?", item.strip(), re.I)
        for item in encoding.split(",")
    )
    data, tag = representation(path, (info.st_mtime_ns, info.st_size), compressed)
    return data, tag, compressed


class BrowserHandler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_HEAD(self):
        self.serve(False)

    def do_GET(self):
        self.serve(True)

    def serve(self, body):
        name = self.path.partition("?")[0].removeprefix("/") or "index.html"
        if name not in TYPES:
            return self.send_error(404)
        try:
            data, tag, compressed = asset(name, self.headers.get("Accept-Encoding", ""))
        except FileNotFoundError:
            return self.send_error(404)
        unchanged = self.headers.get("If-None-Match") == tag
        self.send_response(304 if unchanged else 200)
        self.send_header("Vary", "Accept-Encoding")
        self.send_header("ETag", tag)
        self.send_header("Cache-Control", "no-cache")
        if not unchanged:
            self.send_header("Content-Type", TYPES[name])
            self.send_header("Content-Length", str(len(data)))
            if compressed:
                self.send_header("Content-Encoding", "gzip")
        self.end_headers()
        if body and not unchanged:
            self.wfile.write(data)


if __name__ == "__main__":
    for name in ("index.html", "app.js", "core.wasm"):
        asset(name, "gzip")
    with ThreadingHTTPServer(("0.0.0.0", 4173), BrowserHandler) as server:
        print("Serving http://127.0.0.1:4173 on all IPv4 interfaces", flush=True)
        server.serve_forever()
