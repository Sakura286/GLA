#!/usr/bin/env python3
"""Phase 1B-R offline OCR benchmark CLI.

Runs ONE engine over ONE split of the frozen eval set and writes a raw
results JSON (per-frame CER, latency, output text) into the git-ignored
fixtures/ocr-local/results/ directory. Sanitized aggregates for docs/ are
produced separately from these files — raw outputs contain copyrighted
dialogue and must never leave fixtures/.

Protocol (frozen, docs/ocr-spike-phase1b-r-protocol.md):
- preprocessing variants may only be compared on the tuning split;
  each candidate gets a single holdout run with its frozen preproc.
- CPU only. Latency = preproc + OCR inference (image already in memory).
- cold = first inference in a fresh process; warmed = --reps repetitions.
- Phase 1B-R scoring: content micro CER, sentence accuracy, punct F1.

Usage:
  bench.py --engine rapidocr|manga_ocr [--split tuning|holdout|all]
           [--preproc none|down2|binv|binv_down2] [--reps 5] [--tag NAME]
           [--manifest-out FILE]
"""
import argparse
import hashlib
import json
import os
import platform
import statistics
import sys
import time
import unicodedata

os.environ.setdefault("CUDA_VISIBLE_DEVICES", "")  # CPU-only, enforced
os.environ.setdefault("OMP_NUM_THREADS", str(os.cpu_count() or 1))

from PIL import Image  # noqa: E402

# Add parent dir for scoring/postprocess imports
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from scoring import (  # noqa: E402
    PUNCT_TABLE_VERSION,
    content_micro_cer,
    content_normalize,
    levenshtein,
    punct_micro_f1,
    punct_micro_f1_corpus,
)
from postprocess import POSTPROCESS_VERSION, apply_pipeline, normalize_punctuation  # noqa: E402

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EVAL = os.path.join(REPO, "fixtures", "ocr-local", "eval")
MODELS = os.path.join(REPO, ".tooling", "ocr-models")
RESULTS = os.path.join(REPO, "fixtures", "ocr-local", "results")

# ---------------- frozen scoring rules ----------------

DASHES = "―—─–‐−"          # horizontal bar variants OCR may emit (NOT ー)
UI_GLYPHS = set("⬇▼▽≡☰↓")   # continue-arrow / page-advance icons
PUNCT = set("、。…！？「」『』（）：；・,.!?\"'()[]{}<>《》〈〉【】―—─–‐−~〜ー")


def norm_primary(s):
    """NFKC -> strip all whitespace -> strip UI glyphs -> collapse dash runs."""
    s = unicodedata.normalize("NFKC", s)
    s = "".join(ch for ch in s if not ch.isspace() and ch not in UI_GLYPHS)
    out = []
    for ch in s:
        ch = "―" if ch in DASHES else ch
        if ch == "―" and out and out[-1] == "―":
            continue
        out.append(ch)
    return "".join(out)


def norm_nopunct(s):
    return "".join(ch for ch in norm_primary(s) if ch not in PUNCT)


def levenshtein(a, b):
    if len(a) < len(b):
        a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        cur = [i]
        for j, cb in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (ca != cb)))
        prev = cur
    return prev[-1]


def cer(gold, out):
    g = norm_primary(gold)
    o = norm_primary(out)
    return levenshtein(g, o) / max(1, len(g))


def cer_nopunct(gold, out):
    g = norm_nopunct(gold)
    o = norm_nopunct(out)
    return levenshtein(g, o) / max(1, len(g))


# ---------------- preprocessing variants ----------------

def pp_none(img):
    return img


