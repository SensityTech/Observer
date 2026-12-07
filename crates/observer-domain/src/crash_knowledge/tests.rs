use super::*;

fn subject(signature: &str, form: CrashForm) -> CrashSubject<'_> {
    CrashSubject {
        signature,
        form,
        label: None,
        module: None,
        game_build: None,
        resource: None,
    }
}

fn hash() -> CrashSubject<'static> {
    CrashSubject {
        label: Some("kilo-ohio-lemon"),
        module: Some("GTA5.exe"),
        game_build: Some(3095),
        ..subject("hash:GTA5_b3095.exe+1A2B3C", CrashForm::Hash)
    }
}

fn fields(matcher: CrashMatch) -> CrashNoteFields {
    CrashNoteFields {
        matcher,
        title: "Streaming memory runs out".to_owned(),
        cause: "Too many large textures.".to_owned(),
        player_fix: String::new(),
        server_fix: String::new(),
        resource: None,
        links: vec!["https://docs.fivem.net/docs/".to_owned()],
        confidence: CrashConfidence::Likely,
    }
}

fn module(name: &str) -> CrashMatch {
    CrashMatch {
        module: Some(name.to_owned()),
        ..CrashMatch::default()
    }
}

fn note(key: &str, matcher: CrashMatch) -> CrashNote {
    CrashNote {
        id: Some(1),
        key: key.to_owned(),
        origin: CrashNoteOrigin::Server,
        note: fields(matcher),
        author: "owner".to_owned(),
        written: Timestamp::UNIX_EPOCH,
        edited_by: None,
        edited: None,
        version: 1,
        findings: 0,
    }
}

fn entry(key: &str, matcher: CrashMatch) -> KnowledgeFileEntry {
    KnowledgeFileEntry {
        key: key.to_owned(),
        author: "a community".to_owned(),
        written: Timestamp::UNIX_EPOCH,
        updated: None,
        note: fields(matcher),
    }
}

const KEY_A: &str = "0123456789abcdef0123456789abcdef";
const KEY_B: &str = "fedcba9876543210fedcba9876543210";

#[test]
fn a_whole_signature_matches_only_itself() {
    let matcher = CrashMatch {
        signature: Some("hash:GTA5_b3095.exe+1A2B3C".to_owned()),
        ..CrashMatch::default()
    };
    assert!(matcher.matches(&hash()));
    assert!(!matcher.matches(&subject("hash:GTA5_b3095.exe+1A2B3D", CrashForm::Hash)));
}

#[test]
fn a_pattern_matches_when_every_part_it_gives_matches() {
    assert!(
        module("gta5.EXE").matches(&hash()),
        "a module's case does not matter"
    );
    let narrower = CrashMatch {
        game_build: Some(3095),
        label: Some("kilo-ohio-lemon".to_owned()),
        ..module("GTA5.exe")
    };
    assert!(narrower.matches(&hash()));
    let other_build = CrashMatch {
        game_build: Some(2944),
        ..module("GTA5.exe")
    };
    assert!(!other_build.matches(&hash()));
    assert!(!module("GTA5.exe").matches(&subject("error:ERR_GFX_D3D_INIT", CrashForm::Error)));
}

#[test]
fn an_offset_range_holds_both_its_ends_and_reads_hash_and_symbol_offsets() {
    let range = |from: &str, to: &str| CrashMatch {
        offset_from: Some(from.to_owned()),
        offset_to: Some(to.to_owned()),
        ..module("GTA5.exe")
    };
    assert!(range("1A2B3C", "1A2B3C").matches(&hash()));
    assert!(range("0x1a0000", "0x1affff").matches(&hash()));
    assert!(!range("1A2B3D", "1FFFFF").matches(&hash()));
    let symbol = CrashSubject {
        module: Some("GTA5.exe"),
        ..subject("symbol:GTA5_b3095.exe!sub_140A1B2C3+0x1c", CrashForm::Symbol)
    };
    assert!(range("10", "20").matches(&symbol));
    let error = subject("error:ERR_GFX_D3D_INIT", CrashForm::Error);
    let from_only = CrashMatch {
        offset_from: Some("0".to_owned()),
        ..CrashMatch::default()
    };
    assert!(
        !from_only.matches(&error),
        "a signature with no offset is out of every range"
    );
}

