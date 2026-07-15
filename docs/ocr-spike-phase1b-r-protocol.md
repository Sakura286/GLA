# Phase 1B-R — OCR Candidate-Gate Rerun Protocol

Status: **FROZEN AND APPROVED by the user on 2026-07-15**

This protocol reopens Phase 1B. It replaces the earlier conditional-GO gate
for deciding whether OCR is ready to unblock Phase 2, while preserving the
earlier protocol, raw results and report as historical baseline evidence.

The goal is to demonstrate on an untouched Fate/stay night REMASTERED holdout
that the candidate pipeline meets the original product-design threshold for
Japanese content recognition. Punctuation is evaluated more leniently and
separately; it cannot hide kanji, kana, ruby or other content errors.

## Authorization and scope

The user approved this protocol and authorized Phase 1B-R execution on
2026-07-15. Phase 2 and later product phases remain unauthorized until the
Phase 1B-R hard gates pass and the user accepts the result.

Authorized work is limited to:

- versioned benchmark/scoring changes required by this protocol;
- local fixture capture, curation, transcription and manifests;
- CPU-capable OCR candidate, preprocessing and deterministic postprocessing
  experiments on development data;
- the single final run on the new blind holdout;
- sanitized aggregate reporting and factual handoff/status updates.

Do not implement Phase 2 application layers, upload screenshots or dialogue,
or adopt spike tooling as a product dependency. Any new dependency, model,
SDK, tool or dataset remains subject to `AGENTS.md`,
`THIRD_PARTY_LICENSES.md` and the resource-manifest rules.

## Historical baseline and leakage rule

The original 60-frame set and its 20-frame tuning / 40-frame holdout split
remain immutable. Its report is `docs/ocr-spike.md`, and its fixture-set hash
is `b257ff6c06868fd82099a45862a1e27c33052ec7f156fe0b07b6dd4f2c4eb1aa`.

Because the old holdout outputs and error classes have already been inspected,
all 60 old frames are now development/regression data. They may be used for
pipeline improvement, but none may contribute to the Phase 1B-R final gates.
Do not overwrite, relabel or reinterpret the original results.

## Evaluation corpus

### Development data

The existing 60 frames may be used for candidate selection, preprocessing,
ruby filtering, deterministic postprocessing and scoring-tool development.
Experiments and selection decisions must remain confined to development data.

### New blind holdout

Create a disjoint holdout from a different play segment with:

- at least **60 stable frames**;
- at least **150 non-empty content sentence units** after gold annotation;
- no frame, neighboring duplicate or dialogue duplicate from the historical
  60-frame set;
- deterministic capture, deduplication and curation rules fixed before any
  final inference;
- immutable crop hashes, raw-frame hashes, selection rules and a fixture-set
  hash recorded in a gitignored local manifest.

The following labels may overlap, but the set must contain at least:

- 24 normal narration/dialogue frames;
- 10 multi-line NVL frames;
- 6 bright or low-contrast background frames;
- 6 busy-background frames;
- 6 ruby-bearing frames;
- 6 punctuation-heavy frames, including at least 2 punctuation-only frames.

Only frames that the product's stability policy should submit to OCR are
eligible for the content gates. Capture transition/typing/fade sequences as a
separate non-gating diagnostic set for transient-frame suppression; do not
improve the OCR score by silently deleting difficult but stable frames.

The gold transcription must be user-proofread and frozen before the final
candidate is run on the holdout. It must store explicit sentence boundaries,
not infer them later from OCR punctuation. After freezing, the holdout may be
run only once for the final decision. A tooling failure that produces no
usable result may be rerun only after recording the failure and proving that
no output was used for tuning.

All real-game frames, crops, transcriptions, sentence units and per-frame
outputs stay under gitignored `fixtures/ocr-local/`. Only sanitized aggregates
that cannot reconstruct dialogue may be committed.

## Frozen normalization

The scoring implementation must be versioned and covered by fixed unit tests.
It must retain both raw engine output and final deterministic pipeline output.

### Content normalization

For the content gates, apply the following to gold and candidate output:

1. Unicode NFKC normalization.
2. Remove whitespace and the frozen set of non-text UI/page-advance glyphs.
3. Remove characters classified as punctuation by the versioned punctuation
   table below.
4. Preserve all Japanese content characters, including kanji, hiragana,
   katakana, iteration marks, dakuten/handakuten distinctions and small kana.

The katakana-hiragana prolonged sound mark `ー` is a **content character**, not
punctuation. It must never be removed or forgiven by content normalization.
Ruby is excluded from gold because the product target is body text. Ruby
emitted by the OCR engine is nevertheless a content insertion unless the
candidate pipeline actually removes it using image/detection geometry before
the scored text is produced. Scoring code must not delete suspected ruby text.