def pp_down2(img):
    return img.resize((img.size[0] // 2, img.size[1] // 2), Image.BICUBIC)


def pp_binv(img):
    """White outlined text -> black text on white background."""
    g = img.convert("L")
    return g.point(lambda v: 0 if v >= 200 else 255).convert("RGB")


def pp_binv_down2(img):
    return pp_binv(pp_down2(img))


def pp_down2_autoc(img):
    from PIL import ImageOps
    return ImageOps.autocontrast(pp_down2(img).convert("L"), cutoff=1).convert("RGB")


def pp_down2_clahe(img):
    import cv2
    import numpy as np
    g = np.asarray(pp_down2(img).convert("L"))
    clahe = cv2.createCLAHE(clipLimit=3.0, tileGridSize=(8, 8))
    return Image.fromarray(clahe.apply(g)).convert("RGB")


PREPROC = {
    "none": pp_none, "down2": pp_down2, "binv": pp_binv, "binv_down2": pp_binv_down2,
    "down2_autoc": pp_down2_autoc, "down2_clahe": pp_down2_clahe,
}


# ---------------- engines ----------------

class RapidEngine:
    name = "rapidocr"

    def __init__(self):
        from rapidocr_onnxruntime import RapidOCR
        import rapidocr_onnxruntime
        self.version = getattr(rapidocr_onnxruntime, "__version__", "unknown")
        self.ocr = RapidOCR(
            det_model_path=os.path.join(MODELS, "ch_PP-OCRv4_det_mobile.onnx"),
            rec_model_path=os.path.join(MODELS, "japan_PP-OCRv4_rec_mobile.onnx"),
            rec_keys_path=os.path.join(MODELS, "japan_dict.txt"),
            use_cls=False,
        )
        self.models = "det=ch_PP-OCRv4_det_mobile rec=japan_PP-OCRv4_rec_mobile"

    def infer(self, img):
        import numpy as np
        res, _ = self.ocr(np.asarray(img.convert("RGB"))[:, :, ::-1])  # BGR
        if not res:
            return ""
        # sort boxes top-to-bottom then left-to-right, join lines
        def key(item):
            box = item[0]
            ys = [p[1] for p in box]
            xs = [p[0] for p in box]
            return (sum(ys) / len(ys), sum(xs) / len(xs))
        return "\n".join(item[1] for item in sorted(res, key=key))


class MangaEngine:
    name = "manga_ocr"

    def __init__(self):
        from manga_ocr import MangaOcr
        import manga_ocr
        self.version = getattr(manga_ocr, "__version__", "unknown")
        self.ocr = MangaOcr()
        self.models = "kha-white/manga-ocr-base"

    def infer(self, img):
        return self.ocr(img.convert("RGB"))


class MangaDetEngine:
    """PP-OCRv4 detection -> per-line crops -> manga-ocr recognition.

    manga-ocr resizes its input to 224x224, so scene-scale crops are
    unreadable to it (it hallucinates fluent text). Line-level crops are its
    intended granularity per the model card.
    """
    name = "manga_ocr_det"
    LINE_PAD = 8

    def __init__(self):
        from rapidocr_onnxruntime import RapidOCR
        from manga_ocr import MangaOcr
        import manga_ocr
        self.version = "manga_ocr " + getattr(manga_ocr, "__version__", "unknown")
        self.det = RapidOCR(
            det_model_path=os.path.join(MODELS, "ch_PP-OCRv4_det_mobile.onnx"),
            rec_model_path=os.path.join(MODELS, "japan_PP-OCRv4_rec_mobile.onnx"),
            rec_keys_path=os.path.join(MODELS, "japan_dict.txt"),
            use_cls=False,
        )
        self.ocr = MangaOcr()
        self.models = "det=ch_PP-OCRv4_det_mobile rec=kha-white/manga-ocr-base"

    def infer(self, img):
        import numpy as np
        rgb = img.convert("RGB")
        res, _ = self.det(np.asarray(rgb)[:, :, ::-1], use_det=True, use_cls=False, use_rec=False)
        if not res:
            return ""
        boxes = []
        for box in res:
            xs = [p[0] for p in box]
            ys = [p[1] for p in box]
            boxes.append((min(xs), min(ys), max(xs), max(ys)))
        boxes.sort(key=lambda b: ((b[1] + b[3]) / 2, (b[0] + b[2]) / 2))
        w, h = rgb.size
        lines = []
        for x0, y0, x1, y1 in boxes:
            crop = rgb.crop((max(0, int(x0) - self.LINE_PAD), max(0, int(y0) - self.LINE_PAD),
                             min(w, int(x1) + self.LINE_PAD), min(h, int(y1) + self.LINE_PAD)))
            lines.append(self.ocr(crop))
        return "\n".join(lines)


class MeikiEngine:
    """meikiocr — custom model trained on Japanese visual novels."""
    name = "meikiocr"

    def __init__(self):
        from meikiocr import MeikiOCR
        import meikiocr
        self.version = getattr(meikiocr, "__version__", "unknown")
        self.ocr = MeikiOCR()
        self.models = "rtr46/meiki.txt.recognition.v0 + rtr46/meiki.text.detect.v0"

    def infer(self, img):
        import numpy as np
        arr = np.array(img.convert("RGB"))
        result = self.ocr.run_ocr(arr)
        return "\n".join(r["text"] for r in result)


ENGINES = {"rapidocr": RapidEngine, "manga_ocr": MangaEngine, "manga_ocr_det": MangaDetEngine, "meikiocr": MeikiEngine}


def cpu_info():
    model = ""
    try:
        for line in open("/proc/cpuinfo"):
            if line.startswith("model name"):
                model = line.split(":", 1)[1].strip()
                break
    except OSError:
        pass
    return {"model": model, "cores": os.cpu_count(), "platform": platform.platform()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engine", required=True, choices=sorted(ENGINES))
    ap.add_argument("--split", default="tuning", choices=["tuning", "holdout", "all"])
    ap.add_argument("--preproc", default="none", choices=sorted(PREPROC))
    ap.add_argument("--reps", type=int, default=5)
    ap.add_argument("--tag", default="")
    ap.add_argument("--limit", type=int, default=0, help="first N frames only (smoke test; tuning only)")
    ap.add_argument("--manifest-out", default="", help="write run manifest to this file")
    ap.add_argument("--manifest", default="", help="path to manifest.json (default: fixtures/ocr-local/eval/manifest.json)")
    args = ap.parse_args()

    if args.limit and args.split != "tuning":
        # No custom-manifest exception: eval-v2 is the blind holdout and is
        # only reachable via --manifest, so it needs this guard the most.
        ap.error("--limit is a smoke-test option and only allowed with --split tuning")

    if args.manifest:
        manifest_path = args.manifest
        eval_dir = os.path.dirname(manifest_path)
    else:
        manifest_path = os.path.join(EVAL, "manifest.json")
        eval_dir = EVAL

    manifest = json.load(open(manifest_path, encoding="utf-8"))
    frames = [f for f in manifest["frames"] if args.split in ("all", f["split"])]
    if args.limit:
        frames = frames[:args.limit]

    t0 = time.perf_counter()
    engine = ENGINES[args.engine]()
    init_s = time.perf_counter() - t0
    pre = PREPROC[args.preproc]

    per_frame = []
    cold_s = None
    for i, fr in enumerate(frames):
        img = Image.open(os.path.join(eval_dir, fr["crop"]))
        img.load()
        times = []
        raw_out = ""
        for r in range(max(1, args.reps)):
            t = time.perf_counter()
            raw_out = engine.infer(pre(img))
            dt = time.perf_counter() - t
            if i == 0 and r == 0:
                cold_s = dt
            times.append(dt)
        # Apply deterministic postprocessing
        _, processed_out = apply_pipeline(raw_out)
        # Phase 1B-R per-frame metrics
        g_content = content_normalize(fr["gold"])
        o_content = content_normalize(processed_out)
        frame_p, frame_r, frame_f1 = punct_micro_f1(fr["gold"], processed_out)
        per_frame.append({
            "id": fr["id"],
            "stratum": fr["stratum"],
            "split": fr["split"],
            # Legacy metrics (backward compat)
            "cer": round(cer(fr["gold"], processed_out), 4),
            "cer_nopunct": round(cer_nopunct(fr["gold"], processed_out), 4),
            "strict_ok": norm_primary(fr["gold"]) == norm_primary(processed_out),
            "relaxed_ok": norm_nopunct(fr["gold"]) == norm_nopunct(processed_out),
            # Phase 1B-R metrics
            "content_cer": round(levenshtein(g_content, o_content) / max(1, len(g_content)), 4),
            "content_len": len(g_content),
            "punct_precision": round(frame_p, 4),
            "punct_recall": round(frame_r, 4),
            "punct_f1": round(frame_f1, 4),
            # Dual output
            "raw_output": raw_out,
            "output": processed_out,
            # Latency
            "latency_s": [round(t, 4) for t in times],
            "latency_median_s": round(statistics.median(times), 4),
        })
        print("%-4s stratum%d content_CER=%.3f punct_F1=%.3f med=%.2fs" % (
            fr["id"], fr["stratum"], per_frame[-1]["content_cer"],
            per_frame[-1]["punct_f1"], per_frame[-1]["latency_median_s"]), flush=True)

    meds = sorted(f["latency_median_s"] for f in per_frame)
    cers = [f["cer"] for f in per_frame]
    normal = [f["cer"] for f in per_frame if f["stratum"] == 1]

    # Phase 1B-R corpus-level metrics
    gold_dict = {fr["id"]: fr["gold"] for fr in frames}
    cand_dict = {pf["id"]: pf["output"] for pf in per_frame}
    content_cer_val, content_chars_total = content_micro_cer(gold_dict, cand_dict)

    # Corpus-level punctuation F1 (per-frame micro sums, no cross-frame matches)
    corp_p, corp_r, corp_f1 = punct_micro_f1_corpus(gold_dict, cand_dict)

    # Sentence accuracy (if spans available in manifest)
    sent_passed = sent_total = 0
    for fr, pf in zip(frames, per_frame):
        spans = fr.get("sentence_spans")
        if spans:
            from scoring import sentence_accuracy
            p, t = sentence_accuracy(fr["gold"], pf["output"], spans)
            sent_passed += p
            sent_total += t

    summary = {
        "engine": engine.name,
        "engine_version": engine.version,
        "models": engine.models,
        "preproc": args.preproc,
        "split": args.split,
        "n_frames": len(per_frame),
        "manifest": manifest["name"] + " " + manifest["frozen_date"],
        "cpu": cpu_info(),
        "init_s": round(init_s, 3),
        "cold_first_inference_s": round(cold_s, 3) if cold_s else None,
        "latency_p50_s": round(meds[len(meds) // 2], 3) if meds else None,
        "latency_p95_s": round(meds[min(len(meds) - 1, int(len(meds) * 0.95))], 3) if meds else None,
        # Legacy metrics
        "mean_cer": round(sum(cers) / max(1, len(cers)), 4),
        "median_cer_normal": round(statistics.median(normal), 4) if normal else None,
        "mean_cer_nopunct": round(sum(f["cer_nopunct"] for f in per_frame) / max(1, len(per_frame)), 4),
        "strict_sentence_acc": round(sum(f["strict_ok"] for f in per_frame) / max(1, len(per_frame)), 4),
        "relaxed_sentence_acc": round(sum(f["relaxed_ok"] for f in per_frame) / max(1, len(per_frame)), 4),
        "relaxed_sentence_acc_normal": round(
            sum(f["relaxed_ok"] for f in per_frame if f["stratum"] == 1)
            / max(1, sum(1 for f in per_frame if f["stratum"] == 1)), 4),
        # Phase 1B-R metrics
        "scoring_version": PUNCT_TABLE_VERSION,
        "postprocess_version": POSTPROCESS_VERSION,
        "content_micro_cer": round(content_cer_val, 6),
        "content_chars_total": content_chars_total,
        "punct_micro_precision": round(corp_p, 4),
        "punct_micro_recall": round(corp_r, 4),
        "punct_micro_f1": round(corp_f1, 4),
        "sentence_accuracy": round(sent_passed / max(1, sent_total), 4) if sent_total > 0 else None,
        "sentence_passed": sent_passed if sent_total > 0 else None,
        "sentence_total": sent_total if sent_total > 0 else None,
    }

    os.makedirs(RESULTS, exist_ok=True)
    tag = ("-" + args.tag) if args.tag else ""
    out_path = os.path.join(RESULTS, "%s-%s-%s%s.json" % (engine.name, args.preproc, args.split, tag))
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump({"summary": summary, "frames": per_frame}, f, ensure_ascii=False, indent=1)
    print(json.dumps(summary, ensure_ascii=False, indent=1))
    print("written:", out_path)

    # Write run manifest if requested
    if args.manifest_out:
        # Compute fixture-set hash (sha256 over sorted per-crop sha256)
        crop_hashes = []
        for fr in frames:
            crop_path = os.path.join(eval_dir, fr["crop"])
            with open(crop_path, "rb") as cf:
                crop_hashes.append(hashlib.sha256(cf.read()).hexdigest())
        crop_hashes.sort()
        fixture_hash = hashlib.sha256("\n".join(crop_hashes).encode()).hexdigest()

        run_manifest = {
            "fixture_set_hash": fixture_hash,
            "n_frames": len(frames),
            "scoring_version": PUNCT_TABLE_VERSION,
            "postprocess_version": POSTPROCESS_VERSION,
            "engine": engine.name,
            "engine_version": engine.version,
            "models": engine.models,
            "preproc": args.preproc,
            "reps": args.reps,
            "split": args.split,
            "cpu": cpu_info(),
            "results_file": os.path.basename(out_path),
            "command_line": " ".join(sys.argv),
        }
        with open(args.manifest_out, "w", encoding="utf-8") as mf:
            json.dump(run_manifest, mf, ensure_ascii=False, indent=2)
        print("run manifest written:", args.manifest_out)


if __name__ == "__main__":
    main()
