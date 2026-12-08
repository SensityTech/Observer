//! The owner's image cut once into a pyramid of tiles kept beside it, so that the panel loads only
//! the tiles it shows. Zoom 0 is the whole image in one tile; each zoom after it doubles, up to the
//! image at its own size. A PNG is read a row at a time and each zoom holds one band of rows, so
//! its height costs nothing and its width only those bands; a JPEG, a WebP or an interlaced PNG is
//! decoded whole, and only within a budget.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read as _};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageFormat, ImageReader, Limits};
use observer_domain::map::TILE_SIDE;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::image::{ImageKind, image_size, jpeg_is_progressive};

const TILE: u32 = TILE_SIDE;
/// What an image decoded whole may take, the decoder's own buffers counted.
pub(super) const WHOLE_BUDGET: u64 = 256 << 20;
const JPEG_QUALITY: u8 = 85;
/// Written last in a finished pyramid's folder: a folder without it is no pyramid.
const MANIFEST: &str = "pyramid.json";

/// A finished pyramid, as its manifest records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Pyramid {
    pub width: u32,
    pub height: u32,
    pub deepest: u8,
    /// Tiles with transparency are PNG, the others JPEG.
    pub alpha: bool,
}

impl Pyramid {
    pub(super) fn content_type(self) -> &'static str {
        if self.alpha { "image/png" } else { "image/jpeg" }
    }

    fn extension(self) -> &'static str {
        if self.alpha { "png" } else { "jpg" }
    }

    /// The file of a tile, or `None` for a tile past the image's edges.
    pub(super) fn tile(self, folder: &Path, zoom: u8, x: u32, y: u32) -> Option<PathBuf> {
        if zoom > self.deepest {
            return None;
        }
        let (width, height) = size_at(self.width, self.height, self.deepest, zoom);
        if x >= width.div_ceil(TILE) || y >= height.div_ceil(TILE) {
            return None;
        }
        Some(tile_path(folder, zoom, x, y, self.extension()))
    }
}

fn tile_path(folder: &Path, zoom: u8, x: u32, y: u32, extension: &str) -> PathBuf {
    folder.join(zoom.to_string()).join(format!("{x}_{y}.{extension}"))
}

/// The zoom at which an image this size is at its own size: zoom 0 fits one tile.
pub(super) fn deepest(width: u32, height: u32) -> u8 {
    let mut side = width.max(height);
    let mut zoom = 0;
    while side > TILE {
        side = side.div_ceil(2);
        zoom += 1;
    }
    zoom
}

/// The size of the image at `zoom`: each zoom halves the one after it, rounded up.
pub(super) fn size_at(width: u32, height: u32, deepest: u8, zoom: u8) -> (u32, u32) {
    (0..deepest.saturating_sub(zoom)).fold((width, height), |(width, height), _| {
        (width.div_ceil(2), height.div_ceil(2))
    })
}

