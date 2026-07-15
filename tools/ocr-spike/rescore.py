#!/usr/bin/env python3
"""Rescore stored bench results with the current scoring/postprocess versions.

Re-derives processed output from the preserved raw_output and recomputes the
Phase 1B-R metrics (content micro CER, sentence accuracy, punct micro F1)
without re-running inference — the frozen engine outputs stay untouched, so
this is a corrected measurement of the same run, not a new run.

Sentence spans in the eval manifest were computed against the scoring-v1
content normalization (curly quotes and 〜 were still content characters).
They are remapped to the current content space here; the frozen manifest
itself is never modified.

Usage:
  rescore.py --manifest fixtures/ocr-local/eval-v2/manifest.json RESULTS.json...

Writes <results-stem>.rescored-sv<version>.json next to each input file.
"""
import argparse
import json
import os
import sys
import unicodedata

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from postprocess import POSTPROCESS_VERSION, apply_pipeline  # noqa: E402
from scoring import (  # noqa: E402
    PUNCT_TABLE_VERSION,
    _DASH_CHARS,
    _UI_GLYPHS,
    PUNCT_CHARS,
    content_micro_cer,
    content_normalize,
    levenshtein,
    punct_micro_f1,
    punct_micro_f1_corpus,
    sentence_accuracy,
)

# Characters that scoring v2 classifies as punctuation but v1 scored as
# content. NFKC-stable, non-whitespace, non-UI, non-dash — so v2 content is
# exactly v1 content with these characters deleted.
V2_NEW_PUNCT = set("“”‘’〜")


def content_normalize_v1(s: str) -> str:
    """Reproduce the scoring-v1 content normalization (PUNCT_TABLE_VERSION 1)."""
    s = unicodedata.normalize("NFKC", s)
    s = "".join(ch for ch in s if not ch.isspace() and ch not in _UI_GLYPHS)
    out = []
    for ch in s:
        mapped = "―" if ch in _DASH_CHARS else ch
        if mapped == "―" and out and out[-1] == "―":
            continue
        out.append(mapped)
    v1_punct = PUNCT_CHARS - V2_NEW_PUNCT
    return "".join(ch for ch in out if ch not in v1_punct)


def remap_spans_v1_to_current(
    gold: str, spans: list[tuple[int, int]]
) -> list[tuple[int, int]]:
    """Remap (offset, length) spans from v1 content space to the current one."""
    v1 = content_normalize_v1(gold)
    assert (
        "".join(ch for ch in v1 if ch not in V2_NEW_PUNCT)
        == content_normalize(gold)
    ), "v1→current content assumption violated"
    removed_before = [0] * (len(v1) + 1)
    for i, ch in enumerate(v1):
        removed_before[i + 1] = removed_before[i] + (ch in V2_NEW_PUNCT)
    remapped = []
    for off, length in spans:
        new_off = off - removed_before[off]
        new_len = length - (removed_before[off + length] - removed_before[off])
        remapped.append((new_off, new_len))
    return remapped


def rescore_file(results_path: str, frames_by_id: dict) -> dict:
    res = json.load(open(results_path, encoding="utf-8"))
    per_frame_new = []
    gold_dict = {}
    cand_dict = {}
    sent_passed = sent_total = 0
    output_drift = 0

    for pf in res["frames"]:
        fr = frames_by_id[pf["id"]]
        _, processed = apply_pipeline(pf["raw_output"])
        if processed != pf["output"]:
            output_drift += 1
        gold_dict[pf["id"]] = fr["gold"]
        cand_dict[pf["id"]] = processed

        g_content = content_normalize(fr["gold"])
        o_content = content_normalize(processed)
        p, r, f1 = punct_micro_f1(fr["gold"], processed)
        per_frame_new.append({
            "id": pf["id"],
            "stratum": pf["stratum"],
            "split": pf["split"],
            "content_cer": round(
                levenshtein(g_content, o_content) / max(1, len(g_content)), 4),
            "content_len": len(g_content),
            "punct_precision": round(p, 4),
            "punct_recall": round(r, 4),
            "punct_f1": round(f1, 4),
        })

        spans = fr.get("sentence_spans")
        if spans:
            remapped = remap_spans_v1_to_current(fr["gold"], spans)
            sp, st = sentence_accuracy(fr["gold"], processed, remapped)
            sent_passed += sp
            sent_total += st

    cer, chars_total = content_micro_cer(gold_dict, cand_dict)
    corp_p, corp_r, corp_f1 = punct_micro_f1_corpus(gold_dict, cand_dict)

    old = res["summary"]
    summary = {
        "engine": old["engine"],
        "engine_version": old.get("engine_version"),
        "models": old.get("models"),
        "preproc": old.get("preproc"),
        "split": old.get("split"),
        "n_frames": len(per_frame_new),
        "rescored_from": os.path.basename(results_path),
        "rescore_note": (
            "same frozen raw outputs, rescored with current scoring/postprocess;"
            " sentence spans remapped from scoring-v1 content space"
        ),
        "output_drift_frames": output_drift,
        "scoring_version": PUNCT_TABLE_VERSION,
        "postprocess_version": POSTPROCESS_VERSION,
        "content_micro_cer": round(cer, 6),
        "content_chars_total": chars_total,
        "punct_micro_precision": round(corp_p, 4),
        "punct_micro_recall": round(corp_r, 4),
        "punct_micro_f1": round(corp_f1, 4),
        "sentence_accuracy": round(sent_passed / max(1, sent_total), 4)
        if sent_total else None,
        "sentence_passed": sent_passed if sent_total else None,
        "sentence_total": sent_total if sent_total else None,
        "previous": {
            k: old.get(k)
            for k in (
                "scoring_version", "postprocess_version", "content_micro_cer",
                "punct_micro_precision", "punct_micro_recall", "punct_micro_f1",
                "sentence_accuracy", "sentence_passed", "sentence_total",
            )
        },
    }
    return {"summary": summary, "frames": per_frame_new}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("results", nargs="+", help="bench results JSON file(s)")
    ap.add_argument("--manifest", required=True, help="eval manifest.json")
    args = ap.parse_args()

    manifest = json.load(open(args.manifest, encoding="utf-8"))
    frames_by_id = {f["id"]: f for f in manifest["frames"]}

    for path in args.results:
        rescored = rescore_file(path, frames_by_id)
        stem, _ = os.path.splitext(path)
        out_path = f"{stem}.rescored-sv{PUNCT_TABLE_VERSION}.json"
        with open(out_path, "w", encoding="utf-8") as fh:
            json.dump(rescored, fh, ensure_ascii=False, indent=1)
        s = rescored["summary"]
        print(f"{s['engine']:14s} preproc={s['preproc']:12s} "
              f"CER={s['content_micro_cer']:.4f} "
              f"SentAcc={s['sentence_accuracy']} "
              f"PunctF1={s['punct_micro_f1']:.4f} "
              f"(drift={s['output_drift_frames']}) -> {os.path.basename(out_path)}")


if __name__ == "__main__":
    main()
