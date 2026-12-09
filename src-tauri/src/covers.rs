use crate::Result;
use crate::Text;
use image::{DynamicImage, GenericImageView, ImageEncoder, Rgba, RgbaImage, imageops::FilterType};
use std::io::Cursor;

pub const WIDTH: u32 = 600;
pub const HEIGHT: u32 = 900;
pub fn max_png() -> usize {
    crate::settings::current().max_cover_kb as usize * 1024
}
const MIN_BYTES: usize = 6 * 1024;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Shape {
    Portrait,
    Landscape,
}

pub fn inspect(bytes: &[u8]) -> Result<(DynamicImage, Shape)> {
    if bytes.len() < MIN_BYTES {
        return Err(format!("image is only {} bytes, which is a placeholder", bytes.len()).into());
    }
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("image is larger than 16 MB".into());
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().text()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    let image = reader.decode().map_err(|error| format!("image could not be read: {error}"))?;
    let (width, height) = image.dimensions();
    if width < 120 || height < 120 {
        return Err(format!("image is only {width}x{height}").into());
    }
    let ratio = f64::from(height) / f64::from(width);
    let shape = if (1.3..=1.7).contains(&ratio) {
        Shape::Portrait
    } else if (0.4..=0.65).contains(&ratio) {
        Shape::Landscape
    } else {
        return Err(format!("image is {width}x{height}, not a cover shape").into());
    };
    if uniform(&image) {
        return Err("image is a single flat colour".into());
    }
    Ok((image, shape))
}

fn uniform(image: &DynamicImage) -> bool {
    let sample = image.resize_exact(48, 72, FilterType::Triangle).to_luma8();
    let values: Vec<f64> = sample.pixels().map(|pixel| f64::from(pixel[0])).collect();
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let deviation = (values.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt();
    let mut buckets = std::collections::BTreeSet::new();
    for pixel in image.resize_exact(48, 72, FilterType::Nearest).to_rgb8().pixels() {
        buckets.insert((pixel[0] >> 4, pixel[1] >> 4, pixel[2] >> 4));
    }
    deviation < 8.0 || buckets.len() < 6
}

pub fn portrait(image: &DynamicImage, shape: Shape) -> DynamicImage {
    match shape {
        Shape::Portrait => image.resize_to_fill(WIDTH, HEIGHT, FilterType::Lanczos3),
        Shape::Landscape => {
            let mut back = image.resize_to_fill(WIDTH / 8, HEIGHT / 8, FilterType::Triangle).blur(2.0).resize_exact(WIDTH, HEIGHT, FilterType::Triangle).to_rgba8();
            for pixel in back.pixels_mut() {
                for channel in 0..3 {
                    pixel[channel] = (u16::from(pixel[channel]) * 2 / 5) as u8;
                }
            }
            let front = image.resize(WIDTH, HEIGHT, FilterType::Lanczos3);
            let top = (HEIGHT - front.height()) / 2;
            image::imageops::overlay(&mut back, &front.to_rgba8(), 0, i64::from(top));
            DynamicImage::ImageRgba8(back)
        }
    }
}

pub fn png(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut current = image.to_rgb8();
    loop {
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new_with_quality(&mut bytes, image::codecs::png::CompressionType::Best, image::codecs::png::FilterType::Adaptive)
            .write_image(&current, current.width(), current.height(), image::ExtendedColorType::Rgb8)
            .text()?;
        if bytes.len() <= max_png() || current.width() <= 300 {
            return Ok(bytes);
        }
        current = image::imageops::resize(&current, current.width() * 4 / 5, current.height() * 4 / 5, FilterType::Lanczos3);
    }
}

pub fn check_png(bytes: &[u8]) -> Result<()> {
    let (_, shape) = inspect(bytes)?;
    if shape != Shape::Portrait {
        return Err("cover is not portrait".into());
    }
    Ok(())
}

pub struct Chosen {
    pub png: Vec<u8>,
    pub source: String,
    pub rejected: Vec<String>,
}

pub type Source<'a> = (String, Box<dyn FnOnce() -> Result<Vec<u8>> + 'a>);

