#!/usr/bin/env python3
"""Makes a new store with the example notes of docs/screenshots/examples.json, through the MCP
tools of the command-line tool (chaoz mcp over stdio).

Usage:
    scripts/example-store.py CHAOZ STORE

CHAOZ is the command-line tool, STORE a path that does not exist yet.
"""
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
EXAMPLES = os.path.join(HERE, "..", "docs", "screenshots", "examples.json")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    tool, store = sys.argv[1:]
    if os.path.exists(store):
        sys.exit(f"{store} exists: give a new path")
    p = subprocess.Popen([tool, "--store", store, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    n = 0

    def rpc(method, params):
        nonlocal n
        n += 1
        p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params}) + "\n")
        p.stdin.flush()
        reply = json.loads(p.stdout.readline())
        if "error" in reply or reply.get("result", {}).get("isError"):
            sys.exit(f"{method}: {reply}")
        return reply["result"]

    def call(name, **args):
        return rpc("tools/call", {"name": name, "arguments": args})["structuredContent"]

    rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "example-store", "version": "1"}})
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")

    def add(note, parent, items):
        for text, state, children in items:
            args = {"note": note, "text": text, "task": bool(state)}
            if parent:
                args["parent"] = parent
            item = call("add_item", **args)["id"]
            if state == "done":
                call("check_item", note=note, item=item, done=True)
            add(note, item, children)

    with open(EXAMPLES) as f:
        for note in json.load(f)["notes"]:
            nid = call("create_note", text=note["text"])["id"]
            add(nid, None, note.get("items", []))
    p.stdin.close()
    p.wait()


if __name__ == "__main__":
    main()
