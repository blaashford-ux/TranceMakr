"""Check an installed TranceMakr the way Claude would use it.

Usage: smoke.py <installed app> <connector>
Connecting and listing tools must not open the app; using a tool must."""
import json, pathlib, subprocess, sys, threading, time

app, connector = sys.argv[1], sys.argv[2]

def running():
    out = subprocess.run(["tasklist", "/FI", "IMAGENAME eq trancemakr.exe"], capture_output=True, text=True).stdout
    return "trancemakr.exe" in out

def stop():
    subprocess.run(["taskkill", "/F", "/IM", "trancemakr.exe"], capture_output=True)

# Open it once, as a person would, so it records where it is installed.
first = subprocess.Popen([app])
record = pathlib.Path.home() / ".trancemakr" / "app.txt"
for _ in range(120):
    if record.exists():
        break
    time.sleep(0.5)
assert record.exists(), "the app did not start"
stop()
first.wait(timeout=30)

bridge = subprocess.Popen([connector], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
watchdog = threading.Timer(90, bridge.kill)
watchdog.start()

def send(message):
    bridge.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
    bridge.stdin.flush()

def reply(number):
    for line in bridge.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            return message["result"]
    sys.exit("the connector closed without answering")

try:
    send({"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18",
          "capabilities": {}, "clientInfo": {"name": "smoke", "version": "1"}}})
    reply(1)
    send({"method": "notifications/initialized"})
    send({"id": 2, "method": "tools/list"})
    assert len(reply(2)["tools"]) >= 29
    time.sleep(3)
    assert not running(), "connecting opened the app"
    send({"id": 3, "method": "tools/call", "params": {"name": "get_project", "arguments": {}}})
    text = reply(3)["content"][0]["text"]
    assert "Sine" in text, text
    assert running()
    send({"id": 4, "method": "tools/call", "params": {"name": "get_track", "arguments": {}}})
    track = reply(4)["content"][0]["text"]
    assert "sections" in track, track
    send({"id": 5, "method": "tools/call", "params": {"name": "export",
          "arguments": {"sound": "Sine", "formats": ["wav", "flac", "mp3"]}}})
    saved = reply(5)["content"][0]["text"]
    assert saved.startswith("Saved") and ".mp3" in saved, saved
    print("ok:", text, saved)
finally:
    watchdog.cancel()
    bridge.kill()
    stop()