pub fn choose(sources: Vec<Source<'_>>, title: &str) -> Result<Chosen> {
    let mut rejected = Vec::new();
    for (name, fetch) in sources {
        match fetch().and_then(|bytes| inspect(&bytes)) {
            Ok((image, shape)) => return Ok(Chosen { png: png(&portrait(&image, shape))?, source: name, rejected }),
            Err(error) => rejected.push(format!("{name}: {error}")),
        }
    }
    Ok(Chosen { png: png(&title_card(title))?, source: "generated title card".into(), rejected })
}

const GLYPHS: &[(char, [u8; 7])] = &[
    ('A', [14, 17, 17, 31, 17, 17, 17]),
    ('B', [30, 17, 17, 30, 17, 17, 30]),
    ('C', [14, 17, 16, 16, 16, 17, 14]),
    ('D', [30, 17, 17, 17, 17, 17, 30]),
    ('E', [31, 16, 16, 30, 16, 16, 31]),
    ('F', [31, 16, 16, 30, 16, 16, 16]),
    ('G', [14, 17, 16, 23, 17, 17, 15]),
    ('H', [17, 17, 17, 31, 17, 17, 17]),
    ('I', [14, 4, 4, 4, 4, 4, 14]),
    ('J', [7, 2, 2, 2, 2, 18, 12]),
    ('K', [17, 18, 20, 24, 20, 18, 17]),
    ('L', [16, 16, 16, 16, 16, 16, 31]),
    ('M', [17, 27, 21, 21, 17, 17, 17]),
    ('N', [17, 17, 25, 21, 19, 17, 17]),
    ('O', [14, 17, 17, 17, 17, 17, 14]),
    ('P', [30, 17, 17, 30, 16, 16, 16]),
    ('Q', [14, 17, 17, 17, 21, 18, 13]),
    ('R', [30, 17, 17, 30, 20, 18, 17]),
    ('S', [15, 16, 16, 14, 1, 1, 30]),
    ('T', [31, 4, 4, 4, 4, 4, 4]),
    ('U', [17, 17, 17, 17, 17, 17, 14]),
    ('V', [17, 17, 17, 17, 17, 10, 4]),
    ('W', [17, 17, 17, 21, 21, 21, 10]),
    ('X', [17, 17, 10, 4, 10, 17, 17]),
    ('Y', [17, 17, 10, 4, 4, 4, 4]),
    ('Z', [31, 1, 2, 4, 8, 16, 31]),
    ('0', [14, 17, 19, 21, 25, 17, 14]),
    ('1', [4, 12, 4, 4, 4, 4, 14]),
    ('2', [14, 17, 1, 2, 4, 8, 31]),
    ('3', [30, 1, 1, 14, 1, 1, 30]),
    ('4', [2, 6, 10, 18, 31, 2, 2]),
    ('5', [31, 16, 30, 1, 1, 17, 14]),
    ('6', [6, 8, 16, 30, 17, 17, 14]),
    ('7', [31, 1, 2, 4, 8, 8, 8]),
    ('8', [14, 17, 17, 14, 17, 17, 14]),
    ('9', [14, 17, 17, 15, 1, 2, 12]),
    (':', [0, 4, 4, 0, 4, 4, 0]),
    ('-', [0, 0, 0, 14, 0, 0, 0]),
    ('.', [0, 0, 0, 0, 0, 12, 12]),
    ('\'', [4, 4, 8, 0, 0, 0, 0]),
    ('&', [12, 18, 20, 8, 21, 18, 13]),
    ('!', [4, 4, 4, 4, 4, 0, 4]),
];

