//! Vestium's cases for `dctPackage.ts`, on packages built the way its tests build them.

use super::*;

/// A value to write, as Vestium's test helper `pack` takes one.
enum Plain {
    Nil,
    Bool(bool),
    Int(i64),
    Str(&'static str),
    Bin(Vec<u8>),
    Array(Vec<Plain>),
    Map(Vec<(&'static str, Plain)>),
}

fn write_length(out: &mut Vec<u8>, short: u8, small: u8, length: usize) {
    if length < 16 {
        out.push(short | u8::try_from(length).unwrap());
    } else {
        out.push(small);
        out.extend_from_slice(&u32::try_from(length).unwrap().to_be_bytes());
    }
}

fn pack(value: &Plain, out: &mut Vec<u8>) {
    match value {
        Plain::Nil => out.push(0xc0),
        Plain::Bool(value) => out.push(if *value { 0xc3 } else { 0xc2 }),
        Plain::Int(value) => {
            out.push(0xd3);
            out.extend_from_slice(&value.to_be_bytes());
        }
        Plain::Str(text) => {
            out.push(0xdb);
            out.extend_from_slice(&u32::try_from(text.len()).unwrap().to_be_bytes());
            out.extend_from_slice(text.as_bytes());
        }
        Plain::Bin(bytes) => {
            out.push(0xc6);
            out.extend_from_slice(&u32::try_from(bytes.len()).unwrap().to_be_bytes());
            out.extend_from_slice(bytes);
        }
        Plain::Array(values) => {
            write_length(out, 0x90, 0xdd, values.len());
            for value in values {
                pack(value, out);
            }
        }
        Plain::Map(entries) => {
            write_length(out, 0x80, 0xdf, entries.len());
            for (key, value) in entries {
                pack(&Plain::Str(key), out);
                pack(value, out);
            }
        }
    }
}

/// One LZ4 block of literals only: valid, and what MessagePack-CSharp would decode.
fn lz4_literals(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let length = data.len();
    if length < 15 {
        out.push(u8::try_from(length << 4).unwrap());
    } else {
        out.push(0xf0);
        let mut rest = length - 15;
        while rest >= 255 {
            out.push(255);
            rest -= 255;
        }
        out.push(u8::try_from(rest).unwrap());
    }
    out.extend_from_slice(data);
    out
}

fn container(document: &Plain) -> Vec<u8> {
    let mut plain = Vec::new();
    pack(document, &mut plain);
    let block = lz4_literals(&plain);
    let mut table = Vec::new();
    table.push(0xce);
    table.extend_from_slice(&u32::try_from(plain.len()).unwrap().to_be_bytes());
    let mut out = vec![0x92, 0xc7, u8::try_from(table.len()).unwrap(), 98];
    out.extend_from_slice(&table);
    out.push(0xc6);
    out.extend_from_slice(&u32::try_from(block.len()).unwrap().to_be_bytes());
    out.extend_from_slice(&block);
    out
}

const RSC7: [u8; 8] = [0x52, 0x53, 0x43, 0x37, 0, 0, 0, 0];

fn texture(id: &'static str, position: i64, name: &'static str) -> Plain {
    Plain::Map(vec![
        ("Position", Plain::Int(position)),
        ("Id", Plain::Str(id)),
        ("FilePath", Plain::Str("x.ytd")),
        ("OriginalFileName", Plain::Str(name)),
        ("IsDummy", Plain::Bool(false)),
    ])
}

fn garment(id: &'static str, overrides: Vec<(&'static str, Plain)>) -> Plain {
    let mut entries = vec![
        ("Id", Plain::Str(id)),
        ("MainPath", Plain::Str("main.ydd")),
        ("Position", Plain::Int(0)),
        ("ClothType", Plain::Int(0)),
        ("DrawableType", Plain::Int(11)),
        ("TargetGender", Plain::Int(0)),
        ("DrawableSkinType", Plain::Int(0)),
        ("IsDummy", Plain::Bool(false)),
        (
            "OriginalFileName",
            Plain::Str("mp_m_freemode_01_mp_m_test^jbib_012_u.ydd"),
        ),
        ("MeshPhysicsFilePath", Plain::Str("")),
        ("FirstPersonModelFilePath", Plain::Nil),
        (
            "PedComponentFlags",
            Plain::Map(vec![
                ("Flag5", Plain::Bool(false)),
                ("HighHeelHeight", Plain::Int(1)),
            ]),
        ),
        (
            "PedComponentOptions",
            Plain::Map(vec![("Flags", Plain::Int(0)), ("HideHairs", Plain::Bool(false))]),
        ),
        ("Textures", Plain::Array(Vec::new())),
    ];
    for (key, value) in overrides {
        if let Some(entry) = entries.iter_mut().find(|(name, _)| *name == key) {
            entry.1 = value;
        } else {
            entries.push((key, value));
        }
    }
    Plain::Map(entries)
}

fn document(garments: Vec<Plain>, blobs: Vec<(&'static str, Vec<u8>)>) -> Plain {
    Plain::Map(vec![
        ("Version", Plain::Int(1)),
        ("ClothData", Plain::Array(garments)),
        ("DecorationData", Plain::Array(vec![Plain::Map(Vec::new())])),
        ("FacialOverlayData", Plain::Array(Vec::new())),
        (
            "AppearanceItemsData",
            Plain::Map(
                blobs
                    .into_iter()
                    .map(|(key, bytes)| (key, Plain::Bin(bytes)))
                    .collect(),
            ),
        ),
    ])
}

#[test]
fn lz4_back_references_are_followed() {
    let block = [0x40, b'A', b'B', b'C', b'D', 0x04, 0x00];
    let mut raw = vec![0x92, 0xc7, 1, 98, 8, 0xc6];
    raw.extend_from_slice(&u32::try_from(block.len()).unwrap().to_be_bytes());
    raw.extend_from_slice(&block);
    assert_eq!(&*decompress(&raw).unwrap(), b"ABCDABCD");
}

#[test]
fn the_block_table_of_a_real_package_is_honoured() {
    let header = [
        0x94, 0xc7, 0x09, 0x62, 0xcd, 0x05, 0xd0, 0xcd, 0xf1, 0x91, 0xcd, 0x5b, 0x7b,
    ];
    let mut raw = header.to_vec();
    for size in [1488, 61841, 23419] {
        let block = lz4_literals(&vec![b'A'; size]);
        raw.push(0xc6);
        raw.extend_from_slice(&u32::try_from(block.len()).unwrap().to_be_bytes());
        raw.extend_from_slice(&block);
    }
    assert_eq!(decompress(&raw).unwrap().len(), 1488 + 61841 + 23419);
}

#[test]
fn a_block_shorter_than_it_says_is_refused() {
    let block = lz4_literals(&[1, 2, 3]);
    let mut raw = vec![0x92, 0xc7, 1, 98, 99, 0xc6];
    raw.extend_from_slice(&u32::try_from(block.len()).unwrap().to_be_bytes());
    raw.extend_from_slice(&block);
    assert!(matches!(decompress(&raw), Err(DctError::Broken(_))));
    assert_eq!(decompress(&[]).unwrap_err(), DctError::NotAPackage);
}

#[test]
fn a_garment_takes_its_slot_letters_and_settings() {
    let data = container(&document(
        vec![garment(
            "g1",
            vec![(
                "Textures",
                Plain::Array(vec![
                    texture("t2", 1, "mp_m_freemode_01_mp_m_test^jbib_diff_012_b_uni"),
                    texture("t1", 0, "mp_m_freemode_01_mp_m_test^jbib_diff_012_a_uni.ytd"),
                ]),
            )],
        )],
        vec![("g1", RSC7.to_vec()), ("t1", vec![1]), ("t2", vec![2])],
    ));
    let package = decode(&data).unwrap();
    assert_eq!(package.version, 1);
    assert_eq!(package.skipped.decorations, 1);
    let top = &package.garments[0];
    assert_eq!(
        (top.slot, top.gender, top.skin),
        (Slot::Jbib, Gender::Male, Some(Skin::U))
    );
    assert_eq!(top.label, "jbib_012");
    assert_eq!(
        top.model,
        File {
            blob: "g1".to_owned(),
            extension: "ydd".to_owned()
        }
    );
    let letters: Vec<Option<&str>> = top
        .textures
        .iter()
        .map(|texture| texture.source_letter.as_deref())
        .collect();
    assert_eq!(letters, [Some("a"), Some("b")]);

    let item = item(top, &package.blobs, "x".to_owned(), &mut |name, bytes| {
        Some(format!("{name}:{bytes:?}"))
    })
    .unwrap();
    assert_eq!(item.asset.as_deref(), Some("g1.ydd:[82, 83, 67, 55, 0, 0, 0, 0]"));
    assert_eq!(item.textures[1].asset.as_deref(), Some("t2.ytd:[2]"));
}

#[test]
fn a_prop_carries_no_skin_and_a_female_one_is_read_as_such() {
    let data = container(&document(
        vec![garment(
            "p1",
            vec![
                ("ClothType", Plain::Int(1)),
                ("DrawableType", Plain::Int(14)),
                ("DrawableSkinType", Plain::Int(1)),
                ("TargetGender", Plain::Int(1)),
                (
                    "OriginalFileName",
                    Plain::Str("mp_f_freemode_01_p_mp_f_test^p_ears_003.ydd"),
                ),
            ],
        )],
        vec![("p1", RSC7.to_vec())],
    ));
    let prop = &decode(&data).unwrap().garments[0];
    assert_eq!(
        (prop.slot, prop.skin, prop.gender),
        (Slot::PEars, None, Gender::Female)
    );
    assert_eq!(prop.label, "p_ears_003");
}

#[test]
fn dummies_and_garments_without_a_model_are_counted_not_read() {
    let data = container(&document(
        vec![
            garment("d", vec![("IsDummy", Plain::Bool(true))]),
            garment("missing", Vec::new()),
            garment("bad", vec![("DrawableType", Plain::Int(40))]),
        ],
        vec![("bad", RSC7.to_vec())],
    ));
    let package = decode(&data).unwrap();
    assert_eq!(package.garments.len(), 0);
    assert_eq!((package.skipped.dummies, package.skipped.invalid), (1, 2));
}

#[test]
fn heels_need_their_flag_and_a_hood_hides_the_hair() {
    let data = container(&document(
        vec![
            garment(
                "shoes",
                vec![
                    ("DrawableType", Plain::Int(6)),
                    (
                        "PedComponentFlags",
                        Plain::Map(vec![
                            ("Flag5", Plain::Bool(true)),
                            ("HighHeelHeight", Plain::Int(2)),
                        ]),
                    ),
                ],
            ),
            garment(
                "flat",
                vec![("DrawableType", Plain::Int(6)), ("Position", Plain::Int(1))],
            ),
            garment(
                "mask",
                vec![
                    ("DrawableType", Plain::Int(1)),
                    ("Position", Plain::Int(2)),
                    (
                        "PedComponentOptions",
                        Plain::Map(vec![("Flags", Plain::Int(3)), ("HideHairs", Plain::Bool(true))]),
                    ),
                ],
            ),
        ],
        vec![
            ("shoes", RSC7.to_vec()),
            ("flat", RSC7.to_vec()),
            ("mask", RSC7.to_vec()),
        ],
    ));
    let garments = decode(&data).unwrap().garments;
    assert_eq!(garments[0].high_heels, Some(2.0));
    assert_eq!(garments[1].high_heels, None);
    assert_eq!(garments[2].hair_switch, Some(HairSwitch::Full));
    assert_eq!(garments[2].behaviour_flags, 3);
}

#[test]
fn names_give_their_label_and_letter() {
    assert_eq!(texture_letter("x^jbib_diff_012_a_uni"), Some("a".to_owned()));
    assert_eq!(texture_letter("x^JBIB_DIFF_012_C.ytd"), Some("c".to_owned()));
    assert_eq!(texture_letter("whatever"), None);
    assert_eq!(label_from(Some("a^jbib_012_u_1.ydd"), Slot::Jbib, 0), "jbib_012");
    assert_eq!(label_from(None, Slot::Feet, 7), "feet_007");
}

#[test]
fn a_package_that_says_it_inflates_past_any_real_one_is_refused_before_it_is_read() {
    let mut payload = vec![0xce];
    payload.extend_from_slice(&(600_u32 * 1024 * 1024).to_be_bytes());
    payload.push(0);
    let mut data = vec![0xc7, u8::try_from(payload.len()).unwrap()];
    data.push(99);
    data.extend_from_slice(&payload);

    assert_eq!(decompress(&data).unwrap_err(), DctError::Broken("declared size"));
}

#[test]
fn a_document_of_more_values_than_any_real_package_is_refused() {
    let count = MAX_VALUES + 1;
    let mut data = vec![0xdd];
    data.extend_from_slice(&u32::try_from(count).unwrap().to_be_bytes());
    data.resize(data.len() + count, 0);

    assert_eq!(
        Reader::new(&data).read(0).unwrap_err(),
        DctError::Broken("MessagePack values")
    );
}
