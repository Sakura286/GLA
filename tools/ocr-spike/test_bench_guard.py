"""Regression test: --limit must stay a tuning-split-only smoke option,
including when a custom --manifest (e.g. the eval-v2 blind holdout) is used."""
import json
import os
import subprocess
import sys

BENCH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "bench.py")


def test_limit_rejected_on_custom_manifest_holdout(tmp_path):
    manifest = tmp_path / "manifest.json"
    manifest.write_text(json.dumps({"frames": []}), encoding="utf-8")
    result = subprocess.run(
        [sys.executable, BENCH, "--engine", "rapidocr", "--split", "holdout",
         "--manifest", str(manifest), "--limit", "3"],
        capture_output=True, text=True, timeout=60,
    )
    assert result.returncode == 2
    assert "--limit" in result.stderr
