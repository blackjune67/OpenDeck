"""Compare the native snapshot keys against the unchanged reference renderers."""

import dataclasses
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timedelta, timezone
from unittest.mock import patch

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2]))

import button_overlay
import dashboard
import i18n
import market
import pages
import usage
from remote_herdr import StudioState


def snapshot(binary, config, fixture, page, view=None):
    args = [binary, "--config", config, "--snapshot", str(page), "--fixture", fixture]
    if view:
        args += ["--view", view]
    return json.loads(subprocess.check_output(args, text=True))


def market_keys(binary, config, fixture):
    stock = market.Quote("삼성전자", 1.2, "67,100", "005930")
    down = market.Quote("코스닥", -2.1, "11,000")
    sector = market.Quote("전기제품", -0.94, "▲7 ▼4")
    unknown = market.Quote("제약", None, "없는 업종")
    index = market.Quote("USD/KRW", 0.12, value="1,223.4", note="+0.12%")
    by_view = [[stock, down], [down], [sector], [], [unknown], [index]]
    for lang in ("ko", "en"):
        settings = {
            "ui_lang": lang,
            "market": {"enabled": True},
            "device_brightness": 50,
            "input_actions": {"btn:2": "volume_up", "btn:4": "media_next", "btn:7": "none"},
        }
        config.write_text(json.dumps(settings))
        names = {"volume_up": "Volume up", "media_next": "Next track"}
        indices = [market.Index("KOSPI", "2,500.00", 0.12, "OPEN"), market.Index("KOSDAQ", "789.30", -1.2, "CLOSE")]
        with patch.object(i18n, "LANG", lang):
            for i, (view, quotes) in enumerate(zip(market.VIEWS, by_view)):
                for rows in (quotes, None):
                    fixture.write_text(json.dumps({
                        "quotes": [dataclasses.asdict(q) for q in rows] if rows is not None else None,
                        "indices": [dataclasses.asdict(ix) for ix in indices],
                        "breadth": [60, 32],
                    }))
                    nxt = market.VIEW_LABEL[market.VIEWS[(i + 1) % 6]]
                    expected = {**pages.page_market(view, rows), **pages.nav(6, 8, 50, ("보기", f"→ {nxt}"))}
                    expected = button_overlay.overlay_assignments(expected, settings["input_actions"], names.__getitem__)
                    native = snapshot(binary, config, fixture, 6, view)
                    assert native["keys"] == dashboard.screen_keys(expected), (lang, view, native["keys"], dashboard.screen_keys(expected))
                    wide = [row[0] for row in native["wide"]]
                    assert wide == ["KOSPI", "2,500.00", "+0.12%", "KOSDAQ", "789.30", "-1.20%",
                                    "▲ 60", "▼ 32", i18n.tr(f"{market.VIEW_LABEL[view]} · 장중")]


def limit_keys(binary, config, fixture):
    now = datetime.fromtimestamp(1_800_000_000, timezone.utc)
    five, week = timedelta(hours=5), timedelta(days=7)
    reset = lambda td: int((now + td).timestamp())
    data = {"now": int(now.timestamp()),
            "claude": {"rate_limits": {"five_hour": {"used_percentage": 54, "resets_at": reset(five / 5)},
                                       "seven_day": {"used_percentage": 47, "resets_at": reset(week / 4)}}},
            "codex": {"rate_limit": {"primary_window": {"used_percent": 70, "reset_at": reset(-week)},
                                      "secondary_window": {"used_percent": 22, "reset_at": reset(five / 2)}}},
            "agy": {"status": "SUCCESS", "command": {"data": {"groups": [{"name": "one",
                    "buckets": [{"window": "5h", "remaining_fraction": 0.4},
                                {"window": "weekly", "remaining_fraction": 0.98}]}]}}}}
    fixture.write_text(json.dumps(data))
    models = [
        pages.LLM("CLAUDE", "#d97757", pages.Limit(1 - .54, now + five / 5, five), pages.Limit(1 - .47, now + week / 4, week)),
        pages.LLM("CODEX", "#10a37f", pages.Limit(1 - .22, now + five / 2, five), pages.Limit(1 - .70, now - week, week)),
        pages.LLM("AGY", "#7aa2f7", pages.Limit(.4, None, five), pages.Limit(.98, None, week)),
    ]
    for lang in ("ko", "en"):
        config.write_text(json.dumps({"ui_lang": lang}))
        with patch.object(i18n, "LANG", lang), patch.object(pages, "until", lambda dt, at=now: usage.until(dt, at)):
            for page in (1, 2):
                body = pages.page_summary(models, StudioState(True, [], "hooks"), now) if page == 1 else pages.page_grid(models, now)
                expected = dashboard.screen_keys({**body, **pages.nav(page, 8, 80)})
                if page == 1:
                    # OpenDeck keeps agent status on page 3 and reserves this key for service four.
                    expected[8] = {**expected[8], "header": "", "title": "", "sub": ""}
                native = snapshot(binary, config, fixture, page)["keys"]
                assert native == expected, (lang, page, native, expected)


def local_mole(binary, config):
    config.write_text(json.dumps({"ui_lang": "en", "machines": [{"name": "Test Mac", "mole": True}]}))
    snap = json.loads(subprocess.check_output([binary, "--config", config, "--snapshot", "17"], text=True, timeout=30))
    assert snap["keys"][0]["title"].isdigit(), snap["keys"][0]
    assert all(snap["keys"][i]["title"] for i in (7, 8, 9))