pub fn title_card(title: &str) -> DynamicImage {
    let mut card = RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let t = f64::from(y) / f64::from(HEIGHT);
        let mut hash = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
        hash ^= hash >> 15;
        hash = hash.wrapping_mul(0x2C1B_3C6D);
        let grain = f64::from((hash >> 24) & 7) - 3.5;
        let mix = |top: f64, bottom: f64| (top + (bottom - top) * t + grain).clamp(0.0, 255.0) as u8;
        Rgba([mix(42.0, 14.0), mix(78.0, 20.0), mix(120.0, 27.0), 255])
    });
    let words: Vec<String> = title
        .to_uppercase()
        .split_whitespace()
        .map(|word| word.chars().filter(|c| *c == ' ' || GLYPHS.iter().any(|(glyph, _)| glyph == c)).collect::<String>())
        .filter(|word| !word.is_empty())
        .collect();
    let scale = 8u32;
    let advance = 6 * scale;
    let per_line = ((WIDTH - 2 * 40) / advance) as usize;
    let mut lines: Vec<String> = Vec::new();
    for word in words {
        let word: String = word.chars().take(per_line).collect();
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= per_line => {
                line.push(' ');
                line.push_str(&word);
            }
            _ => lines.push(word),
        }
    }
    lines.truncate(6);
    let line_height = 10 * scale;
    let block = lines.len() as u32 * line_height;
    for (row, line) in lines.iter().enumerate() {
        let width = line.chars().count() as u32 * advance;
        let left = (WIDTH.saturating_sub(width)) / 2;
        let top = (HEIGHT.saturating_sub(block)) / 2 + row as u32 * line_height;
        for (index, c) in line.chars().enumerate() {
            let Some((_, rows)) = GLYPHS.iter().find(|(glyph, _)| *glyph == c) else { continue };
            for (gy, bits) in rows.iter().enumerate() {
                for gx in 0..5u32 {
                    if bits & (16 >> gx) == 0 {
                        continue;
                    }
                    for dy in 0..scale {
                        for dx in 0..scale {
                            card.put_pixel(left + index as u32 * advance + gx * scale + dx, top + gy as u32 * scale + dy, Rgba([220, 222, 223, 255]));
                        }
                    }
                }
            }
        }
    }
    for x in 40..WIDTH - 40 {
        for y in HEIGHT - 120..HEIGHT - 116 {
            card.put_pixel(x, y, Rgba([26, 159, 255, 255]));
        }
    }
    DynamicImage::ImageRgba8(card)
}

const CDN: &str = "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps";

pub fn steam_sources<'a>(steam: Option<&'a crate::steam::Steam>, catalog: &'a crate::catalog::Catalog, id: u32) -> Vec<Source<'a>> {
    let mut sources: Vec<Source<'a>> = Vec::new();
    let mut local: Vec<Source<'a>> = Vec::new();
    if let Some(steam) = steam {
        for name in ["library_600x900_2x.jpg", "library_600x900.jpg", "library_capsule.jpg"] {
            local.push((
                format!("Steam cache {name}"),
                Box::new(move || {
                    let file = steam.library_asset(id, &[name]).ok_or("not cached")?;
                    std::fs::read(file).text()
                }),
            ));
        }
    }
    if crate::settings::current().local_cache_first {
        sources.append(&mut local);
    }
    for name in ["library_600x900_2x.jpg", "library_600x900.jpg"] {
        sources.push((format!("Steam CDN {name}"), Box::new(move || catalog.download(&format!("{CDN}/{id}/{name}")))));
    }
    sources.append(&mut local);
    sources.push(("Steam store capsule".into(), Box::new(move || catalog.store_capsule(id))));
    for name in ["library_capsule.jpg", "header.jpg"] {
        sources.push((format!("Steam CDN {name}"), Box::new(move || catalog.download(&format!("{CDN}/{id}/{name}")))));
    }
    if crate::settings::current().sgdb_in_fallback
        && let Some(client) = catalog.sgdb()
    {
        sources.push((
            "SteamGridDB".into(),
            Box::new(move || {
                let (game, _) = client.game(Some(id), "")?;
                let filters = crate::sgdb::Filters { animation: "static".into(), ..crate::sgdb::Filters::from_settings() };
                let best = client.assets(game, crate::artwork::Kind::Capsule, &filters)?.into_iter().next().ok_or("SteamGridDB has no capsule.")?;
                catalog.download(&best.url)
            }),
        ));
    }
    sources
}

