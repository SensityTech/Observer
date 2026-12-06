use super::*;
use crate::edit::placeholder;

/// The header Vestium's own test writes, as `JSON.stringify` lays it out.
const VESTIUM_HEADER: &str = r#"{"meta":{"version":1,"gender":"male","slotType":"component","slot":"jbib","skinType":"u","label":"jbib_003","sourceFileName":"mp_m_freemode_01_mp_m_c_pack^jbib_003_u.ydd","highHeels":null,"hairSwitch":null,"hairScale":null,"behaviourFlags":66048,"textures":[{"kind":"file","blob":"tex:0","sourceLetter":"a"},{"kind":"dummy","sourceLetter":"b"},{"kind":"file","blob":"tex:1","sourceLetter":"c"}],"model":"model","firstPerson":"firstPerson","physics":null,"alternations":[]},"blobs":[{"key":"model","name":"jbib_003_u.ydd","length":5},{"key":"firstPerson","name":"jbib_003_u_1.ydd","length":3},{"key":"tex:0","name":"jbib_diff_003_a_uni.ytd","length":4},{"key":"tex:1","name":"jbib_diff_003_c_uni.ytd","length":2}]}"#;

fn vestium_file() -> Vec<u8> {
    let mut data = MAGIC.to_vec();
    data.extend_from_slice(&u32::try_from(VESTIUM_HEADER.len()).unwrap().to_le_bytes());
    data.extend_from_slice(VESTIUM_HEADER.as_bytes());
    for blob in [&[1_u8, 2, 3, 4, 5][..], &[9, 9, 9], &[7, 7, 7, 7], &[8, 8]] {
        data.extend_from_slice(blob);
    }
    data
}

fn keep_by_content() -> impl FnMut(&str, &[u8]) -> Option<String> {
    |_, bytes| Some(format!("digest-{bytes:?}"))
}

#[test]
fn a_garment_vestium_wrote_comes_in_with_its_files_and_settings() {
    let data = vestium_file();
    let (header, blobs) = decode(&data).unwrap();
    let garment = item(&header, &blobs, "g".to_owned(), &mut keep_by_content()).unwrap();
    assert_eq!(garment.slot, Slot::Jbib);
    assert_eq!(garment.gender, Gender::Male);
    assert_eq!(garment.skin, Some(Skin::U));
    assert_eq!(garment.behaviour_flags, 66_048);
    assert_eq!(garment.asset.as_deref(), Some("digest-[1, 2, 3, 4, 5]"));
    assert_eq!(garment.first_person.as_deref(), Some("digest-[9, 9, 9]"));
    let kinds: Vec<(TextureKind, Option<&str>)> = garment
        .textures
        .iter()
        .map(|texture| (texture.kind, texture.source_letter.as_deref()))
        .collect();
    assert_eq!(
        kinds,
        [
            (TextureKind::File, Some("a")),
            (TextureKind::Dummy, Some("b")),
            (TextureKind::File, Some("c"))
        ]
    );
}

#[test]
fn a_garment_goes_out_and_comes_back_the_same() {
    let files: BTreeMap<&str, Vec<u8>> = [
        ("m", vec![1, 2, 3]),
        ("fp", vec![4]),
        ("alt", vec![5, 5]),
        ("ta", vec![6]),
        ("tc", vec![7, 7, 7]),
    ]
    .into_iter()
    .collect();
    let garment = Item {
        id: "g".to_owned(),
        kind: ItemKind::Drawable,
        slot: Slot::Berd,
        skin: Some(Skin::R),
        label: "berd_004".to_owned(),
        asset: Some("m".to_owned()),
        first_person: Some("fp".to_owned()),
        alternates: vec!["alt".to_owned()],
        hair_switch: Some(HairSwitch::Full),
        audio_preset: Some("gas_mask".to_owned()),
        textures: vec![
            TextureRef {
                id: "g-t0".to_owned(),
                kind: TextureKind::File,
                asset: Some("ta".to_owned()),
                source_letter: Some("a".to_owned()),
            },
            TextureRef {
                id: "g-t1".to_owned(),
                kind: TextureKind::Dummy,
                asset: None,
                source_letter: None,
            },
            TextureRef {
                id: "g-t2".to_owned(),
                kind: TextureKind::File,
                asset: Some("tc".to_owned()),
                source_letter: Some("c".to_owned()),
            },
        ],
        ..placeholder()
    };
    let data = encode(&garment, &mut |digest| Ok(files[digest].clone())).unwrap();
    let (header, blobs) = decode(&data).unwrap();
    let mut keep = |_: &str, bytes: &[u8]| {
        files
            .iter()
            .find(|(_, held)| held.as_slice() == bytes)
            .map(|(digest, _)| (*digest).to_owned())
    };
    let again = item(&header, &blobs, "g".to_owned(), &mut keep).unwrap();
    assert_eq!(again, garment);
}

#[test]
fn a_file_that_is_not_one_is_refused() {
    assert_eq!(
        decode(b"PK\x03\x04 a zip").unwrap_err(),
        VestfileError::NotAVestfile
    );
    let mut cut = vestium_file();
    cut.truncate(cut.len() - 1);
    assert_eq!(decode(&cut).unwrap_err(), VestfileError::Broken);
}

#[test]
fn an_export_is_named_as_vestium_names_it() {
    assert_eq!(
        file_name("Hoodie (red)", Gender::Female, "a1b2c3"),
        "hoodie_red_f_a1b2c3.vestfile"
    );
    assert_eq!(file_name("***", Gender::Male, "x"), "garment_m_x.vestfile");
}
