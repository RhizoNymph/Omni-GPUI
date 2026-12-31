"""Serve the five locally built sites and their launcher, bound only to loopback."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from shutil import copyfileobj
from urllib.parse import urlsplit
import argparse

ROOT = Path(__file__).resolve().parents[1]
ROUTES = {"/": (ROOT / "projects" / "index.html", "text/html; charset=utf-8")}
for key in ("gridshift", "parcel", "letterpress", "relay", "pulse"):
    for file, mime in (("index.html", "text/html; charset=utf-8"), ("omni.js", "text/javascript"),
                       ("omni_bg.wasm", "application/wasm"), ("plex.txt", "text/plain")):
        ROUTES[f"/{key}/" + ("" if file == "index.html" else file)] = (ROOT / "dist" / key / "web" / file, mime)


class Gallery(BaseHTTPRequestHandler):
    def do_GET(self):
        path = urlsplit(self.path).path
        if path not in ROUTES:
            return self.send_error(404)
        file, mime = ROUTES[path]
        if not file.is_file():
            return self.send_error(503, "Build the example sites first")
        with file.open("rb") as source:
            self.send_response(200)
            self.send_header("Content-Type", mime)
            self.send_header("Content-Length", str(file.stat().st_size))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            try:
                copyfileobj(source, self.wfile)
            except (BrokenPipeError, ConnectionResetError):
                pass


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8765)
    with ThreadingHTTPServer(("127.0.0.1", parser.parse_args().port), Gallery) as server:
        print(f"Omni examples at http://127.0.0.1:{server.server_port}/", flush=True)
        server.serve_forever()
