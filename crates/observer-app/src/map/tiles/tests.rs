use std::io::Write as _;

use image::codecs::jpeg::JpegEncoder;
use observer_store::scratch::Scratch;

use super::*;

/// A PNG written a row at a time, as large as wanted without holding it whole.
fn png(path: &Path, width: u32, height: u32, color: png::ColorType, pixel: impl Fn(u32, u32) -> Vec<u8>) {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fastest);
    let mut rows = encoder.write_header().unwrap().into_stream_writer().unwrap();
    let mut row = Vec::new();
    for y in 0..height {
        row.clear();
        for x in 0..width {
            row.extend(pixel(x, y));
        }
        rows.write_all(&row).unwrap();
    }
    rows.finish().unwrap();
}

fn decoded(path: &Path) -> image::RgbaImage {
    image::open(path).unwrap().into_rgba8()
}

fn near(actual: image::Rgba<u8>, expected: [u8; 3]) -> bool {
    actual.0[..3]
        .iter()
        .zip(expected)
        .all(|(&channel, wanted)| channel.abs_diff(wanted) <= 12)
}

#[test]
fn a_pyramid_goes_as_deep_as_the_longer_side_needs_halving_to_fit_one_tile() {
    assert_eq!(deepest(256, 256), 0);
    assert_eq!(deepest(257, 10), 1);
    assert_eq!(deepest(1001, 600), 2);
    assert_eq!(deepest(8192, 8192), 5);
    assert_eq!(deepest(100, 16_384), 6);
    assert_eq!(size_at(1001, 600, 2, 2), (1001, 600));
    assert_eq!(size_at(1001, 600, 2, 1), (501, 300));
    assert_eq!(size_at(1001, 600, 2, 0), (251, 150));
}

#[test]
fn halving_takes_the_mean_of_four_and_counts_a_last_odd_pixel_twice() {
    let above = [0, 0, 0, 100, 100, 100, 9, 9, 9];
    let below = [200, 200, 200, 100, 100, 100, 1, 1, 1];

    assert_eq!(halve(&above, &below, 3, 3), [100, 100, 100, 5, 5, 5]);
}

#[test]
fn halving_weighs_colour_by_alpha_so_that_a_transparent_pixel_lends_none() {
    let opaque_red = [255, 0, 0, 255];
    let clear_green = [0, 255, 0, 0];
    let row = [opaque_red, clear_green].concat();

    assert_eq!(halve(&row, &row, 2, 4), [255, 0, 0, 128]);
    assert_eq!(halve(&clear_green, &clear_green, 1, 4), [0, 0, 0, 0]);
}

#[test]
fn a_png_is_cut_at_every_zoom_with_narrower_tiles_at_its_edges() {
    let dir = Scratch::new();
    let image = dir.path().join("map.png");
    // Red on the left half, blue on the right.
    png(&image, 600, 300, png::ColorType::Rgb, |x, _| {
        if x < 300 { vec![255, 0, 0] } else { vec![0, 0, 255] }
    });
    let folder = dir.path().join("tiles-1a2b");

    let pyramid = cut(&image, &folder, &CancellationToken::new()).unwrap();

    assert_eq!(
        pyramid,
        Pyramid {
            width: 600,
            height: 300,
            deepest: 2,
            alpha: false
        }
    );
    assert_eq!(read(&folder), Some(pyramid));
    assert!(!folder.with_extension("partial").exists());
    let tile = |zoom, x, y| pyramid.tile(&folder, zoom, x, y).unwrap();
    for (zoom, x, y, width, height) in [
        (2, 0, 0, 256, 256),
        (2, 2, 0, 88, 256),
        (2, 2, 1, 88, 44),
        (1, 1, 0, 44, 150),
        (0, 0, 0, 150, 75),
    ] {
        let decoded = decoded(&tile(zoom, x, y));
        assert_eq!(decoded.dimensions(), (width, height), "{zoom}/{x}/{y}");
    }
    let whole = decoded(&tile(0, 0, 0));
    assert!(near(*whole.get_pixel(10, 40), [255, 0, 0]));
    assert!(near(*whole.get_pixel(140, 40), [0, 0, 255]));
    assert!(near(*decoded(&tile(2, 2, 1)).get_pixel(87, 43), [0, 0, 255]));
    assert_eq!(tile(2, 2, 1).extension().unwrap(), "jpg");
    assert_eq!(pyramid.tile(&folder, 2, 3, 0), None);
    assert_eq!(pyramid.tile(&folder, 2, 0, 2), None);
    assert_eq!(pyramid.tile(&folder, 3, 0, 0), None);
    assert_eq!(pyramid.content_type(), "image/jpeg");
}