Punctuation-only gold units normalize to empty content. Exclude them from the
content CER denominator and sentence-accuracy denominator, and include them in
the punctuation evaluation.

### Punctuation classes

Maintain an explicit, versioned table covering at least:

- Japanese/ASCII comma and full-stop variants;
- question and exclamation marks;
- ellipsis variants and repeated ellipsis runs;
- dash/bar/wave-dash variants and repeated runs, excluding `ー`;
- Japanese/ASCII quote and bracket variants, preserving open/close roles;
- middle dot, colon and semicolon variants.

NFKC-equivalent glyphs compare equal. Ellipsis and dash runs compare as one
event of their normalized class. Missing, inserted or substituted punctuation
does not contribute to the two content gates, but does contribute to the
punctuation metric.

## Frozen metrics and gates

All hard metrics are computed on the new blind holdout only.

### 1. Content CER — hard gate

Compute corpus-level micro CER:

```text
sum(content Levenshtein edit distance over frames)
--------------------------------------------------
sum(normalized gold content characters over frames)
```

Gate: **content CER <= 1.00%**.

Also report macro mean/median per-frame content CER and per-label breakdowns,
but they do not replace the micro-CER hard gate.

### 2. Content-exact sentence accuracy — hard gate

Use the frozen gold sentence spans. After content normalization, globally
align each frame's complete candidate output to its complete gold content,
then attribute edits deterministically to the gold sentence spans. A sentence
passes only when it has no content substitution or deletion and no inserted
content attributed to its span.

Gate: **at least 90.00% of non-empty gold content sentence units pass**.

Do not segment candidate output using recognized punctuation for this metric;
punctuation is intentionally non-blocking for the content gate.

### 3. Class-normalized punctuation F1 — relaxed auxiliary gate

From the globally aligned final candidate-output punctuation stream, calculate
micro precision, recall and F1 over normalized punctuation events/classes.
Report the raw-engine punctuation metric alongside it, but judge the gate on
the complete deterministic candidate pipeline.

Gate: **punctuation F1 >= 80.00%**.

Report results for punctuation-only frames separately. This relaxed auxiliary
gate prevents a candidate from discarding all punctuation while keeping
punctuation mistakes out of the original content-quality thresholds.

### 4. Latency — report only

Run CPU-only and record the exact CPU, logical threads, runtime, power mode,
model versions and pipeline configuration. Report engine initialization, cold
first inference, and preprocessing + OCR + deterministic postprocessing warmed
P50/P95 using five repetitions per frame.

Latency is not a Phase 1B-R hard gate. Do not claim the design's full-pipeline
warmed P95 target from this measurement; that later target includes capture
stability, OCR, tokenization and furigana.

## Candidate-output rules

- The scored candidate is the complete deterministic local OCR pipeline, not
  a manually corrected output.
- Preserve and report aggregate metrics for both raw engine output and final
  pipeline output so postprocessing gains and regressions are visible.
- Any dictionary/tokenizer-assisted correction must be deterministic,
  versioned, confidence-aware, tested on development data, and preserve the
  raw result. It must not consult holdout gold or silently fabricate a
  plausible sentence.
- Ruby filtering must operate on image/detection geometry. It may not delete
  characters from scored strings merely because they resemble a reading.
- No cloud OCR, multimodal review or screenshot upload is permitted.

At minimum, carry forward the previously identified development work:

1. punctuation-class normalization;
2. ruby filtering by detection-box geometry;
3. deterministic correction for genuine dakuten/small-kana errors, if it can
   satisfy the candidate-output rules;
4. transient-frame suppression evaluated on the separate transition set.

## Final run and decision

Before the final run, publish a local run manifest containing the frozen
fixture-set hash, scoring version, candidate/model checksums, preprocessing and
postprocessing configuration, machine configuration and command line. Verify
that every holdout hash matches the frozen manifest.

Phase 1B-R passes only if all three gates pass on the single final holdout run:

- content CER <= 1.00%;
- content-exact sentence accuracy >= 90.00%;
- class-normalized punctuation F1 >= 80.00%.

There is no conditional-GO escape clause for this rerun. If any gate fails,
Phase 1B remains open/NO-GO, the original and new results are preserved, and
Phase 2 remains unauthorized until the user approves a new protocol or scope.

The sanitized final report must record both passing and failing metrics,
fixture-set hash, sample/sentence counts, machine configuration, scoring
version, candidate/model versions and checksums, and any protocol deviation.
The user retains final sign-off after the numerical gates pass.
