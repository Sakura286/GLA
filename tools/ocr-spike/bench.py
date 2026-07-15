#!/usr/bin/env python3
"""Phase 1B offline OCR benchmark CLI.

Runs ONE engine over ONE split of the frozen eval set and writes a raw
results JSON (per-frame CER, latency, output text) into the git-ignored
fixtures/ocr-local/results/ directory. Sanitized aggregates for docs/ are
produced separately from these files — raw outputs contain copyrighted
dialogue and must never leave fixtures/.

Protocol (frozen, todo/initial-design.md §11 + fixtures/ocr-local/eval/manifest.json):
- preprocessing variants may only be compared on the tuning split;
  each candidate gets a single holdout run with its frozen preproc.
- CPU only. Latency = preproc + OCR inference (image already in memory).
- cold = first inference in a fresh process; warmed = --reps repetitions.

Usage:
  bench.py --engine rapidocr|manga_ocr [--split tuning|holdout|all]
           [--preproc none|down2|binv|binv_down2] [--reps 5] [--tag NAME]
"""
import argparse
import json
import os
import platform
import statistics
import time
import unicodedata

os.environ.setdefault("CUDA_VISIBLE_DEVICES", "")  # CPU-only, enforced
os.environ.setdefault("OMP_NUM_THREADS", str(os.cpu_count() or 1))

from PIL import Image  # noqa: E402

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


ENGINES = {"rapidocr": RapidEngine, "manga_ocr": MangaEngine, "manga_ocr_det": MangaDetEngine}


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
    args = ap.parse_args()

    if args.limit and args.split != "tuning":
        ap.error("--limit is a smoke-test option and only allowed with --split tuning")

    manifest = json.load(open(os.path.join(EVAL, "manifest.json"), encoding="utf-8"))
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
        img = Image.open(os.path.join(EVAL, fr["crop"]))
        img.load()
        times = []
        out = ""
        for r in range(max(1, args.reps)):
            t = time.perf_counter()
            out = engine.infer(pre(img))
            dt = time.perf_counter() - t
            if i == 0 and r == 0:
                cold_s = dt
            times.append(dt)
        per_frame.append({
            "id": fr["id"],
            "stratum": fr["stratum"],
            "split": fr["split"],
            "cer": round(cer(fr["gold"], out), 4),
            "cer_nopunct": round(cer_nopunct(fr["gold"], out), 4),
            "strict_ok": norm_primary(fr["gold"]) == norm_primary(out),
            "relaxed_ok": norm_nopunct(fr["gold"]) == norm_nopunct(out),
            "latency_s": [round(t, 4) for t in times],
            "latency_median_s": round(statistics.median(times), 4),
            "output": out,
        })
        print("%-4s stratum%d CER=%.3f med=%.2fs" % (fr["id"], fr["stratum"], per_frame[-1]["cer"], per_frame[-1]["latency_median_s"]), flush=True)

    meds = sorted(f["latency_median_s"] for f in per_frame)
    cers = [f["cer"] for f in per_frame]
    normal = [f["cer"] for f in per_frame if f["stratum"] == 1]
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
        "mean_cer": round(sum(cers) / max(1, len(cers)), 4),
        "median_cer_normal": round(statistics.median(normal), 4) if normal else None,
        "mean_cer_nopunct": round(sum(f["cer_nopunct"] for f in per_frame) / max(1, len(per_frame)), 4),
        "strict_sentence_acc": round(sum(f["strict_ok"] for f in per_frame) / max(1, len(per_frame)), 4),
        "relaxed_sentence_acc": round(sum(f["relaxed_ok"] for f in per_frame) / max(1, len(per_frame)), 4),
        "relaxed_sentence_acc_normal": round(
            sum(f["relaxed_ok"] for f in per_frame if f["stratum"] == 1)
            / max(1, sum(1 for f in per_frame if f["stratum"] == 1)), 4),
    }

    os.makedirs(RESULTS, exist_ok=True)
    tag = ("-" + args.tag) if args.tag else ""
    out_path = os.path.join(RESULTS, "%s-%s-%s%s.json" % (engine.name, args.preproc, args.split, tag))
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump({"summary": summary, "frames": per_frame}, f, ensure_ascii=False, indent=1)
    print(json.dumps(summary, ensure_ascii=False, indent=1))
    print("written:", out_path)


if __name__ == "__main__":
    main()
