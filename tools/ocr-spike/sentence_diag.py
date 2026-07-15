#!/usr/bin/env python3
"""Supplementary per-sentence diagnostic (NOT a frozen 1B gate).

The frozen 整句准确率 treats one frame's whole text as the unit. NVL pages
hold several sentences, so a single character error zeroes the whole frame.
The product, however, performs per-sentence/word lookups. This diagnostic
reports, for an existing results JSON: the fraction of gold sentences whose
relaxed-normalized form appears verbatim among the OCR output's sentences.

Usage: sentence_diag.py RESULTS_JSON
"""
import json
import re
import sys

sys.path.insert(0, __file__.rsplit("/", 1)[0])
from bench import norm_nopunct, norm_primary  # noqa: E402

TERM = re.compile(r"(?<=[。！？!?])")


def sentences(text):
    parts = []
    for line in text.split("\n"):
        for s in TERM.split(line):
            s = norm_nopunct(s)
            if s:
                parts.append(s)
    return parts


def main(path):
    d = json.load(open(path, encoding="utf-8"))
    manifest = json.load(open("fixtures/ocr-local/eval/manifest.json", encoding="utf-8"))
    gold = {f["id"]: f["gold"] for f in manifest["frames"]}
    strata = {f["id"]: f["stratum"] for f in manifest["frames"]}

    tot = hit = tot_n = hit_n = 0
    for fr in d["frames"]:
        gs = sentences(gold[fr["id"]])
        os_ = sentences(fr["output"])
        pool = list(os_)
        for s in gs:
            tot += 1
            ok = s in pool
            if ok:
                pool.remove(s)
                hit += 1
            if strata[fr["id"]] == 1:
                tot_n += 1
                hit_n += ok
    s = d["summary"]
    print("%s %s %s split=%s" % (s["engine"], s["preproc"], s["models"], s["split"]))
    print("per-sentence relaxed accuracy overall: %d/%d = %.3f" % (hit, tot, hit / max(1, tot)))
    print("per-sentence relaxed accuracy normal(①): %d/%d = %.3f" % (hit_n, tot_n, hit_n / max(1, tot_n)))


if __name__ == "__main__":
    main(sys.argv[1])
