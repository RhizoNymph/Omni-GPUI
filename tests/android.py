"""Exercise only an explicitly named disposable Pixel 5 AVD on API 36."""
import json
import os
import re
from pathlib import Path
import subprocess
import time
from xml.etree import ElementTree

serial = os.environ.get("OMNI_EMULATOR", "emulator-5582")
inbox = os.environ.get("OMNI_TEST_APP") == "inbox"
app = "inbox" if inbox else "studio"
package = "dev.omni.app_inbox" if inbox else "dev.omni.gallery"
activity = package + "/dev.omni.gallery.OmniActivity"


def adb(*args):
    return subprocess.check_output(["adb", "-s", serial, *map(str, args)], timeout=45)


def shell(*args):
    return adb("shell", *args).decode().strip()


def screenshot(name):
    Path("target", name + ".png").write_bytes(adb("exec-out", "screencap", "-p"))


def snapshot():
    return json.loads(shell("run-as", package, "cat", f"files/{app}.json"))


def check_record(rev, cutoff):
    for _ in range(25):
        data = snapshot()
        if data["revision"] == rev and data["rows"][0]["cutoff"] == cutoff:
            return
        time.sleep(.2)
    raise AssertionError((data, rev, cutoff))


def inspect():
    shell("uiautomator", "dump", "/data/local/tmp/omni.xml")
    data = adb("exec-out", "cat", "/data/local/tmp/omni.xml")
    Path(f"target/{app}-android-tree.xml").write_bytes(data)
    return {e.attrib.get("content-desc") or e.attrib.get("text"):e.attrib["bounds"]
            for e in ElementTree.fromstring(data).iter("node")}


def tap_label(label):
    inspect()
    time.sleep(.5)
    labels = inspect()
    assert label in labels, labels
    left, top, right, bottom = map(int, re.findall(r"-?\d+", labels[label]))
    shell("input", "tap", (left + right) // 2, (top + bottom) // 2)
    time.sleep(1)


def replies():
    screenshot("inbox-android")
    tap_label("Enter text…")
    time.sleep(1)
    assert "mInputShown=true" in shell("dumpsys", "input_method")
    shell("input", "text", "Hello")
    time.sleep(.75)
    shell("input", "tap", 974, 228)
    time.sleep(1)
    assert snapshot()["rows"][0]["reply"] == "Hello"
    tap_label("Mark ready")
    data = snapshot()
    assert data["rows"][0]["ready"] and data["revision"] == 2, data
    print("Android Replies IME, local draft and guarded command passed")


def smoke():
    if not serial.startswith("emulator-") or adb("emu", "avd", "name").splitlines()[0] != b"OmniTest":
        raise RuntimeError("Requires a disposable emulator named OmniTest")
    assert "1080x2340" in shell("wm", "size")
    assert "440" in shell("wm", "density")
    apk = os.environ.get("OMNI_APK", f"dist/{app}/android/omni-x86_64-debug.apk")
    adb("install", "--no-incremental", "-r", apk)
    shell("pm", "clear", package)
    shell("am", "start", "-W", "-n", activity)
    time.sleep(4)
    pid = shell("pidof", package)
    if inbox:
        return replies()
    screenshot("studio-android")
    shell("input", "tap", 951, 1267)
    time.sleep(.75)
    check_record(1, 63)
    shell("input", "tap", 770, 1268)
    time.sleep(2.5)
    screenshot("android-ime")
    assert "mInputShown=true" in shell("dumpsys", "input_method")
    shell("input", "text", "37")
    time.sleep(.5)
    shell("input", "tap", 974, 228)
    check_record(2, 37)
    time.sleep(1)
    shell("input", "tap", 974, 398)
    check_record(3, 63)
    time.sleep(.75)
    shell("input", "swipe", 170, 1268, 285, 1268, 450)
    time.sleep(.75)
    data = snapshot()
    assert data["revision"] == 4 and 81 <= data["rows"][0]["cutoff"] <= 84, data
    shell("input", "tap", 974, 398)
    check_record(5, 63)
    shell("input", "swipe", 170, 1268, 170, 726, 450)
    time.sleep(.5)
    check_record(5, 63)
    shell("input", "keyevent", "KEYCODE_HOME")
    time.sleep(.75)
    shell("am", "start", "-W", "-n", activity)
    time.sleep(1)
    assert shell("pidof", package) == pid
    assert package in shell("dumpsys", "activity", "top")
    check_record(5, 63)
    inspect()
    time.sleep(.5)
    labels = inspect()
    time.sleep(.5)
    assert shell("pidof", package) == pid
    assert {"Studio", "Undo", "Increase Base cutoff", "Edit Base cutoff · 63 %"} <= labels.keys(), labels
    assert int(re.findall(r"-?\d+", labels["Increase Base cutoff"])[1]) < 1160, labels
    print("Android step, IME, exact entry, undo, touch scrub, scrolling and resume passed")
    print("Accessibility labels", sorted(s for s in labels if s))


if __name__ == "__main__":
    smoke()