#[derive(Debug, thiserror::Error)]
pub(super) enum CutError {
    #[error("the image is too large to decode whole")]
    TooLarge,
    #[error("the cut was stopped")]
    Stopped,
    #[error("the image could not be read: {0}")]
    Unreadable(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<png::DecodingError> for CutError {
    fn from(error: png::DecodingError) -> Self {
        match error {
            png::DecodingError::IoError(error) => Self::Io(error),
            other => Self::Unreadable(other.to_string()),
        }
    }
}

impl From<image::ImageError> for CutError {
    fn from(error: image::ImageError) -> Self {
        match error {
            image::ImageError::IoError(error) => Self::Io(error),
            image::ImageError::Limits(_) => Self::TooLarge,
            other => Self::Unreadable(other.to_string()),
        }
    }
}

/// The pyramid already cut into `folder`, if its manifest is there.
pub(super) fn read(folder: &Path) -> Option<Pyramid> {
    serde_json::from_slice(&fs::read(folder.join(MANIFEST)).ok()?).ok()
}

/// Cuts `image` into `folder`, by way of a `.partial` folder beside it that is gone whatever the
/// outcome. `stop` is looked at each row.
pub(super) fn cut(image: &Path, folder: &Path, stop: &CancellationToken) -> Result<Pyramid, CutError> {
    let partial = folder.with_extension("partial");
    let _ = fs::remove_dir_all(&partial);
    let cut = cut_into(image, &partial, stop).and_then(|pyramid| {
        let _ = fs::remove_dir_all(folder);
        fs::rename(&partial, folder)?;
        Ok(pyramid)
    });
    if cut.is_err() {
        let _ = fs::remove_dir_all(&partial);
    }
    cut
}

fn cut_into(image: &Path, folder: &Path, stop: &CancellationToken) -> Result<Pyramid, CutError> {
    let mut source = Source::open(image)?;
    let pyramid = Pyramid {
        width: source.width,
        height: source.height,
        deepest: deepest(source.width, source.height),
        alpha: source.channels % 2 == 0,
    };
    let mut cascade = Cascade::new(folder, pyramid)?;
    let channels = source.channels;
    let mut row = Vec::new();
    while let Some(read) = source.next_row()? {
        if stop.is_cancelled() {
            return Err(CutError::Stopped);
        }
        widen(read, channels, &mut row);
        cascade.push(&row)?;
    }
    if !cascade.finished() {
        return Err(CutError::Unreadable("the image ended early".to_owned()));
    }
    fs::write(
        folder.join(MANIFEST),
        serde_json::to_vec(&pyramid).map_err(|error| CutError::Unreadable(error.to_string()))?,
    )?;
    Ok(pyramid)
}

/// A row of grey, grey and alpha, RGB or RGBA as RGB, or RGBA where there is alpha.
fn widen(row: &[u8], channels: usize, out: &mut Vec<u8>) {
    out.clear();
    match channels {
        1 => out.extend(row.iter().flat_map(|&grey| [grey, grey, grey])),
        2 => out.extend(
            row.as_chunks::<2>()
                .0
                .iter()
                .flat_map(|&[grey, alpha]| [grey, grey, grey, alpha]),
        ),
        _ => out.extend_from_slice(row),
    }
}

/// Where the rows come from: a PNG read as it goes, or an image decoded whole.
struct Source {
    width: u32,
    height: u32,
    /// 1 to 4: grey, grey and alpha, RGB, RGBA.
    channels: usize,
    rows: Rows,
}

enum Rows {
    Streamed(Box<png::Reader<BufReader<File>>>),
    Whole { pixels: Vec<u8>, next: usize },
}

impl Source {
    fn open(path: &Path) -> Result<Self, CutError> {
        let mut head = Vec::with_capacity(64 * 1024);
        File::open(path)?.take(64 * 1024).read_to_end(&mut head)?;
        let (kind, width, height) =
            image_size(&head).ok_or_else(|| CutError::Unreadable("not an image".to_owned()))?;
        let pixels = u64::from(width) * u64::from(height);
        match kind {
            ImageKind::Png => Self::png(path, pixels),
            // The decoded pixels, and a progressive JPEG's coefficients beside them.
            ImageKind::Jpeg if jpeg_is_progressive(&head) => Self::whole(path, ImageFormat::Jpeg, pixels * 9),
            ImageKind::Jpeg => Self::whole(path, ImageFormat::Jpeg, pixels * 3),
            // The decoded pixels, and the decoder's own planes beside them.
            ImageKind::Webp => Self::whole(path, ImageFormat::WebP, pixels * 8),
        }
    }

    fn png(path: &Path, pixels: u64) -> Result<Self, CutError> {
        let mut decoder = png::Decoder::new(BufReader::new(File::open(path)?));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info()?;
        let channels = reader.output_color_type().0.samples();
        let (width, height, interlaced) = {
            let info = reader.info();
            (info.width, info.height, info.interlaced)
        };
        if !interlaced {
            return Ok(Self {
                width,
                height,
                channels,
                rows: Rows::Streamed(Box::new(reader)),
            });
        }
        // Interlaced rows come in seven passes over the whole image.
        if pixels * 4 > WHOLE_BUDGET {
            return Err(CutError::TooLarge);
        }
        let mut pixels = vec![0; reader.output_buffer_size().ok_or(CutError::TooLarge)?];
        reader.next_frame(&mut pixels)?;
        Ok(Self {
            width,
            height,
            channels,
            rows: Rows::Whole { pixels, next: 0 },
        })
    }

    fn whole(path: &Path, format: ImageFormat, cost: u64) -> Result<Self, CutError> {
        if cost > WHOLE_BUDGET {
            return Err(CutError::TooLarge);
        }
        let mut reader = ImageReader::with_format(BufReader::new(File::open(path)?), format);
        let mut limits = Limits::default();
        limits.max_alloc = Some(WHOLE_BUDGET);
        reader.limits(limits);
        let decoded = reader.decode()?;
        let (width, height) = (decoded.width(), decoded.height());
        let (pixels, channels) = match decoded {
            DynamicImage::ImageLuma8(pixels) => (pixels.into_raw(), 1),
            DynamicImage::ImageLumaA8(pixels) => (pixels.into_raw(), 2),
            DynamicImage::ImageRgb8(pixels) => (pixels.into_raw(), 3),
            DynamicImage::ImageRgba8(pixels) => (pixels.into_raw(), 4),
            other if other.color().has_alpha() => (other.into_rgba8().into_raw(), 4),
            other => (other.into_rgb8().into_raw(), 3),
        };
        Ok(Self {
            width,
            height,
            channels,
            rows: Rows::Whole { pixels, next: 0 },
        })
    }

    fn next_row(&mut self) -> Result<Option<&[u8]>, CutError> {
        let stride = self.width as usize * self.channels;
        match &mut self.rows {
            Rows::Streamed(reader) => Ok(reader.next_row()?.map(|row| row.data())),
            Rows::Whole { pixels, next } => {
                let row = pixels.get(*next..*next + stride);
                *next += stride;
                Ok(row)
            }
        }
    }
}

/// One zoom of the pyramid as rows reach it: the band of rows its next tiles are cut from, and the
/// row waiting for its pair to make a row of the zoom under it.
struct Level {
    zoom: u8,
    width: u32,
    height: u32,
    band: Vec<u8>,
    filled: u32,
    received: u32,
    pending: Option<Vec<u8>>,
}

struct Cascade<'a> {
    folder: &'a Path,
    pyramid: Pyramid,
    channels: usize,
    /// The deepest zoom first.
    levels: Vec<Level>,
    tile: Vec<u8>,
}

impl<'a> Cascade<'a> {
    fn new(folder: &'a Path, pyramid: Pyramid) -> Result<Self, CutError> {
        let channels = if pyramid.alpha { 4 } else { 3 };
        let mut levels = Vec::new();
        for zoom in (0..=pyramid.deepest).rev() {
            fs::create_dir_all(folder.join(zoom.to_string()))?;
            let (width, height) = size_at(pyramid.width, pyramid.height, pyramid.deepest, zoom);
            levels.push(Level {
                zoom,
                width,
                height,
                band: vec![0; TILE as usize * width as usize * channels],
                filled: 0,
                received: 0,
                pending: None,
            });
        }
        Ok(Self {
            folder,
            pyramid,
            channels,
            levels,
            tile: Vec::with_capacity(TILE as usize * TILE as usize * channels),
        })
    }

