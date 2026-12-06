//! Paritas kamus ID/EN untuk fitur tambahan (Desember 2026).
//!
//! `Dictionary` yang bertipe sudah memaksa ID/EN punya bentuk yang sama, tetapi
//! `x: Record<string, string>` (`i18nExtra.ts`) tidak: kunci yang lupa
//! diterjemahkan hanya muncul sebagai kunci mentah di UI. Tes ini membaca berkas
//! sumber TS langsung, jadi tidak butuh toolchain JavaScript tambahan.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const EXTRA: &str = include_str!("../../src/lib/i18nExtra.ts");
const ID_HEADER: &str = "export const extraId: Record<string, string> = {";
const EN_HEADER: &str = "export const extraEn: Record<string, string> = {";

fn block<'a>(source: &'a str, header: &str) -> &'a str {
    let start = source
        .find(header)
        .unwrap_or_else(|| panic!("blok `{header}` tidak ditemukan"))
        + header.len();
    let rest = &source[start..];
    let end = rest.find("\n};").expect("blok kamus tidak ditutup");
    &rest[..end]
}

fn entries(block: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for raw in block.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let rest = line
            .strip_prefix('"')
            .unwrap_or_else(|| panic!("baris bukan entri kamus: {raw}"));
        let (key, rest) = rest
            .split_once("\":")
            .unwrap_or_else(|| panic!("kunci tidak ditutup: {raw}"));
        let value = rest
            .trim()
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix(','))
            .and_then(|value| value.strip_suffix('"'))
            .unwrap_or_else(|| panic!("nilai tidak berupa string: {raw}"));
        assert!(
            map.insert(key.to_string(), value.to_string()).is_none(),
            "kunci ganda: {key}"
        );
    }
    map
}

fn placeholders(value: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (start, _) in value.match_indices('{') {
        let rest = &value[start + 1..];
        let Some(end) = rest.find('}') else { continue };
        let name = &rest[..end];
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            names.insert(name.to_string());
        }
    }
    names
}

fn id_dictionary() -> BTreeMap<String, String> {
    entries(block(EXTRA, ID_HEADER))
}

#[test]
fn id_and_en_have_the_same_keys() {
    let id = id_dictionary();
    let en = entries(block(EXTRA, EN_HEADER));
    assert!(
        id.len() > 300,
        "hanya {} kunci terbaca dari extraId",
        id.len()
    );

    let only_id: Vec<&String> = id.keys().filter(|key| !en.contains_key(*key)).collect();
    let only_en: Vec<&String> = en.keys().filter(|key| !id.contains_key(*key)).collect();
    assert!(only_id.is_empty(), "kunci tanpa terjemahan EN: {only_id:?}");
    assert!(only_en.is_empty(), "kunci tanpa terjemahan ID: {only_en:?}");
}

#[test]
fn id_and_en_use_the_same_placeholders() {
    let id = id_dictionary();
    let en = entries(block(EXTRA, EN_HEADER));
    for (key, id_value) in &id {
        let Some(en_value) = en.get(key) else {
            continue;
        };
        assert_eq!(
            placeholders(id_value),
            placeholders(en_value),
            "parameter `{{...}}` berbeda untuk kunci {key}"
        );
    }
}

#[test]
fn every_literal_t_key_exists() {
    let id = id_dictionary();
    let mut missing = BTreeSet::new();
    let mut files = Vec::new();
    collect_sources(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../src"),
        &mut files,
    );
    assert!(!files.is_empty(), "tidak ada berkas TS/TSX yang ditemukan");

    for file in files {
        let source = std::fs::read_to_string(&file).expect("baca berkas TS");
        for key in literal_translate_keys(&source) {
            if !id.contains_key(&key) {
                missing.insert(format!("{}: {key}", file.display()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "kunci `t(\"...\")` tanpa entri: {missing:#?}"
    );
}

fn collect_sources(dir: PathBuf, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sources(path, files);
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "tsx")
        ) {
            files.push(path);
        }
    }
}

/// Kunci dari pemanggilan `t("kunci")`. Template literal dan nama variabel
/// sengaja dilewati: keduanya hanya bisa diperiksa saat runtime.
fn literal_translate_keys(source: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for (index, _) in source.match_indices("t(\"") {
        let before = source[..index].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let rest = &source[index + 3..];
        if let Some(end) = rest.find('"') {
            let key = &rest[..end];
            if !key.is_empty() && !key.contains('\n') {
                keys.push(key.to_string());
            }
        }
    }
    keys
}