#[test]
fn a_code_is_an_error_code_or_a_loads_exception_code() {
    let code = |code: &str| CrashMatch {
        code: Some(code.to_owned()),
        ..CrashMatch::default()
    };
    assert!(code("err_gfx_d3d_init").matches(&subject("error:ERR_GFX_D3D_INIT", CrashForm::Error)));
    let load = CrashSubject {
        resource: Some("cars"),
        ..subject("load:c0000005:cars", CrashForm::Load)
    };
    assert!(code("c0000005").matches(&load));
    let both = CrashMatch {
        resource: Some("cars".to_owned()),
        ..code("c0000005")
    };
    assert!(both.matches(&load));
    assert!(!code("c0000005").matches(&hash()));
}

#[test]
fn the_narrowest_entry_comes_first() {
    let notes = [
        note(KEY_A, module("GTA5.exe")),
        note(
            KEY_B,
            CrashMatch {
                signature: Some("hash:GTA5_b3095.exe+1A2B3C".to_owned()),
                ..CrashMatch::default()
            },
        ),
    ];
    let found = explain(&notes, &hash());
    assert_eq!(
        found.iter().map(|note| note.key.as_str()).collect::<Vec<_>>(),
        [KEY_B, KEY_A]
    );
}

#[test]
fn an_entry_is_refused_for_what_would_make_it_unsafe_or_useless() {
    let refused = |change: fn(&mut CrashNoteFields)| {
        let mut fields = fields(module("GTA5.exe"));
        change(&mut fields);
        fields.checked().err()
    };
    assert_eq!(refused(|_| {}), None);
    assert_eq!(
        refused(|f| f.title = "  ".to_owned()),
        Some(CrashNoteProblem::Title)
    );
    assert_eq!(
        refused(|f| f.title = "a\nb".to_owned()),
        Some(CrashNoteProblem::Title)
    );
    assert_eq!(refused(|f| f.cause = String::new()), Some(CrashNoteProblem::Text));
    assert_eq!(
        refused(|f| f.cause = "a\u{1b}[31m".to_owned()),
        Some(CrashNoteProblem::Text)
    );
    assert_eq!(
        refused(|f| f.cause = "x".repeat(MAX_TEXT_CHARS + 1)),
        Some(CrashNoteProblem::Text)
    );
    for link in [
        "javascript:alert(1)",
        "data:text/html,<b>",
        "https://",
        "https://user@host/",
        "https://host/a b",
        "https://host/\"><script>",
        "ftp://host/",
    ] {
        let mut with_link = fields(module("GTA5.exe"));
        with_link.links = vec![link.to_owned()];
        assert_eq!(with_link.checked().err(), Some(CrashNoteProblem::Link), "{link}");
    }
    assert_eq!(
        refused(|f| f.links = vec!["https://forum.cfx.re/t/1".to_owned(); MAX_LINKS + 1]),
        Some(CrashNoteProblem::Link)
    );
    assert_eq!(
        refused(|f| f.matcher = CrashMatch::default()),
        Some(CrashNoteProblem::NoPart)
    );
    assert_eq!(
        refused(|f| f.matcher.signature = Some("hash:GTA5.exe+1".to_owned())),
        Some(CrashNoteProblem::SignatureAlone)
    );
    assert_eq!(
        refused(|f| f.matcher = CrashMatch {
            signature: Some("nothing:at all".to_owned()),
            ..CrashMatch::default()
        }),
        Some(CrashNoteProblem::Signature)
    );
    assert_eq!(
        refused(|f| f.matcher.module = Some("a b".to_owned())),
        Some(CrashNoteProblem::Part)
    );
    assert_eq!(
        refused(|f| {
            f.matcher.offset_from = Some("20".to_owned());
            f.matcher.offset_to = Some("10".to_owned());
        }),
        Some(CrashNoteProblem::Offset)
    );
    assert_eq!(
        refused(|f| f.matcher.offset_to = Some("xyz".to_owned())),
        Some(CrashNoteProblem::Offset)
    );
}

