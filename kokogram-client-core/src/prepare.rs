//! Turns a picture file into what goes on the wire. The file is decoded and drawn again, so what the camera
//! wrote into it (location, device, time) is dropped, and it is made small enough for the server's envelope cap.
use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Limits};

use crate::e2e::Image;

/// What other clients show as the text of a picture sent without a caption.
pub const IMAGE_TEXT: &str = "[image]";

/// The longest side of a sent picture, and the most bytes it may take. The envelope cap leaves a little under
/// 950 KB for the picture once it is base64ed twice, so 800 KB keeps room for the text.
const SIDE: u32 = 1280;
const MAX_BYTES: usize = 800_000;
/// A profile picture is a square this wide, in at most this many bytes.
const AVATAR_SIDE: u32 = 128;
const AVATAR_MAX_BYTES: usize = 40_000;
/// A picture this large in pixels is refused before it is decoded.
const MAX_PIXELS_SIDE: u32 = 16_384;

fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_PIXELS_SIDE);
    limits.max_image_height = Some(MAX_PIXELS_SIDE);
    limits.max_alloc = Some(512 * 1024 * 1024);
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| "That file is not a picture.".to_string())?;
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| "That picture format is not supported.".to_string())?;
    let orientation = decoder.orientation().map_err(|_| "That picture cannot be read.".to_string())?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| "That picture cannot be read.".to_string())?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn jpeg(img: &DynamicImage, quality: u8) -> Option<Vec<u8>> {
    // JPEG has no alpha: draw a transparent picture on white first.
    let rgb = if img.color().has_alpha() {
        let mut base = image::RgbaImage::from_pixel(img.width(), img.height(), image::Rgba([255, 255, 255, 255]));
        image::imageops::overlay(&mut base, &img.to_rgba8(), 0, 0);
        DynamicImage::ImageRgba8(base).to_rgb8()
    } else {
        img.to_rgb8()
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

fn png(img: &DynamicImage) -> Option<Vec<u8>> {
    let rgba = img.to_rgba8();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out).write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8).ok()?;
    Some(out)
}

/// The smallest encoding of `img` that fits `max`: PNG when it has transparency and fits, else JPEG with the quality lowered until it does.
fn encode(img: &DynamicImage, max: usize) -> Option<(&'static str, Vec<u8>)> {
    if img.color().has_alpha() {
        if let Some(p) = png(img).filter(|p| p.len() <= max) {
            return Some(("image/png", p));
        }
    }
    [85u8, 72, 60, 48, 36].into_iter().filter_map(|q| jpeg(img, q)).find(|j| j.len() <= max).map(|j| ("image/jpeg", j))
}

fn wire(img: &DynamicImage, max: usize) -> Result<Image, String> {
    use base64::Engine as _;
    let (mime, bytes) = encode(img, max).ok_or_else(|| "That picture is too detailed to send. Try a smaller one.".to_string())?;
    Ok(Image { mime: mime.into(), data: base64::engine::general_purpose::STANDARD.encode(bytes), w: img.width(), h: img.height() })
}

/// A picture to send with a message: at most 1280 pixels on a side and 800 KB.
pub fn picture(bytes: &[u8]) -> Result<Image, String> {
    let img = decode(bytes)?;
    let img = if img.width().max(img.height()) > SIDE { img.resize(SIDE, SIDE, image::imageops::FilterType::Lanczos3) } else { img };
    wire(&img, MAX_BYTES)
}