    fn finished(&self) -> bool {
        self.levels.iter().all(|level| level.received == level.height)
    }

    /// A row of the image at its own size, and the rows it makes at each zoom under it.
    fn push(&mut self, row: &[u8]) -> Result<(), CutError> {
        let mut carried = self.take(0, row)?;
        let mut index = 1;
        while let Some(row) = carried {
            carried = self.take(index, &row)?;
            index += 1;
        }
        Ok(())
    }

    /// Puts a row in its zoom's band, writes the band's tiles once it is full or the zoom's last,
    /// and gives the row it makes with the one before it for the zoom under it.
    fn take(&mut self, index: usize, row: &[u8]) -> Result<Option<Vec<u8>>, CutError> {
        let channels = self.channels;
        let Some(level) = self.levels.get_mut(index) else {
            return Ok(None);
        };
        let stride = level.width as usize * channels;
        if row.len() != stride || level.received == level.height {
            return Err(CutError::Unreadable("a row of the wrong size".to_owned()));
        }
        let at = level.filled as usize * stride;
        level.band[at..at + stride].copy_from_slice(row);
        level.filled += 1;
        level.received += 1;
        let last = level.received == level.height;
        if level.filled == TILE || last {
            let (zoom, width, rows) = (level.zoom, level.width, level.filled);
            let y = (level.received - 1) / TILE;
            level.filled = 0;
            let band = std::mem::take(&mut self.levels[index].band);
            let written = self.write_band(zoom, y, &band, width, rows);
            self.levels[index].band = band;
            written?;
        }
        let level = &mut self.levels[index];
        if level.zoom == 0 {
            return Ok(None);
        }
        Ok(match level.pending.take() {
            Some(above) => Some(halve(&above, row, level.width, channels)),
            None if last => Some(halve(row, row, level.width, channels)),
            None => {
                level.pending = Some(row.to_vec());
                None
            }
        })
    }