pub fn steam_cover(steam: Option<&crate::steam::Steam>, catalog: &crate::catalog::Catalog, id: u32, title: &str) -> Result<Chosen> {
    choose(steam_sources(steam, catalog, id), title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;

    fn encode(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    fn art(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_fn(width, height, |x, y| Rgba([(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x ^ y) % 256) as u8, 255]));
        encode(&DynamicImage::ImageRgba8(image), ImageFormat::Png)
    }

    fn flat(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_pixel(width, height, Rgba([75, 75, 75, 255]));
        encode(&DynamicImage::ImageRgba8(image), ImageFormat::Jpeg)
    }

    #[test]
    fn rejects_placeholders_and_wrong_shapes() {
        assert!(inspect(&flat(600, 900)).is_err());
        assert!(inspect(&flat(60, 90)).unwrap_err().contains("placeholder"));
        let big_flat = encode(&DynamicImage::ImageRgba8(RgbaImage::from_fn(600, 900, |x, _| Rgba([75 + (x % 2) as u8, 75, 75, 255]))), ImageFormat::Png);
        assert!(big_flat.len() >= MIN_BYTES || inspect(&big_flat).is_err());
        assert!(inspect(&big_flat).is_err());
        assert!(inspect(&art(900, 900)).unwrap_err().contains("not a cover shape"));
        assert!(inspect(b"not an image at all but long enough to pass the byte check".repeat(200).as_slice()).is_err());
        assert_eq!(inspect(&art(300, 450)).unwrap().1, Shape::Portrait);
        assert_eq!(inspect(&art(460, 215)).unwrap().1, Shape::Landscape);
    }

    #[test]
    fn chain_skips_bad_sources_and_upscales() {
        let sources: Vec<Source> = vec![
            ("local".into(), Box::new(|| Err("missing".into()))),
            ("cdn 2x".into(), Box::new(|| Ok(flat(600, 900)))),
            ("capsule".into(), Box::new(|| Ok(art(300, 450)))),
            ("never".into(), Box::new(|| panic!("should stop at the first good source"))),
        ];
        let chosen = choose(sources, "Game").unwrap();
        assert_eq!(chosen.source, "capsule");
        assert_eq!(chosen.rejected.len(), 2);
        let image = image::load_from_memory(&chosen.png).unwrap();
        assert_eq!(image.dimensions(), (WIDTH, HEIGHT));
        assert!(chosen.png.len() <= max_png());
        assert!(check_png(&chosen.png).is_ok());
    }

    #[test]
    fn headers_are_letterboxed_and_nothing_falls_back_to_a_title_card() {
        let header = choose(vec![("header".into(), Box::new(|| Ok(art(460, 215))))], "Game").unwrap();
        assert_eq!(image::load_from_memory(&header.png).unwrap().dimensions(), (WIDTH, HEIGHT));
        let card = choose(vec![("cdn".into(), Box::new(|| Ok(flat(600, 900))))], "Battlefield™ 6").unwrap();
        assert_eq!(card.source, "generated title card");
        check_png(&card.png).unwrap();
    }

    #[test]
    fn large_covers_are_kept_under_the_size_cap() {
        let noise = RgbaImage::from_fn(600, 900, |x, y| {
            let v = x.wrapping_mul(2_654_435_761).wrapping_add(y.wrapping_mul(40_503));
            Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
        });
        let bytes = png(&DynamicImage::ImageRgba8(noise)).unwrap();
        assert!(bytes.len() <= max_png());
    }
}
