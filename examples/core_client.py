"""Smoke-test the real player core without network, an account or third-party modules."""
import json
import subprocess
import sys


def main(binary):
    track = {
        "uri": "spotify:track:0000000000000000000001",
        "title": "Fixture",
        "artists": ["Example"],
        "album": None,
        "duration_ms": 60000,
        "explicit": False,
    }
    tracks = [track, track]
    with subprocess.Popen(
        [binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        text=True, encoding="utf-8"
    ) as player:
        def request(number, **command):
            message = {"version": 1, "id": number, "command": command}
            player.stdin.write(json.dumps(message) + "\n")
            player.stdin.flush()
            response = json.loads(player.stdout.readline())
            if response["version"] != 1 or response["id"] != number or "error" in response:
                raise ValueError(response.get("error", "unexpected_response"))
            return response["ok"]["value"]

        selected = request(1, op="select", tracks=tracks, rules={"deduplicate": True})
        desired = [tracks[i]["uri"] for i in selected["indices"]]
        plan = request(2, op="preview", before=[], desired=desired, mode="archive")
        if selected["duplicate_indices"] != [1] or plan["after"] != [track["uri"]]:
            raise ValueError("unexpected_plan")
        print(json.dumps(plan, indent=2))
        player.stdin.close()
        player.wait(timeout=5)
        if player.returncode:
            raise SystemExit(player.returncode)


if __name__ == "__main__":
    main(sys.argv[1])