def ssh_data(binary, path, config):
    home = path / "home"
    bin_dir = path / "commands"
    bin_dir.mkdir()
    home.mkdir()
    now = int(time.time())
    ssh = bin_dir / "ssh"
    ssh.write_text(r"""#!/bin/bash
set -eu
args=" $* "
[[ "$args" == *' -- fixture-mac '* ]] || exit 255
body=$(cat)
case "$body" in
    *hw.memsize*) printf '%s\n' '17179869184' '22' '34' '209715200' '52428800' '1700000000' ;;
    *'mo status --json'*) echo '{"health_score":87,"top_processes":[{"name":"Fixture CPU","cpu":12}]}' ;;
    *'wc -l'*) printf '%s\n' '2' '1048576' ;;
    *'herdr-core ls --json'*) echo '{"terminals":[]}' ;;
    *'gitat()'*) printf '%s\0' '/worktrees/a/clean' 'topic' '0' '1700000000' 'main' '0' ;;
    *'ps -axo pid='*)
        printf '%s\0' '10' '{"id":"remote","pid":10,"project":"Fixture","host":"Remote","agent":"codex","status":"blocked","top":true,"updated":@NOW@}'
        ;;
    *'agy_usage.json'*) echo '{"checked":@NOW@,"code":0,"payload":{"status":"SUCCESS","command":{"data":{"groups":[{"name":"fixture","buckets":[{"window":"5h","remaining_fraction":0.75},{"window":"weekly","remaining_fraction":0.82}]}]}}}}' ;;
    *) exit 2 ;;
esac
""".replace("@NOW@", str(now)))
    ssh.chmod(0o755)
    env = {**os.environ, "HOME": str(home), "PATH": str(bin_dir) + os.pathsep + os.environ["PATH"]}
    config.write_text(json.dumps({
        "ui_lang": "ko", "machines": [{"name": "Remote", "ssh": "fixture-mac", "mole": True}],
        "studio": {"enabled": True, "host": "fixture-mac", "worktree_globs": ["~/worktrees/*/*"]},
        "hooks": {"hosts": ["fixture-mac"]},
        "agy": {"enabled": True, "host": "fixture-mac"},
    }))
    def keys(page):
        return json.loads(subprocess.check_output(
            [binary, "--config", config, "--snapshot", str(page)], text=True, env=env, timeout=30
        ))["keys"]
    machine = keys(17)
    assert [k["title"] for k in machine[:6]] == ["87", "22%", "66%", "50GB", "1.0GB", "Fixture CPU"]
    assert machine[9]["sub"] == "1.0GB · 2개"
    wt = keys(16)[0]
    assert (wt["header"], wt["title"], wt["sub"]) == ("a", "정리 가능", "clean · 앞섬 0")
    agent = keys(3)[0]
    assert (agent["header"], agent["title"], agent["sub"]) == ("Fixture · Remote", "결정 1", "X1 · 실행 0")
    limits = keys(2)
    assert (limits[1]["title"], limits[6]["title"]) == ("75%", "82%")
    print("SSH command fixtures exercised the full Rust binary for remote machine, worktree, agent, and agy data.")


def invalid_args(binary):
    for args in (["--snapshot", "missing"], ["--snapshot", "6", "--view", "missing"],
                 ["--view", "top"], ["--snapshot", "3", "--fixture", "missing"]):
        result = subprocess.run([binary, *args], capture_output=True, text=True, timeout=10)
        assert result.returncode == 2 and not result.stdout and len(result.stderr.splitlines()) == 1, result


def live(binary):
    cfg = pathlib.Path(__file__).resolve().parents[2] / "config.example.json"
    for view in market.VIEWS:
        command = [binary, "--config", cfg, "--snapshot", "6", "--view", view]
        snap = json.loads(subprocess.check_output(command, text=True, timeout=120))
        wide = [row[0] for row in snap["wide"]]
        assert wide[0] == "KOSPI" and wide[3] == "KOSDAQ", (view, wide)
        assert wide[1] != "-" and wide[4] != "-", (view, wide)
        assert wide[6].startswith("▲ ") and wide[7].startswith("▼ "), (view, wide)
        assert any(key["title"] not in ("", "-") for key in snap["keys"][:10]), view
    result = json.loads(subprocess.check_output([binary, "--snapshot", "17"], text=True, timeout=30))
    assert result["keys"][1]["title"].endswith("%"), result["keys"][1]
    assert result["keys"][2]["title"].endswith("%"), result["keys"][2]
    assert result["keys"][3]["title"].endswith(("GB", "TB")), result["keys"][3]
    print("Live Naver quotes and breadth loaded for all six views, and local CPU, memory, and disk probes returned data.")


def main(binary):
    with tempfile.TemporaryDirectory() as path:
        config = pathlib.Path(path) / "config.json"
        fixture = pathlib.Path(path) / "fixture.json"
        market_keys(binary, config, fixture)
        limit_keys(binary, config, fixture)
        ssh_data(binary, pathlib.Path(path), config)
        invalid_args(binary)
        if "--live" in sys.argv[2:]:
            local_mole(binary, config)
    print("Reference key parity passed for six market views, missing data, overlays, and both LLM pages in Korean and English.")


if __name__ == "__main__":
    main(sys.argv[1])
    if "--live" in sys.argv[2:]:
        live(sys.argv[1])
