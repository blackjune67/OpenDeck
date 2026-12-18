use super::*;
use image::{codecs::gif::GifEncoder, Delay, Frame};

/// 장면마다 (그림, 간격 ms)
fn gif(frames: Vec<(RgbaImage, u32)>) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut bytes);
        encoder
            .encode_frames(frames.into_iter().map(|(image, ms)| {
                Frame::from_parts(image, 0, 0, Delay::from_numer_denom_ms(ms, 1))
            }))
            .unwrap();
    }
    bytes
}

fn solid(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(color))
}

fn noise(seed: u64) -> RgbaImage {
    let mut s = seed;
    RgbaImage::from_fn(WIDTH, HEIGHT, |_, _| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        Rgba([s as u8, (s >> 8) as u8, (s >> 16) as u8, 255])
    })
}

fn decoded(png_bytes: &[u8]) -> (png::ColorType, RgbImage) {
    let decoder = png::Decoder::new(Cursor::new(png_bytes));
    let color = decoder.read_info().unwrap().info().color_type;
    let image = image::load_from_memory(png_bytes).unwrap().to_rgb8();
    (color, image)
}

#[test]
fn square_gif_is_fitted_with_corner_colored_margins_as_palette_pngs() {
    let mut first = solid(480, 480, [200, 30, 40, 255]);
    for (x, y, pixel) in first.enumerate_pixels_mut() {
        if (100..380).contains(&x) && (100..380).contains(&y) {
            *pixel = Rgba([250, 250, 250, 255]);
        }
    }
    let second = solid(480, 480, [10, 200, 90, 255]);
    let converted = convert(&gif(vec![(first, 70), (second, 0)])).unwrap();
    assert_eq!(converted.delays, vec![70, 100]);
    assert_eq!(converted.report.frames, 2);
    assert_eq!(
        (converted.report.width, converted.report.height),
        (480, 480)
    );
    assert_eq!(converted.report.loop_ms, 170);
    assert_eq!(
        converted.report.speed,
        crate::features::wide_gif::Speed::Smooth
    );
    for (index, frame) in converted.frames.iter().enumerate() {
        let (color, image) = decoded(frame);
        assert_eq!(color, png::ColorType::Indexed);
        assert_eq!(image.dimensions(), (WIDTH, HEIGHT));
        // 정사각형은 가운데 196×196에 놓이고 양옆은 첫 장면 모서리 색이다.
        assert_eq!(*image.get_pixel(0, 0), Rgb([200, 30, 40]), "{index}");
        assert_eq!(*image.get_pixel(WIDTH - 1, HEIGHT - 1), Rgb([200, 30, 40]));
    }
    let (_, first) = decoded(&converted.frames[0]);
    assert_eq!(*first.get_pixel(229, 98), Rgb([250, 250, 250]));
    let (_, second) = decoded(&converted.frames[1]);
    assert_eq!(*second.get_pixel(229, 98), Rgb([10, 200, 90]));
    assert_eq!(*second.get_pixel(130, 98), Rgb([200, 30, 40]));
    assert_eq!(*second.get_pixel(131, 98), Rgb([10, 200, 90]));
    let animation = converted.into_animation().unwrap();
    assert_eq!((animation.len(), animation.delay(1)), (2, 100));
}

#[test]
fn photos_with_many_colors_are_reduced_to_a_palette() {
    let gradient = RgbaImage::from_fn(916, 392, |x, y| {
        Rgba([(x * 255 / 916) as u8, (y * 255 / 392) as u8, 128, 255])
    });
    let converted = convert(&gif(vec![(gradient, 100)])).unwrap();
    let (color, image) = decoded(&converted.frames[0]);
    assert_eq!(color, png::ColorType::Indexed);
    assert_eq!(image.dimensions(), (WIDTH, HEIGHT));
}

#[test]
fn files_over_a_limit_are_refused_with_the_reason() {
    assert_eq!(convert(b"\x89PNG\r\n\x1a\n").err(), Some(Violation::NotGif));
    assert_eq!(convert(b"").err(), Some(Violation::NotGif));
    let good = gif(vec![(solid(10, 10, [1, 2, 3, 255]), 100)]);
    assert_eq!(convert(&good[..20]).err(), Some(Violation::Broken));

    let mut big = good.clone();
    big.resize(10 * 1024 * 1024 + 1, 0);
    assert_eq!(
        convert(&big).err(),
        Some(Violation::FileTooLarge(10 * 1024 * 1024 + 1))
    );

    let wide = gif(vec![(solid(1025, 4, [1, 2, 3, 255]), 100)]);
    assert_eq!(convert(&wide).err(), Some(Violation::TooWide(1025, 4)));

    let tile = |i: u32| (solid(8, 8, [i as u8, 0, 0, 255]), 100);
    assert!(convert(&gif((0..120).map(tile).collect())).is_ok());
    assert_eq!(
        convert(&gif((0..121).map(tile).collect())).err(),
        Some(Violation::TooManyFrames)
    );

    let long = |count, ms| gif((0..count).map(|i| (tile(i).0, ms)).collect());
    assert!(convert(&long(20, 1000)).is_ok());
    assert_eq!(
        convert(&long(21, 1000)).err(),
        Some(Violation::TooLong(21_000))
    );

    let heavy = gif(vec![(noise(7), 100), (noise(99), 100)]);
    assert!(matches!(
        convert(&heavy).err(),
        Some(Violation::FramesTooLarge(bytes)) if bytes > 80 * 1024
    ));
}

#[test]
fn a_missing_file_is_told_apart_from_a_broken_one() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        load(&dir.path().join("wide.gif")),
        Err(Failure::Missing)
    ));
    std::fs::write(dir.path().join("wide.gif"), b"GIF89a broken").unwrap();
    assert!(matches!(
        load(&dir.path().join("wide.gif")),
        Err(Failure::Invalid(Violation::Broken))
    ));
}
