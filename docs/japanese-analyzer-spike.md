# Phase 5 Japanese Analyzer Spike

Status: **protocol v2 GO; Vibrato selected (2026-07-16)**

## Purpose

Compare Vibrato and Lindera with equivalent IPADIC lexical data before retaining
either engine in the product. This is a disposable Spike. Its code and Cargo
cache live outside the repository; only the frozen redistributable corpus,
resource audit and sanitized results are retained.

## Frozen input

- Corpus: `fixtures/japanese/phase5-analyzer-eval.tsv`
- SHA-256: `6688a10affe40229b94d3764febdda92775a4ec2129cc53a76315d2e6399ae3d`
- 160 project-authored cases: 40 inflection, 30 mixed kanji/kana, 25 katakana,
  25 proper noun, 20 punctuation/Unicode and 20 ambiguous-reading contexts.
- Gold model: exactly one tokenization per case; token boundary, lemma, reading
  and coarse POS are scored where declared.
- Reference machine: Intel Core i7-12700F, Rust 1.93.1, release build, one
  process. Three full-corpus warmups precede 50 measured iterations per case.

The local Fate aggregate was not run after the committed hard gate failed. No
real-game text or per-sentence output was written to this report.

## Candidates

### Vibrato

- Engine: `vibrato 0.5.2`, MIT OR Apache-2.0.
- Resource: upstream v0.5.0 `ipadic-mecab-2_7_0`, NAIST-2003 plus upstream
  modification notice.
- Archive SHA-256:
  `4764f983b7c3a9e1cb6a5ee945e00558efd812980e0dad61224f63ee3b0475d9`.
- Archive/installed sizes: 7.34 MiB / 7.7 MiB.
- The archive contains `COPYING` and `NOTICE`.

### Lindera

- Engine: `lindera 4.0.0`, MIT.
- Resource: `lindera-ipadic-4.0.0.zip`, derived from IPADIC 2.7.0.
- Published and observed SHA-256:
  `93a6487fb1313194a83ad0d9af13936b21573935d645137282e65118d921703b`.
- Archive/installed sizes: 15.14 MiB / 56 MiB.
- The release archive omits the required IPADIC license/notice, although the
  upstream source identifies the data. Product adoption would have to repair
  this distribution omission explicitly.

## Frozen v1 results

| Metric | Gate | Vibrato | Lindera |
|---|---:|---:|---:|
| Boundary micro precision | report | 96.8153% | 96.2025% |
| Boundary micro recall | report | 98.7013% | 98.7013% |
| Boundary micro F1 | >= 98% | **97.7492% FAIL** | **97.4359% FAIL** |
| Lemma exact | >= 97% | 98.3713% PASS | 98.3660% PASS |
| Reading exact | >= 97% | 97.3941% PASS | 97.7124% PASS |
| Invalid UTF-8 ranges | 0 | 0 PASS | 0 PASS |
| Reconstruction failures | 0 | 0 PASS | 0 PASS |
| Warmed P50 | report | 1.111 us | 1.531 us |
| Warmed P95 | <= 50 ms | 2.307 us PASS | 3.032 us PASS |
| Load time | report | 155.365 ms | 35.648 ms |
| Maximum RSS | report | 70,312 KiB | 75,708 KiB |

Vibrato exactly matched 155/160 cases; Lindera matched 154/160. The five shared
boundary mismatches are:

- `書き/直し/た` versus `書き直し/た`;
- `スマートフォン` versus `スマート/フォン`;
- one `……` token versus two `…` tokens;
- one full-width `２０２６` token versus four digit tokens; and
- `人間/らしい` versus `人間らしい`.

Lindera additionally split `たぶん` as `たぶ/ん`. These inputs are
project-authored and may be named without exposing game dialogue.

## Verdict

Both candidates miss the frozen 98% boundary-F1 hard gate, so protocol v1 is a
No-Go and retained product implementation stops here as required by
`docs/phase5-plan.md`.

The shared failures also reveal a protocol defect: v1 represents linguistically
acceptable segmentation choices with a single exact gold boundary set. Four
Unicode/compound grouping choices dominate the precision loss even though both
outputs preserve exact UTF-8 text, lemma/readings pass and latency is orders of
magnitude below the gate.

## Approved protocol v2 correction

Preserve this corpus, checksum and v1 result. Do not lower the 98% threshold.
Add only explicit alternative accepted tokenizations for the five shared cases
listed above, then rescore both frozen outputs. Keep Lindera's additional
`たぶ/ん` split as an error. No other gold field, case or metric changes.

The user explicitly approved this post-result correction on 2026-07-16. The
disposable runner then rescored the frozen candidate outputs without changing
the corpus, primary gold data, threshold or any non-boundary metric.

| Metric | Gate | Vibrato | Lindera |
|---|---:|---:|---:|
| Boundary micro precision | report | 100.0000% | 99.3671% |
| Boundary micro recall | report | 100.0000% | 100.0000% |
| Boundary micro F1 | >= 98% | **100.0000% PASS** | **99.6825% PASS** |

Lindera's additional `たぶ/ん` boundary remains an error as specified. The
original v1 results above remain the audit trail and are not recharacterized.

## Local Fate aggregate

The selected candidate was run against the frozen, user-proofread local Fate
set without writing text or per-sentence output into the repository.

- Fixture-set hash:
  `4f2c44a7663a9b2edb629a745a76816d082a845b845ec52e77f4f4522182a886`.
- 102 corrected utterances and 4,662 tokens.
- Zero empty analyses, invalid UTF-8 ranges or whitespace-normalized surface
  reconstruction failures.
- 101 tokens (2.17%) use the IPADIC unknown-word fallback without a lexical
  lemma/reading. Production mapping must preserve the surface and mark uncertain
  reading/alignment rather than inventing one.
- Warm single-pass P50/P95: 16.185 us / 31.164 us on the reference machine.

No systematic blocker appeared in the local set. Exact reconstruction differs
when the analyzer deliberately ignores whitespace; ordered byte ranges remain
the authoritative mapping to the original text.

## Selection

Vibrato `0.5.2` plus the audited upstream IPADIC resource is selected. Both
candidates pass protocol v2, but Vibrato has the stronger corrected boundary
score, smaller installed resource, lower warmed latency and a resource archive
that already includes its required license and modification notices. Lindera is
rejected for this phase; its faster load time does not outweigh those factors.

The retained application descriptor records resource SHA-256
`82a6da70bb4a17be70f20ff44f650f9ad1d2b0b4fcb2f39c17fc797f92d0ab75`
and configuration hash
`55138d0659ed97785577fea58e2f40a62253996691f05d322b7081d67c6654b1`.
The hashed canonical configuration is
`vibrato=0.5.2;ignore_space=true;ipadic_feature_map=v1;furigana_alignment=v1`.
The exact transitive unmaintained-only advisory assessment is recorded beside
the Vibrato adoption in `THIRD_PARTY_LICENSES.md` and narrowly enforced in
`deny.toml`.