#[test]
fn a_png_with_transparency_keeps_it_in_png_tiles() {
    let dir = Scratch::new();
    let image = dir.path().join("map.png");
    png(&image, 300, 20, png::ColorType::Rgba, |x, _| {
        if x % 2 == 0 {
            vec![255, 0, 0, 255]
        } else {
            vec![0, 255, 0, 0]
        }
    });
    let folder = dir.path().join("tiles-1a2b");

    let pyramid = cut(&image, &folder, &CancellationToken::new()).unwrap();

    assert!(pyramid.alpha);
    assert_eq!(pyramid.content_type(), "image/png");
    let whole = decoded(&pyramid.tile(&folder, 0, 0, 0).unwrap());
    assert_eq!(whole.dimensions(), (150, 10));
    assert_eq!(whole.get_pixel(7, 3).0, [255, 0, 0, 128]);
}

#[test]
fn a_grey_png_is_cut_in_colour() {
    let dir = Scratch::new();
    let image = dir.path().join("map.png");
    png(&image, 40, 30, png::ColorType::Grayscale, |_, _| vec![90]);
    let folder = dir.path().join("tiles-1a2b");

    let pyramid = cut(&image, &folder, &CancellationToken::new()).unwrap();

    assert_eq!((pyramid.deepest, pyramid.alpha), (0, false));
    let whole = decoded(&pyramid.tile(&folder, 0, 0, 0).unwrap());
    assert!(near(*whole.get_pixel(20, 15), [90, 90, 90]));
}

#[test]
fn a_jpeg_is_decoded_whole_and_cut() {
    let dir = Scratch::new();
    let image = dir.path().join("map.jpg");
    let pixels: Vec<u8> = (0..300 * 280).flat_map(|_| [30, 160, 60]).collect();
    JpegEncoder::new_with_quality(BufWriter::new(File::create(&image).unwrap()), 95)
        .write_image(&pixels, 300, 280, ExtendedColorType::Rgb8)
        .unwrap();
    let folder = dir.path().join("tiles-1a2b");

    let pyramid = cut(&image, &folder, &CancellationToken::new()).unwrap();

    assert_eq!((pyramid.width, pyramid.height, pyramid.deepest), (300, 280, 1));
    let whole = decoded(&pyramid.tile(&folder, 0, 0, 0).unwrap());
    assert_eq!(whole.dimensions(), (150, 140));
    assert!(near(*whole.get_pixel(75, 70), [30, 160, 60]));
}

#[test]
fn a_webp_is_decoded_whole_and_keeps_its_transparency() {
    let dir = Scratch::new();
    let image = dir.path().join("map.webp");
    let pixels: Vec<u8> = (0..100 * 50).flat_map(|_| [200, 40, 40, 255]).collect();
    image::codecs::webp::WebPEncoder::new_lossless(BufWriter::new(File::create(&image).unwrap()))
        .write_image(&pixels, 100, 50, ExtendedColorType::Rgba8)
        .unwrap();
    let folder = dir.path().join("tiles-1a2b");

    let pyramid = cut(&image, &folder, &CancellationToken::new()).unwrap();

    assert_eq!((pyramid.width, pyramid.height, pyramid.deepest), (100, 50, 0));
    assert!(pyramid.alpha);
    let whole = decoded(&pyramid.tile(&folder, 0, 0, 0).unwrap());
    assert_eq!(whole.get_pixel(50, 25).0, [200, 40, 40, 255]);
}

