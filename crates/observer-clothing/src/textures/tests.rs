use or_io::codec::texture::encode_png;
use or_io::gta5::texture_listing::Listing;

use super::*;

fn png(width: u32, height: u32, alpha: u8) -> Vec<u8> {
    let data = (0..width * height)
        .flat_map(|index| [u8::try_from(index % 251).unwrap(), 64, 128, alpha])
        .collect();
    encode_png(&RgbaImage {
        width,
        height,
        data,
        is_srgb: true,
    })
    .unwrap()
}

fn read(ytd: &[u8]) -> Vec<TextureFacts> {
    let listing = Listing::from_bytes(ytd).unwrap();
    listing
        .textures()
        .into_iter()
        .map(|texture| TextureFacts {
            name: texture.name.to_owned(),
            width: u32::from(texture.width),
            height: u32::from(texture.height),
            mips: u32::from(texture.mip_count),
            format: format!("{:?}", texture.pixels.pixel_format()),
        })
        .collect()
}

#[test]
fn an_image_becomes_a_one_texture_dictionary_named_as_asked() {
    let ytd = image_to_ytd("hoodie.png", &png(64, 32, 255), "jbib_diff_000_a_uni").unwrap();
    assert_eq!(
        read(&ytd),
        [TextureFacts {
            name: "jbib_diff_000_a_uni".to_owned(),
            width: 64,
            height: 32,
            mips: 4,
            format: "DXT1".to_owned(),
        }]
    );
    let translucent = image_to_ytd("veil.png", &png(32, 32, 128), "veil").unwrap();
    assert_eq!(read(&translucent)[0].format, "DXT5");
}

#[test]
fn a_file_that_is_not_an_image_is_refused() {
    assert!(matches!(
        image_to_ytd("notes.txt", b"hello", "x"),
        Err(TextureError::NotAnImage(_))
    ));
    assert!(is_image("A.PNG") && is_image("b.dds") && !is_image("c.ytd"));
}

#[test]
fn a_dictionary_is_optimised_as_vestium_optimises_it() {
    let ytd = image_to_ytd("t.png", &png(64, 32, 255), "t").unwrap();
    let options = TextureOptimise {
        compression: TextureCompression::Bc3,
        mipmaps: false,
        power_of_two: true,
        max_size: None,
        halve: true,
    };
    let (smaller, made) = optimise_ytd(&ytd, &options).unwrap();
    let expected = TextureFacts {
        name: "t".to_owned(),
        width: 32,
        height: 16,
        mips: 1,
        format: "DXT5".to_owned(),
    };
    assert_eq!(made, std::slice::from_ref(&expected));
    assert_eq!(read(&smaller), [expected]);
}

#[test]
fn sides_are_capped_rounded_and_kept_to_whole_blocks() {
    let options = TextureOptimise::default();
    assert_eq!(target_side(1000, &options), 1024);
    assert_eq!(target_side(700, &options), 512);
    assert_eq!(target_side(3, &options), 4);
    let capped = TextureOptimise {
        max_size: Some(512),
        ..options
    };
    assert_eq!(target_side(2048, &capped), 512);
    let free = TextureOptimise {
        power_of_two: false,
        ..options
    };
    assert_eq!(target_side(203, &free), 200);
    assert_eq!(mip_levels(2048, 1024), 9);
}

#[test]
fn what_is_not_a_dictionary_is_refused() {
    assert!(optimise_ytd(b"not a ytd", &TextureOptimise::default()).is_err());
}
