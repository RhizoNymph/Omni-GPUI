"""Use only the disposable reference AVD and local example packages."""
import sys
import time
import android as device


def run(key):
    device.app = key
    device.package = package = "dev.omni.app_" + key
    device.adb("install", "--no-incremental", "-r", f"dist/{key}/android/omni-x86_64-debug.apk")
    device.shell("pm", "clear", package)
    device.shell("am", "start", "-W", "-n", package + "/dev.omni.gallery.OmniActivity")
    time.sleep(4)
    device.screenshot(key + "-android")
    if key == "gridshift":
        device.tap_label("Decrease Start offset")
        assert device.snapshot()["rows"][0]["shift"] == -1
    elif key == "parcel":
        device.tap_label("Pack")
        device.tap_label("Pack remainder")
        device.tap_label("Seal parcel")
        data = device.snapshot()["rows"][0]
        assert data["sealed"] and data["packed"] == data["required"]
    elif key == "letterpress":
        device.tap_label("Type")
        device.shell("input", "swipe", 780, 1850, 780, 1050, 400)
        time.sleep(.8)
        device.tap_label("Approve label")
        assert device.snapshot()["rows"][2]["approved"]
    elif key == "relay":
        device.tap_label("Beacon")
        assert device.snapshot()["rows"][0]["provider"] == "Beacon"
    elif key == "pulse":
        device.tap_label("Kick step 1")
        assert not device.snapshot()["rows"][0]["pattern"]["tracks"][0]["steps"][0]
        device.tap_label("Export WAV")
        device.screenshot("pulse-export-android")
        # On API 36 the emulator shell can read the app-specific external folder,
        # but run-as has a different storage view. Only use it for private files.
        for prefix, folder in (((), f"/sdcard/Android/data/{package}/files"), (("run-as", package), "files")):
            names = device.adb("exec-out", *prefix, "ls", "-1", folder).decode().splitlines()
            files = [name for name in names if name.startswith("loop-") and name.endswith(".wav")]
            if files:
                data = device.adb("exec-out", *prefix, "cat", folder + "/" + files[0])
                assert data[:4] == b"RIFF" and len(data) == 106710, (data[:4], len(data))
                break
        else:
            raise AssertionError("Pulse did not export a WAV")
        assert device.snapshot()["revision"] == 1
    assert device.snapshot()["app"] == key
    print(key, "Android input and persistence passed", flush=True)


if __name__ == "__main__":
    if not device.serial.startswith("emulator-") or device.adb("emu","avd","name").splitlines()[0] != b"OmniTest":
        raise RuntimeError("Requires the disposable OmniTest emulator")
    assert "1080x2340" in device.shell("wm","size")
    assert "440" in device.shell("wm","density")
    examples = ("gridshift", "parcel", "letterpress", "relay", "pulse")
    for name in sys.argv[1:] or examples:
        if name not in examples:
            raise ValueError("Unknown sample")
        run(name)