/// A JPEG header of `width` by `height`, its frame `marker` a baseline or a progressive one.
fn jpeg_header(path: &Path, marker: u8, width: u16, height: u16) {
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, marker, 0x00, 0x11, 0x08];
    jpeg.extend_from_slice(&height.to_be_bytes());
    jpeg.extend_from_slice(&width.to_be_bytes());
    jpeg.extend_from_slice(&[0; 64]);
    fs::write(path, jpeg).unwrap();
}

#[test]
fn a_jpeg_is_decoded_whole_only_within_the_budget_a_progressive_one_costing_more() {
    let dir = Scratch::new();
    let folder = dir.path().join("tiles-1a2b");
    let cut_header = |marker, side| {
        let image = dir.path().join(format!("{marker}-{side}.jpg"));
        jpeg_header(&image, marker, side, side);
        cut(&image, &folder, &CancellationToken::new())
    };

    // Within the budget: decoded, and this header has nothing after it.
    assert!(matches!(cut_header(0xC0, 6000), Err(CutError::Unreadable(_))));
    assert!(matches!(cut_header(0xC2, 6000), Err(CutError::TooLarge)));
    assert!(matches!(cut_header(0xC0, 16_000), Err(CutError::TooLarge)));
    assert!(!folder.exists());
    assert!(!folder.with_extension("partial").exists());
}

#[test]
fn a_cut_stopped_leaves_no_folder_behind() {
    let dir = Scratch::new();
    let image = dir.path().join("map.png");
    png(&image, 600, 600, png::ColorType::Rgb, |_, _| vec![1, 2, 3]);
    let folder = dir.path().join("tiles-1a2b");
    let stop = CancellationToken::new();
    stop.cancel();

    assert!(matches!(cut(&image, &folder, &stop), Err(CutError::Stopped)));
    assert!(!folder.exists());
    assert!(!folder.with_extension("partial").exists());
}

#[test]
fn what_is_not_an_image_is_not_cut() {
    let dir = Scratch::new();
    let image = dir.path().join("map.png");
    fs::write(&image, "not an image").unwrap();

    assert!(matches!(
        cut(&image, &dir.path().join("tiles-1a2b"), &CancellationToken::new()),
        Err(CutError::Unreadable(_))
    ));
}

#[test]
fn a_png_16384_pixels_wide_is_cut_in_bands_under_32_mib_whatever_its_height() {
    let dir = Scratch::new();
    let pyramid = Pyramid {
        width: 16_384,
        height: 16_384,
        deepest: deepest(16_384, 16_384),
        alpha: true,
    };

    let cascade = Cascade::new(dir.path(), pyramid).unwrap();

    let bands: usize = cascade.levels.iter().map(|level| level.band.len()).sum();
    assert_eq!(cascade.levels.len(), 7);
    assert!(bands < 32 << 20, "{bands} bytes");
}

/// Run alone, so that no other test's memory counts: `cargo test -p observer-app --lib
/// cutting_a_png_16384_pixels_wide -- --ignored --nocapture`.
#[test]
#[ignore = "a measure, which other tests running beside it would spoil"]
fn cutting_a_png_16384_pixels_wide_raises_the_peak_memory_by_little() {
    let dir = Scratch::new();
    let image = dir.path().join("map.png");
    png(&image, 16_384, 2048, png::ColorType::Rgb, |x, y| {
        [x % 251, y % 241, (x + y) % 239]
            .map(|value| u8::try_from(value).unwrap())
            .to_vec()
    });
    let before = observer_platform::own_usage().unwrap().working_set_peak.unwrap();

    let pyramid = cut(&image, &dir.path().join("tiles-1a2b"), &CancellationToken::new()).unwrap();

    let after = observer_platform::own_usage().unwrap().working_set_peak.unwrap();
    let raised = after.saturating_sub(before);
    println!(
        "peak before {before}, after {after}: raised by {} MiB",
        raised >> 20
    );
    assert_eq!(pyramid.deepest, 6);
    assert!(raised < 64 << 20, "raised by {raised} bytes");
}