/// A profile picture: the middle square of the file at 128 pixels.
pub fn avatar(bytes: &[u8]) -> Result<Image, String> {
    let img = decode(bytes)?.resize_to_fill(AVATAR_SIDE, AVATAR_SIDE, image::imageops::FilterType::Lanczos3);
    wire(&img, AVATAR_MAX_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;

    fn gradient(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8])))
    }

    fn file(img: &DynamicImage, format: image::ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    fn bytes(i: &Image) -> Vec<u8> {
        base64::engine::general_purpose::STANDARD.decode(&i.data).unwrap()
    }

    #[test]
    fn a_large_picture_is_scaled_down_and_kept_small() {
        let i = picture(&file(&gradient(3000, 2000), image::ImageFormat::Png)).unwrap();
        assert_eq!((i.w, i.h, i.mime.as_str()), (1280, 853, "image/jpeg"));
        assert!(bytes(&i).len() <= MAX_BYTES);
        assert_eq!(&bytes(&i)[..2], &[0xff, 0xd8]);
    }

    /// A profile picture is the middle square at 128 pixels. Proved on the bytes rather than by looking: a 2:1
    /// file with a white square in the middle has to keep that square's proportions and its place. Stretching the
    /// whole file into a square would move the square and squash it, and at 24 pixels in a header that looks fine.
    #[test]
    fn a_profile_picture_is_the_middle_square_at_128() {
        let mut canvas = image::RgbImage::from_pixel(400, 200, image::Rgb([0, 0, 0]));
        for (x, y, px) in canvas.enumerate_pixels_mut() {
            if (180..220).contains(&x) && (80..120).contains(&y) {
                *px = image::Rgb([255, 255, 255]);
            }
        }
        let i = avatar(&file(&DynamicImage::ImageRgb8(canvas), image::ImageFormat::Png)).unwrap();
        assert_eq!((i.w, i.h), (128, 128), "a square, at 128");
        let decoded = decode(&bytes(&i)).unwrap();
        let row: Vec<bool> = (0..128).map(|x| decoded.to_rgb8().get_pixel(x, 64).0[0] > 128).collect();
        let first = row.iter().position(|w| *w).expect("the white square is still there");
        let last = row.iter().rposition(|w| *w).unwrap();
        let width = last - first + 1;
        // The square is 40 of the middle 200 pixels, so about a fifth of 128. A stretch would give about a tenth.
        assert!((20..32).contains(&width), "the square keeps its share of the picture, got {width}");
        // And it stays in the middle rather than sliding to an edge.
        assert!((first as i32 - (128 - width as i32) / 2).abs() <= 3, "the square stays centred, starts at {first}");
    }

    #[test]
    fn a_small_picture_keeps_its_size_and_webp_is_read() {
        let i = picture(&file(&gradient(96, 64), image::ImageFormat::WebP)).unwrap();
        assert_eq!((i.w, i.h), (96, 64));
    }

    #[test]
    fn common_raster_formats_are_read_and_normalized() {
        for format in [image::ImageFormat::Bmp, image::ImageFormat::Gif, image::ImageFormat::Tiff] {
            let i = picture(&file(&gradient(96, 64), format)).unwrap();
            assert_eq!((i.w, i.h), (96, 64));
            assert!(matches!(i.mime.as_str(), "image/jpeg" | "image/png"));
        }
    }

    #[test]
    fn transparency_stays_png() {
        let img = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(32, 32, image::Rgba([10, 20, 30, 0])));
        let i = picture(&file(&img, image::ImageFormat::Png)).unwrap();
        assert_eq!(i.mime, "image/png");
    }

    #[test]
    fn exif_is_dropped_by_drawing_the_picture_again() {
        let mut jpg = file(&gradient(64, 64), image::ImageFormat::Jpeg);
        // An APP1 segment right after the start marker, the way a camera writes its Exif.
        let exif = b"Exif\0\0GPS-SECRET";
        let mut seg = vec![0xff, 0xe1, 0, (exif.len() + 2) as u8];
        seg.extend_from_slice(exif);
        jpg.splice(2..2, seg);
        assert!(jpg.windows(10).any(|w| w == b"GPS-SECRET"));
        let i = picture(&jpg).unwrap();
        assert!(!bytes(&i).windows(10).any(|w| w == b"GPS-SECRET"));
    }

    #[test]
    fn an_avatar_is_the_middle_square_at_128() {
        let i = avatar(&file(&gradient(400, 200), image::ImageFormat::Png)).unwrap();
        assert_eq!((i.w, i.h), (128, 128));
        assert!(bytes(&i).len() <= AVATAR_MAX_BYTES);
    }

    #[test]
    fn things_that_are_not_pictures_are_refused() {
        assert!(picture(b"hello").is_err());
        assert!(avatar(&[]).is_err());
    }
}

#[cfg(test)]
mod format_tests {
    use super::picture;
    use image::{DynamicImage, ImageFormat, RgbaImage};

    fn encoded(f: ImageFormat) -> Vec<u8> {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(8, 8, image::Rgba([10, 200, 30, 255])));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, f).expect("encode");
        out.into_inner()
    }

    // The sentence someone sees when their picture is refused names these formats. This is what makes those names true
    // rather than a guess about what the image crate was built with.
    #[test]
    fn every_format_the_app_names_decodes() {
        for (f, name) in [
            (ImageFormat::Png, "png"),
            (ImageFormat::Jpeg, "jpeg"),
            (ImageFormat::WebP, "webp"),
            (ImageFormat::Gif, "gif"),
            (ImageFormat::Bmp, "bmp"),
            (ImageFormat::Tiff, "tiff"),
        ] {
            let bytes = encoded(f);
            assert!(picture(&bytes).is_ok(), "{name} should decode");
        }
    }
}
