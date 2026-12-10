use image::imageops::FilterType;

pub const SIZE: u32 = 300;
const QUALITY: f32 = 80.0;

/// Center-crop and resize an uploaded picture to a 300x300 WebP, like `sharp` did in the Node API.
pub fn to_webp(upload: &[u8]) -> Result<Vec<u8>, image::ImageError> {
    let image = image::load_from_memory(upload)?
        .resize_to_fill(SIZE, SIZE, FilterType::Lanczos3)
        .to_rgba8();

    let encoded = webp::Encoder::from_rgba(&image, SIZE, SIZE).encode(QUALITY);

    Ok(encoded.to_vec())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{ImageFormat, RgbImage};

    use super::{SIZE, to_webp};

    #[test]
    fn it_resizes_any_image_to_a_square_webp() {
        let mut png = Vec::new();
        RgbImage::new(640, 480)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();

        let webp = to_webp(&png).unwrap();

        let decoded = image::load_from_memory_with_format(&webp, ImageFormat::WebP).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (SIZE, SIZE));
    }

    #[test]
    fn it_rejects_data_that_is_not_an_image() {
        assert!(to_webp(b"not an image").is_err());
    }
}
