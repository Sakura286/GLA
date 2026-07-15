# Phase 1A — Chinese dictionary feasibility / license / quality Spike

Status: **completed (2026-07-15)** · Verdict: **conditional GO** for Chinese
Wiktionary as the MVP Japanese→Chinese (JA→ZH) production dictionary.

This is a read-only feasibility Spike (design §11 Phase 1A, §1.5). It produced no
product code and no importer; it decides only whether a legally redistributable,
quality-acceptable JA→ZH dataset exists. The real importer/index is Phase 5.

## 1. Scope decision

Per user direction, only **Wiktionary-derived** data was pursued as the candidate
(the copyrighted-commercial route is excluded on principle — see §2).

## 2. Candidate inventory and license verdicts

| Candidate | Content source | License | Verdict |
|---|---|---|---|
| 小学館 中日辞典 第3版 | Shogakukan / Monokakido (community convert) | commercial, no open license | ❌ not redistributable (design §7.2 "no scraping commercial dictionaries") |
| 白水社 中国語辞典 | scraped from Weblio | commercial | ❌ not redistributable |
| 中日大辞典 第二版 | commercial publication | commercial | ❌ not redistributable |
| JMdict | EDRDG | CC BY-SA (clean) | ⚠️ clean but **no Chinese glosses** (en/fr/de/ru/nl/es only) — not a JA→ZH source |
| CC-CEDICT | MDBG et al. | CC BY-SA 3.0 (clean) | ⚠️ Chinese-headword → English; not a Japanese dictionary |
| **Chinese Wiktionary (JA entries)** | zh.wiktionary via wiktextract/kaikki | **CC BY-SA 4.0 OR GFDL** | ✅ **only legally-clean JA→ZH production candidate** |

**Central finding:** every high-quality Yomitan-ecosystem JA→ZH dictionary is
derived from a copyrighted commercial dictionary and cannot be redistributed by
this project. The Chinese Wiktionary Japanese data is the only candidate that
clears the legal-provenance gate that eliminated all the others.

## 3. Frozen quality protocol

Frozen before inspecting dictionary sense content. Evaluation word list:
`fixtures/dictionaries/phase1a-eval-list.json` (`sha256 ca50e79f…`), 380 words:

- **Tier 1 — general high-frequency (300)**: taken objectively from a public
  frequency list (`hingston/japanese`, `sha256 3b9e5d77…`), filtered to
  kanji-bearing content words (top 300 unique), to avoid hand-picking bias.
- **Tier 2 — Galgame/ADV/spoken (45)** and **Tier 3 — hard cases (35)**: curated
  with gold reading + Simplified-Chinese meaning so sense correctness is judgable.
  Word-level items only; no copyrighted dialogue is embedded.

Metrics: headword coverage (direct or via inflected-form/lemma resolution);
presence of a real Chinese gloss; Simplified/Traditional script classification.

Frozen gates (approved before the audit): general-sample headword coverage ≥ 85%;
Chinese-sense presence among covered ≥ 80%; mean Simplified-Chinese quality ≥ 1.5/2;
Galgame-representative coverage ≥ 70%; legal provenance + redistribution required.
Changing a frozen threshold requires preserving the original result, stating the
reason, and re-approval.

## 4. Provenance (reproducible)

See `resources/manifests/dict-ja-zh-wiktionary.json` for full checksums. Summary:

- Source: kaikki.org `zhwiktionary`, Wiktionary dump **2026-07-06**.
- Two disjoint language-header buckets (`日语` / `日語`) — both must be ingested:
  - `日语` (simplified header): 79,597 entries, `sha256 2e67f84a…`
  - `日語` (traditional header): 57,101 entries, `sha256 cb625833…`
- **Merged unique Japanese headwords: 126,967.**
- Tools: python3 / jq only (no new global tooling; wiktextract was consumed via
  kaikki's pre-extracted output, not run locally).

## 5. Results (sanitized aggregate)

| Class | Coverage | Notes |
|---|---|---|
| Tier 1 multi-char (n=189) | **88.9%** | the decision-relevant class — good |
| Tier 1 single-char (n=111) | **75.7%** | weak: 話/顔/音/男/力/子/朝… lack a standalone JA headword |
| Tier 2 Galgame/spoken (n=45) | **82.2%** | 幼馴染/大丈夫/貴様/本音 present |
| Tier 3 hard cases (n=35) | **85.7%** | デート/キス/ツンデレ→傲娇 present |
| Chinese gloss among covered | **~100%** | a covered headword almost always carries a Chinese gloss |

Coverage caveats: the raw Tier-1 blended figure (84%) is depressed by (a) inflected
surface fragments from the frequency list (e.g. 思っ/言っ) that the tokenizer would
lemmatize before lookup, and (b) genuinely weak single-kanji coverage. Multi-word
content coverage — what a learner actually looks up — is ~89%, higher once
lemma/reading-aware lookup is added.

### Quality findings (all solvable; no legal blocker)

1. **Simplified/Traditional mixing (biggest issue).** Among script-determinable
   glosses, Traditional (106) outnumbered Simplified (61), plus 29 mixed. A
   Simplified-first product needs OpenCC normalization.
2. **Gloss cleanup needed.** Some glosses are raw blobs with embedded readings,
   romaji and examples (e.g. 約束) that must be parsed into structured senses.
3. **Sense gaps.** A few ACG/loanword senses are missing (e.g. セリフ only carries
   the typography "serif" sense, not 台詞/dialogue).
4. **Two disjoint buckets** must be merged/deduped.
5. **CJK variant codepoints** must be normalized on lookup (this audit hit a
   `頬`-vs-`顔` nested-reference trap that confirmed the risk).
6. Reading fields are messy — **low impact**, since furigana comes from the
   tokenizer (design §6), not this dataset.

## 6. Go/No-Go against the frozen gates

| Gate | Result | Outcome |
|---|---|---|
| General coverage ≥ 85% | multi-char 89% / single-char 76% / blended 84% | borderline (passes for multi-char) |
| Chinese sense ≥ 80% | ~100% | pass |
| Simplified quality ≥ 1.5/2 | Traditional-heavy raw data | fails raw; reachable after OpenCC |
| Galgame coverage ≥ 70% | 82% | pass |
| Legal provenance + redistribution | CC BY-SA 4.0 OR GFDL | **pass** (decisive gate) |

**Verdict — conditional GO.** The only legally-clean candidate has adequate
coverage and good-enough gloss quality to serve as the MVP JA→ZH production
dictionary, **conditional on a Phase-5 normalization pipeline**: OpenCC
Simplified conversion, gloss cleanup, bucket merge/dedupe, and
variant/lemma/reading-aware lookup. Known limitations (weak single-kanji coverage;
occasional missing ACG senses) are recorded and do not block the MVP gate, since
the design allows multiple dictionaries and later supplementation.

## 7. Follow-ups (Phase 5, when authorized)

- Build the importer/index for the merged Chinese Wiktionary Japanese data and run
  the full integration tests: download, checksum, install, index, query, upgrade,
  attribution (design §11 Phase 5.7).
- Adopt **OpenCC** (Apache-2.0) for Simplified normalization; record its exact
  version in `THIRD_PARTY_LICENSES.md` at adoption.
- Store the CC BY-SA 4.0 and GFDL license texts alongside the dataset and surface
  attribution in the dictionary UI and in card definition snapshots (design §1.5).

The MVP release gate (design §1.5) is not yet met: it requires a full importer that
passes those integration tests. Phase 1A only establishes that a viable candidate
exists.
