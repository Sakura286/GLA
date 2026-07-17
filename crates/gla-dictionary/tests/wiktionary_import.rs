use std::fs;

use gla_dictionary::{
    SimplifiedChineseConverter, WiktionaryImportError, WiktionaryImporter, WiktionaryLimits,
    WiktionarySource,
};
use sha2::{Digest, Sha256};
use tempfile::tempdir;

fn write_source(name: &str, contents: &str) -> (tempfile::TempDir, std::path::PathBuf, String) {
    let directory = tempdir().unwrap();
    let path = directory.path().join(name);
    fs::write(&path, contents).unwrap();
    let checksum = Sha256::digest(contents.as_bytes()).iter().fold(
        String::with_capacity(64),
        |mut output, byte| {
            use std::fmt::Write as _;
            write!(output, "{byte:02x}").unwrap();
            output
        },
    );
    (directory, path, checksum)
}

#[test]
fn streams_both_buckets_deduplicates_and_preserves_provenance() {
    let first = concat!(
        r#"{"word":"辭書","lang_code":"ja","lang":"日语","pos":"noun","senses":[{"id":"辭書-ja-noun-1","glosses":["軟體詞典"],"examples":[{"text":"must not become a gloss"}]}],"forms":[{"form":"辞書","tags":["alternative"]}],"future_top":{"x":1}}"#,
        "\n",
    );
    let second = concat!(
        r#"{"word":"辭書","lang_code":"ja","lang":"日語","pos":"noun","senses":[{"id":"辭書-ja-noun-1","glosses":["軟體詞典"],"future_sense":true}],"forms":[{"form":"じしょ","tags":["hiragana"]}]}"#,
        "\n",
        r#"{"word":"読む","lang_code":"ja","lang":"日語","pos":"verb","senses":[{"id":"読む-ja-verb-1","glosses":["閱讀"]}]}"#,
        "\n",
    );
    let (_first_dir, first_path, first_checksum) = write_source("simplified.jsonl", first);
    let (_second_dir, second_path, second_checksum) = write_source("traditional.jsonl", second);
    let sources = [
        WiktionarySource::new(&first_path, &first_checksum, "日语"),
        WiktionarySource::new(&second_path, &second_checksum, "日語"),
    ];

    let converter = SimplifiedChineseConverter::new().unwrap();
    let imported = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(&sources, &converter)
        .unwrap();

    assert_eq!(imported.dictionary().entries().len(), 2);
    let entry = &imported.dictionary().entries()[0];
    assert_eq!(entry.term(), "読む");
    assert_eq!(entry.glosses()[0].original(), "閱讀");
    assert_eq!(entry.glosses()[0].display(), "阅读");
    let entry = &imported.dictionary().entries()[1];
    assert_eq!(entry.term(), "辭書");
    assert_eq!(entry.glosses().len(), 1);
    assert_eq!(entry.glosses()[0].original(), "軟體詞典");
    assert_eq!(entry.glosses()[0].display(), "软体词典");
    assert_eq!(entry.lookup_keys(), &["じしょ", "辞書", "辭書"]);
    assert_eq!(entry.provenance().len(), 2);
    assert!(entry.attribution_url().ends_with("/%E8%BE%AD%E6%9B%B8"));
    assert_eq!(imported.report().input_lines(), 3);
    assert_eq!(imported.report().accepted_entries(), 2);
    assert_eq!(imported.report().duplicate_entries(), 1);
    assert_eq!(imported.report().unknown_top_level_fields(), 1);
    assert_eq!(imported.report().unknown_sense_fields(), 1);
}

#[test]
fn rejects_wrong_bucket_language_malformed_lines_and_oversized_lines() {
    let valid_wrong_bucket = concat!(
        r#"{"word":"読む","lang_code":"ja","lang":"日語","pos":"verb","senses":[{"glosses":["閱讀"]}]}"#,
        "\n",
    );
    let (_dir, path, checksum) = write_source("source.jsonl", valid_wrong_bucket);
    let converter = SimplifiedChineseConverter::new().unwrap();
    let error = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(
            &[WiktionarySource::new(&path, &checksum, "日语")],
            &converter,
        )
        .unwrap_err();
    assert!(matches!(
        error,
        WiktionaryImportError::UnexpectedLanguageHeader { line: 1 }
    ));

    let (_dir, path, checksum) = write_source("source.jsonl", "not-json\n");
    let error = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(
            &[WiktionarySource::new(&path, &checksum, "日语")],
            &converter,
        )
        .unwrap_err();
    assert!(matches!(
        error,
        WiktionaryImportError::InvalidJsonLine { line: 1 }
    ));

    let oversized = format!("{{\"word\":\"{}\"}}\n", "x".repeat(5_000));
    let (_dir, path, checksum) = write_source("source.jsonl", &oversized);
    let error = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(
            &[WiktionarySource::new(&path, &checksum, "日语")],
            &converter,
        )
        .unwrap_err();
    assert!(matches!(
        error,
        WiktionaryImportError::LineTooLarge { line: 1 }
    ));
}

