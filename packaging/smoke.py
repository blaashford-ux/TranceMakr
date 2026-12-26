"""Talk to the packaged connector the way Claude does. It must open the app."""
import json, subprocess, sys, threading

bridge = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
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
    send({"id": 2, "method": "tools/call", "params": {"name": "get_project", "arguments": {}}})
    text = reply(2)["content"][0]["text"]
    assert "Sine" in text, text
    print("ok:", text)
finally:
    watchdog.cancel()
    bridge.kill()
    subprocess.run(["taskkill", "/F", "/IM", "trancemakr.exe"], check=False)
