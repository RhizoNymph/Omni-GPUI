"""Launch the Linux binary in a private Xvfb and interact through XTest."""
import ctypes as c
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


def smoke():
    name = os.environ.get("OMNI_TEST_APP", "studio")
    if name not in {"studio", "inbox", "gridshift", "parcel", "letterpress", "relay", "pulse"}:
        raise ValueError("Unknown sample")
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, OMNI_DATA=tmp, OMNI_EXPORT_DIR=tmp)
        env.pop("WAYLAND_DISPLAY", None)
        env["XDG_SESSION_TYPE"] = "x11"
        x = subprocess.Popen(["Xvfb", "-displayfd", "1", "-screen", "0", "1120x760x24",
                              "-nolisten", "tcp"], stdout=subprocess.PIPE)
        app = None
        try:
            number = int(x.stdout.readline())
            env["DISPLAY"] = f":{number}"
            app = subprocess.Popen([os.environ.get("OMNI_BIN", f"dist/{name}/desktop/omni-gpui")], env=env)
            x11 = c.CDLL("libX11.so.6")
            xtest = c.CDLL("libXtst.so.6")
            x11.XOpenDisplay.restype = c.c_void_p
            display = c.c_void_p(x11.XOpenDisplay(env["DISPLAY"].encode()))
            assert display.value

            def click(left, top, end=None):
                xtest.XTestFakeMotionEvent(display, 0, left, top, 0)
                for down in [1, 0]:
                    xtest.XTestFakeButtonEvent(display, 1, down, 0)
                    if down and end is not None:
                        x11.XFlush(display)
                        time.sleep(.15)
                        xtest.XTestFakeMotionEvent(display, 0, end, top, 0)
                        x11.XFlush(display)
                        time.sleep(.15)
                x11.XFlush(display)

            time.sleep(3)
            assert app.poll() is None, "Desktop process exited before rendering"
            subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "x11grab",
                            "-i", env["DISPLAY"], "-frames:v", "1", "-y",
                            f"target/{name}-linux.png"], check=True)
            path = Path(tmp, name + ".json")
            cases = {
                "gridshift": ([(950, 308, 837)], 0, "shift", -7),
                "parcel": ([(600,206), (600,206), (60,242), (780,546), (775,591)], 511, "sealed", True),
                "letterpress": ([(158,239), (524,501)], 2, "approved", True),
                "relay": ([(860,288)], 0, "provider", "Beacon"),
                "pulse": ([(307,508)], 0, "pattern", True),
            }
            if name in cases:
                steps, index, field, expected = cases[name]
                for step in steps:
                    click(*step)
                    time.sleep(.45)
                record = json.loads(path.read_text())
                actual = record["rows"][index][field]
                if field == "pattern":
                    actual = actual["tracks"][3]["steps"][0]
                    click(176,253)
                    time.sleep(.6)
                    wav, = Path(tmp).glob("loop-*.wav")
                    assert wav.read_bytes()[:4] == b"RIFF" and wav.stat().st_size == 106710
                assert record["app"] == name and actual == expected, (actual, expected)
                print(name, "Linux input and persistence passed")
                return
            if name == "inbox":
                click(245, 313)
                time.sleep(.4)
                for ch in "hello":
                    code = x11.XKeysymToKeycode(display, ord(ch))
                    for down in [1, 0]:
                        xtest.XTestFakeKeyEvent(display, code, down, 0)
                    x11.XFlush(display)
                    time.sleep(.05)
                click(1075, 34)
                time.sleep(.5)
                assert json.loads(path.read_text())["rows"][0]["reply"] == "hello"
                click(221, 426)
                time.sleep(.5)
                assert json.loads(path.read_text())["rows"][0]["ready"]
                print("Linux text entry and guarded command passed")
                return
            click(1072, 396)
            for _ in range(50):
                if path.exists():
                    break
                time.sleep(.1)
            assert json.loads(path.read_text())["rows"][0]["cutoff"] == 63
            click(720, 77)
            for _ in range(50):
                if json.loads(path.read_text())["revision"] == 2:
                    break
                time.sleep(.1)
            result = json.loads(path.read_text())
            assert result["revision"] == 2 and result["rows"][0]["cutoff"] == 62
            print("Linux input, cross-surface undo and local storage passed")
        finally:
            if app is not None:
                app.terminate()
                app.wait(timeout=5)
            x.terminate()
            x.wait(timeout=5)


if __name__ == "__main__":
    smoke()