#[test]
fn rejects_checksum_mismatch_and_non_japanese_records() {
    let source = concat!(
        r#"{"word":"test","lang_code":"en","lang":"日语","pos":"noun","senses":[{"glosses":["測試"]}]}"#,
        "\n",
    );
    let (_dir, path, checksum) = write_source("source.jsonl", source);
    let converter = SimplifiedChineseConverter::new().unwrap();
    let importer = WiktionaryImporter::new(WiktionaryLimits::for_tests());
    let error = importer
        .inspect(
            &[WiktionarySource::new(&path, "0".repeat(64), "日语")],
            &converter,
        )
        .unwrap_err();
    assert!(matches!(error, WiktionaryImportError::ChecksumMismatch));

    let imported = importer
        .inspect(
            &[WiktionarySource::new(&path, &checksum, "日语")],
            &converter,
        )
        .unwrap();
    assert!(imported.dictionary().entries().is_empty());
    assert_eq!(imported.report().skipped_non_japanese(), 1);
}

#[test]
fn streaming_import_observes_cancellation_without_parsing_content() {
    let source = concat!(
        r#"{"word":"読む","lang_code":"ja","lang":"日语","pos":"verb","senses":[{"glosses":["閱讀"]}]}"#,
        "\n",
    );
    let (_dir, path, checksum) = write_source("source.jsonl", source);
    let converter = SimplifiedChineseConverter::new().unwrap();

    let error = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect_cancellable(
            &[WiktionarySource::new(&path, &checksum, "日语")],
            &converter,
            || true,
        )
        .unwrap_err();

    assert_eq!(error, WiktionaryImportError::Cancelled);
}