#[test]
fn an_entry_loses_its_outer_whitespace_and_its_empty_links() {
    let mut fields = fields(module("GTA5.exe"));
    fields.title = "  Title \t".to_owned();
    fields.links = vec![" https://forum.cfx.re/ ".to_owned(), "  ".to_owned()];
    fields.resource = Some("  ".to_owned());
    let checked = fields.checked().unwrap();
    assert_eq!(checked.title, "Title");
    assert_eq!(checked.links, ["https://forum.cfx.re/"]);
    assert_eq!(checked.resource, None);
}

fn file(entries: &[serde_json::Value]) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "format": FILE_FORMAT,
        "version": FILE_VERSION,
        "exported": null,
        "entries": entries,
    }))
    .unwrap()
}

#[test]
fn a_file_round_trips_through_its_json() {
    let written = KnowledgeFile {
        format: FILE_FORMAT.to_owned(),
        version: FILE_VERSION,
        exported: Some(Timestamp::UNIX_EPOCH),
        entries: vec![entry(KEY_A, module("GTA5.exe"))],
    };
    let read = read_file(&serde_json::to_vec(&written).unwrap()).unwrap();
    assert_eq!(read.entries, written.entries);
    assert_eq!(read.skipped, []);
}

#[test]
fn a_file_is_refused_whole_past_its_limits_or_of_another_format() {
    assert_eq!(
        read_file(&vec![b' '; MAX_FILE_BYTES + 1]),
        Err(KnowledgeFileProblem::TooLarge)
    );
    assert_eq!(read_file(b"<html>"), Err(KnowledgeFileProblem::Unreadable));
    let other = serde_json::to_vec(&serde_json::json!({"format": "txadmin", "version": 1, "entries": []}));
    assert_eq!(read_file(&other.unwrap()), Err(KnowledgeFileProblem::Format));
    let newer = serde_json::to_vec(&serde_json::json!({"format": FILE_FORMAT, "version": 2, "entries": []}));
    assert_eq!(read_file(&newer.unwrap()), Err(KnowledgeFileProblem::Format));
    let many = vec![serde_json::Value::Null; MAX_FILE_ENTRIES + 1];
    assert_eq!(read_file(&file(&many)), Err(KnowledgeFileProblem::TooManyEntries));
}

#[test]
fn a_files_bad_entries_are_left_out_and_said_so() {
    let good = serde_json::to_value(entry(KEY_A, module("GTA5.exe"))).unwrap();
    let mut bad_key = good.clone();
    bad_key["key"] = "../../etc".into();
    let mut bad_link = serde_json::to_value(entry(KEY_B, module("GTA5.exe"))).unwrap();
    bad_link["note"]["links"] = serde_json::json!(["javascript:alert(1)"]);
    let mut extra = good.clone();
    extra["html"] = "<b>".into();
    let read = read_file(&file(&[good.clone(), bad_key, bad_link, good, extra])).unwrap();
    assert_eq!(read.entries.len(), 1);
    assert_eq!(
        read.skipped,
        [
            SkippedKnowledgeEntry {
                index: 1,
                problem: Some(CrashNoteProblem::Key)
            },
            SkippedKnowledgeEntry {
                index: 2,
                problem: Some(CrashNoteProblem::Link)
            },
            SkippedKnowledgeEntry {
                index: 3,
                problem: None
            },
            SkippedKnowledgeEntry {
                index: 4,
                problem: Some(CrashNoteProblem::Shape)
            },
        ]
    );
}

#[test]
fn an_import_never_lands_on_an_entry_here_without_saying_so() {
    let own = [note(KEY_A, module("GTA5.exe"))];
    let same = entry(KEY_A, module("GTA5.exe"));
    let mut reworded = same.clone();
    reworded.note.cause = "Something else.".to_owned();
    let same_match = entry(KEY_B, module("GTA5.exe"));
    let new = entry(KEY_B, module("gta-streaming-five.dll"));
    assert_eq!(
        plan_import(&own, &[same, reworded, same_match, new]),
        [
            Landing::Same,
            Landing::Conflict { with: 0 },
            Landing::Conflict { with: 0 },
            Landing::New
        ]
    );
}

#[test]
fn a_key_is_32_lowercase_hex_digits() {
    let key = key_from([0xab; 16]);
    assert_eq!(key, "ab".repeat(16));
    assert!(is_key(&key));
    assert!(!is_key(&key.to_uppercase()));
    assert!(!is_key("ab"));
}
