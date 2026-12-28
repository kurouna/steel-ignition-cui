"""画面の記録(frames.bin)と音(同じ名前の .wav、無ければ音なし)を MP4 にする。必要なのは Python 3 と Edge / Chrome だけ。

    python tools/record/record.py frames.bin out.mp4 [--stills 0,120]
    python tools/record/record.py frames.bin out.webp --webp 始め,終わり,何枚おき,幅,倍速[,色の刻み]

frames.bin はゲーム本体の --demo で書き出す。ブラウザは専用の一時設定で隠して開き、終わったら閉じる。
"""
import argparse, http.server, os, shutil, subprocess, sys, tempfile, threading
from urllib.parse import parse_qs, urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
PLACES = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe",
          "google-chrome", "chromium", "microsoft-edge", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"]


def main():
    a = argparse.ArgumentParser()
    a.add_argument("frames"); a.add_argument("out"); a.add_argument("--stills", default=""); a.add_argument("--webp", default=""); a.add_argument("--timeout", type=int, default=500)
    a = a.parse_args()
    exe = next((shutil.which(p) or p for p in PLACES if shutil.which(p) or os.path.exists(p)), None)
    if not exe: sys.exit("Edge か Chrome が見つからない")
    done, fail = threading.Event(), []

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def reply(self, body=b"", kind="text/plain"):
            self.send_response(200); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
        def do_GET(self):
            p = urlparse(self.path).path
            f = {"/": (os.path.join(HERE, "record.html"), "text/html"), "/frames.bin": (a.frames, "application/octet-stream"), "/frames.wav": (os.path.splitext(a.frames)[0] + ".wav", "audio/wav")}.get(p)
            if not f or not os.path.exists(f[0]): self.send_error(404); return
            with open(f[0], "rb") as h: self.reply(h.read(), f[1])
        def do_POST(self):
            u = urlparse(self.path); b = self.rfile.read(int(self.headers["Content-Length"]))
            if u.path == "/video":
                with open(a.out, "wb") as h: h.write(b)
            elif u.path == "/still":
                with open(f"{os.path.splitext(a.out)[0]}-{parse_qs(u.query)['n'][0]}.png", "wb") as h: h.write(b)
            elif u.path == "/progress": print("frame", b.decode(), flush=True)
            elif u.path == "/fail": fail.append(b.decode())
            self.reply()
            if u.path in ("/video", "/fail"): done.set()

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    prof = tempfile.mkdtemp(prefix="si-record-")
    br = subprocess.Popen([exe, "--headless", f"--user-data-dir={prof}", "--no-first-run", "--disable-background-timer-throttling", f"http://127.0.0.1:{srv.server_port}/?stills={a.stills}&webp={a.webp}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    ok = done.wait(a.timeout)
    if os.name == "nt": subprocess.run(["taskkill", "/PID", str(br.pid), "/T", "/F"], capture_output=True)
    else: br.kill()
    srv.shutdown(); shutil.rmtree(prof, ignore_errors=True)
    if fail: sys.exit("失敗: " + fail[0])
    if not ok: sys.exit("時間切れ")
    print(a.out, os.path.getsize(a.out) // 1024, "kB")


if __name__ == "__main__": main()
