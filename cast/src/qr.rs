//! Redraw a single provider-displayed QR pattern. Never parse its payload or follow it.
pub fn enlarge(jpeg: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg);
    decoder.set_max_decoding_buffer_size(1280 * 720 * 4);
    let rgb = decoder.decode().ok()?;
    let info = decoder.info()?;
    if info.pixel_format != jpeg_decoder::PixelFormat::RGB24 {
        return None;
    }
    let grey: Vec<_> = rgb
        .chunks_exact(3)
        .map(|v| ((77 * v[0] as u32 + 150 * v[1] as u32 + 29 * v[2] as u32) >> 8) as u8)
        .collect();
    render(&grey, info.width as usize, info.height as usize)
}
fn render(grey: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    let mut scan = quircs::Quirc::default();
    let mut found = scan.identify(width, height, grey).flatten();
    let code = found.next()?;
    if found.next().is_some() || !(21..=177).contains(&code.size) {
        return None;
    }
    let n = code.size as usize;
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 512, 512);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    let mut pixels = vec![255u8; 512 * 512];
    let step = 512 / (n + 8);
    let pad = (512 - n * step) / 2;
    for i in 0..n * n {
        if code.cell_bitmap[i / 8] & (1 << (i % 8)) != 0 {
            let x = pad + (i % n) * step;
            for y in 0..step {
                let p = (pad + (i / n) * step + y) * 512 + x;
                pixels[p..p + step].fill(0);
            }
        }
    }
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    Some(out)
}

#[test]
fn synthetic_pattern() {
    let code = qrcode::QrCode::new(b"Harbor local QR display check").unwrap();
    let n = code.width();
    let w = (n + 8) * 6;
    let mut grey = vec![255u8; w * w];
    assert!(render(&grey, w, w).is_none());
    for y in 0..n * 6 {
        for x in 0..n * 6 {
            if code[(x / 6, y / 6)] == qrcode::Color::Dark {
                grey[(y + 24) * w + x + 24] = 0;
            }
        }
    }
    let png = render(&grey, w, w).unwrap();
    let mut reader = png::Decoder::new(&png[..]).read_info().unwrap();
    let mut frame = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut frame).unwrap();
    let result = quircs::Quirc::default()
        .identify(512, 512, &frame)
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(result.size as usize, n);
    for i in 0..n * n {
        assert_eq!(
            result.cell_bitmap[i / 8] & (1 << (i % 8)) != 0,
            code[(i % n, i / n)] == qrcode::Color::Dark
        );
    }
    let two: Vec<_> = grey
        .chunks(w)
        .flat_map(|r| r.iter().chain(r).copied())
        .collect();
    assert!(render(&two, w * 2, w).is_none());
}