#[test]
#[ignore = "requires the exact manifest-pinned Kaikki JSONL resources"]
fn real_resources_build_deterministic_index_without_printing_dictionary_content() {
    use std::time::Instant;

    use gla_dictionary::{
        DictionaryIndex, DictionaryIndexBuilder, DictionaryIndexSpec, LookupCandidate, MatchKind,
    };

    let simplified =
        std::env::var_os("GLA_WIKTIONARY_SIMPLIFIED").expect("set GLA_WIKTIONARY_SIMPLIFIED");
    let traditional =
        std::env::var_os("GLA_WIKTIONARY_TRADITIONAL").expect("set GLA_WIKTIONARY_TRADITIONAL");
    let simplified_sha = std::env::var("GLA_WIKTIONARY_SIMPLIFIED_SHA256")
        .expect("set GLA_WIKTIONARY_SIMPLIFIED_SHA256");
    let traditional_sha = std::env::var("GLA_WIKTIONARY_TRADITIONAL_SHA256")
        .expect("set GLA_WIKTIONARY_TRADITIONAL_SHA256");
    let sources = [
        WiktionarySource::new(simplified, &simplified_sha, "日语"),
        WiktionarySource::new(traditional, &traditional_sha, "日語"),
    ];
    let converter = SimplifiedChineseConverter::new().unwrap();
    let import_started = Instant::now();
    let imported = WiktionaryImporter::new(WiktionaryLimits::default())
        .inspect(&sources, &converter)
        .unwrap();
    let import_elapsed = import_started.elapsed();
    let combined_checksum = format!("{simplified_sha}{traditional_sha}");
    let combined_checksum: String = Sha256::digest(combined_checksum.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let transform_hash: String =
        Sha256::digest(b"wiktionary-transform-v1+opencc-t2s-gla-cleanup-v1")
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
    let spec = DictionaryIndexSpec::new(
        "dict-ja-zh-wiktionary".to_owned(),
        "zhwiktionary@2026-07-06".to_owned(),
        combined_checksum,
        transform_hash,
    )
    .unwrap();
    let directory = tempdir().unwrap();
    let index_path = directory.path().join("dictionary.sqlite3");
    let build_started = Instant::now();
    DictionaryIndexBuilder::build_normalized(&index_path, &spec, imported.dictionary()).unwrap();
    let build_elapsed = build_started.elapsed();
    let repeated = WiktionaryImporter::new(WiktionaryLimits::default())
        .inspect(&sources, &converter)
        .unwrap();
    assert_eq!(repeated.dictionary(), imported.dictionary());
    let repeated_index_path = directory.path().join("dictionary-repeated.sqlite3");
    DictionaryIndexBuilder::build_normalized(&repeated_index_path, &spec, repeated.dictionary())
        .unwrap();
    assert_eq!(
        Sha256::digest(fs::read(&index_path).unwrap()),
        Sha256::digest(fs::read(&repeated_index_path).unwrap()),
        "identical inputs must produce byte-identical immutable indexes"
    );
    let index = DictionaryIndex::open(&index_path, &spec).unwrap();
    let evaluation_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/dictionaries/phase1a-eval-list.json");
    let evaluation: serde_json::Value =
        serde_json::from_slice(&fs::read(evaluation_path).unwrap()).unwrap();
    let evaluation = evaluation["entries"].as_array().unwrap();
    let mut general_multi_total = 0_usize;
    let mut general_multi_covered = 0_usize;
    let mut spoken_total = 0_usize;
    let mut spoken_covered = 0_usize;
    let mut covered = 0_usize;
    let mut covered_with_chinese = 0_usize;
    let mut simplified_score = 0_usize;
    let mut query_latencies = Vec::with_capacity(evaluation.len());
    for item in evaluation {
        let surface = item["surface"].as_str().unwrap();
        let tier = item["tier"].as_u64().unwrap();
        let mut candidates =
            vec![LookupCandidate::new(surface.to_owned(), MatchKind::Lemma).unwrap()];
        if let Some(reading) = item["reading"].as_str() {
            candidates.push(LookupCandidate::new(reading.to_owned(), MatchKind::Reading).unwrap());
        }
        let query_started = Instant::now();
        let results = index.lookup(&candidates, 20).unwrap();
        query_latencies.push(query_started.elapsed().as_micros());
        let is_covered = !results.is_empty();
        if tier == 1 && surface.chars().count() > 1 {
            general_multi_total += 1;
            general_multi_covered += usize::from(is_covered);
        }
        if tier == 2 {
            spoken_total += 1;
            spoken_covered += usize::from(is_covered);
        }
        if is_covered {
            covered += 1;
            let has_chinese = results
                .iter()
                .flat_map(|result| result.senses())
                .map(|sense| sense.displayed_gloss())
                .any(|gloss| gloss.chars().any(is_cjk));
            covered_with_chinese += usize::from(has_chinese);
            let all_simplified = results
                .iter()
                .flat_map(|result| result.senses())
                .map(|sense| sense.displayed_gloss())
                .all(|gloss| converter.convert(gloss).is_ok_and(|value| value == gloss));
            simplified_score += if has_chinese && all_simplified {
                2
            } else if has_chinese {
                1
            } else {
                0
            };
        }
    }
    query_latencies.sort_unstable();
    let query_p95_us = query_latencies[query_latencies.len() * 95 / 100];
    let general_multi_percent = general_multi_covered as f64 * 100.0 / general_multi_total as f64;
    let spoken_percent = spoken_covered as f64 * 100.0 / spoken_total as f64;
    let chinese_percent = covered_with_chinese as f64 * 100.0 / covered as f64;
    let simplified_mean = simplified_score as f64 / covered as f64;
    assert!(general_multi_percent >= 85.0);
    assert!(spoken_percent >= 70.0);
    assert!(chinese_percent >= 80.0);
    assert!(simplified_mean >= 1.5);
    assert!(query_p95_us <= 100_000);
    let report = imported.report();
    eprintln!(
        "lines={} accepted={} duplicates={} skipped_non_ja={} skipped_no_gloss={} unknown_top={} unknown_sense={} unknown_form={} general_multi_total={} general_multi_covered={} general_multi_pct={:.2} spoken_total={} spoken_covered={} spoken_pct={:.2} covered={} covered_with_chinese={} chinese_pct={:.2} simplified_mean={:.4} import_ms={} build_ms={} index_bytes={} warmed_query_p95_us={}",
        report.input_lines(),
        report.accepted_entries(),
        report.duplicate_entries(),
        report.skipped_non_japanese(),
        report.skipped_without_glosses(),
        report.unknown_top_level_fields(),
        report.unknown_sense_fields(),
        report.unknown_form_fields(),
        general_multi_total,
        general_multi_covered,
        general_multi_percent,
        spoken_total,
        spoken_covered,
        spoken_percent,
        covered,
        covered_with_chinese,
        chinese_percent,
        simplified_mean,
        import_elapsed.as_millis(),
        build_elapsed.as_millis(),
        fs::metadata(index_path).unwrap().len(),
        query_p95_us,
    );
}

fn is_cjk(character: char) -> bool {
    matches!(
        character as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F
    )
}