    fn write_band(&mut self, zoom: u8, y: u32, band: &[u8], width: u32, rows: u32) -> Result<(), CutError> {
        let channels = self.channels;
        let stride = width as usize * channels;
        for x in 0..width.div_ceil(TILE) {
            let left = (x * TILE) as usize * channels;
            let across = TILE.min(width - x * TILE);
            let span = across as usize * channels;
            self.tile.clear();
            for row in 0..rows as usize {
                let start = row * stride + left;
                self.tile.extend_from_slice(&band[start..start + span]);
            }
            let path = tile_path(self.folder, zoom, x, y, self.pyramid.extension());
            let mut out = BufWriter::new(File::create(path)?);
            if self.pyramid.alpha {
                PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive)
                    .write_image(&self.tile, across, rows, ExtendedColorType::Rgba8)?;
            } else {
                JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY).write_image(
                    &self.tile,
                    across,
                    rows,
                    ExtendedColorType::Rgb8,
                )?;
            }
        }
        Ok(())
    }
}

/// Two rows of a zoom as one row of the zoom under it, each pixel the mean of the four it covers,
/// colour weighted by alpha so that a transparent pixel lends no colour. A last odd pixel counts twice.
#[expect(clippy::cast_possible_truncation, reason = "a mean of bytes is a byte")]
fn halve(above: &[u8], below: &[u8], width: u32, channels: usize) -> Vec<u8> {
    let width = width as usize;
    let mut out = Vec::with_capacity(width.div_ceil(2) * channels);
    for x in (0..width).step_by(2) {
        let right = (x + 1).min(width - 1);
        let pixels = [
            &above[x * channels..][..channels],
            &above[right * channels..][..channels],
            &below[x * channels..][..channels],
            &below[right * channels..][..channels],
        ];
        if channels == 3 {
            for channel in 0..3 {
                let sum: u32 = pixels.iter().map(|pixel| u32::from(pixel[channel])).sum();
                out.push(((sum + 2) / 4) as u8);
            }
            continue;
        }
        let alpha: u32 = pixels.iter().map(|pixel| u32::from(pixel[3])).sum();
        for channel in 0..3 {
            let weighted: u32 = pixels
                .iter()
                .map(|pixel| u32::from(pixel[channel]) * u32::from(pixel[3]))
                .sum();
            out.push((weighted + alpha / 2).checked_div(alpha).unwrap_or(0) as u8);
        }
        out.push(((alpha + 2) / 4) as u8);
    }
    out
}

#[cfg(test)]
mod tests;
