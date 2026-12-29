use image::{ImageFormat, Rgb, RgbImage};
use master_platform_domain::qr::{QrDownloadFormat, QrRendererPort, RenderedQrAsset};
use master_platform_domain::DomainError;
use qrcode::{Color, EcLevel, QrCode};
use std::io::Cursor;

/// Нативный генератор QR-кодов уровня коррекции Q (NFR22) в форматах SVG, PNG и векторном PDF 1.4.
#[derive(Clone, Default)]
pub struct NativeQrRenderer;

impl QrRendererPort for NativeQrRenderer {
    fn render_qr(
        &self,
        target_url: &str,
        slug_caption: &str,
        format: QrDownloadFormat,
    ) -> Result<RenderedQrAsset, DomainError> {
        let qr = QrCode::with_error_correction_level(target_url.as_bytes(), EcLevel::Q)
            .map_err(|_| DomainError::Validation("Не удалось закодировать ссылку в QR-код".into()))?;

        let bytes = match format {
            QrDownloadFormat::Svg => render_svg(&qr).into_bytes(),
            QrDownloadFormat::Png => render_png(&qr)?,
            QrDownloadFormat::Pdf => render_vector_pdf(&qr, slug_caption),
        };

        Ok(RenderedQrAsset {
            content_type: format.content_type(),
            extension: format.extension(),
            bytes,
        })
    }
}

fn render_svg(qr: &QrCode) -> String {
    let width = qr.width();
    let quiet = 4usize;
    let total = width + quiet * 2;
    let mut path = String::with_capacity(width * width * 8);
    for y in 0..width {
        for x in 0..width {
            if qr[(x, y)] == Color::Dark {
                let px = x + quiet;
                let py = y + quiet;
                path.push_str(&format!("M{px} {py}h1v1h-1z"));
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\">\
         <rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\"/>\
         <path d=\"{path}\" fill=\"#0B111A\"/>\
         </svg>"
    )
}

fn render_png(qr: &QrCode) -> Result<Vec<u8>, DomainError> {
    let width = qr.width();
    let quiet = 4usize;
    let total_modules = width + quiet * 2;
    let scale = (600 / total_modules).max(6);
    let img_size = (total_modules * scale) as u32;

    let mut img = RgbImage::from_pixel(img_size, img_size, Rgb([255, 255, 255]));
    let dark = Rgb([11, 17, 26]); // Ink Obsidian #0B111A

    for y in 0..width {
        for x in 0..width {
            if qr[(x, y)] == Color::Dark {
                let sx = ((x + quiet) * scale) as u32;
                let sy = ((y + quiet) * scale) as u32;
                for dy in 0..(scale as u32) {
                    for dx in 0..(scale as u32) {
                        img.put_pixel(sx + dx, sy + dy, dark);
                    }
                }
            }
        }
    }

    let mut buf = Vec::new();
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .map_err(|_| DomainError::Internal("Не удалось сформировать PNG для QR-кода".into()))?;
    Ok(buf)
}

/// Формирует компактный векторный печатный макет PDF 1.4 (формат A6, 298×420 pt).
fn render_vector_pdf(qr: &QrCode, slug_caption: &str) -> Vec<u8> {
    let page_w: f64 = 298.0;
    let page_h: f64 = 420.0;
    let modules = qr.width() as f64;
    let qr_box_pt: f64 = 210.0;
    let cell = qr_box_pt / modules;
    let origin_x = (page_w - qr_box_pt) / 2.0;
    let origin_y_top = page_h - 68.0;

    let mut content = String::with_capacity(qr.width() * qr.width() * 14);
    // Тонкая нефритовая акцентная полоса сверху карточки.
    content.push_str("0.016 0.471 0.341 rg\n36 392 226 4 re f\n");
    // Векторные модули QR-кода в цвете Ink Obsidian (#0B111A).
    content.push_str("0.043 0.067 0.102 rg\n");
    for y in 0..qr.width() {
        for x in 0..qr.width() {
            if qr[(x, y)] == Color::Dark {
                let rx = origin_x + (x as f64) * cell;
                let ry = origin_y_top - ((y + 1) as f64) * cell;
                content.push_str(&format!("{rx:.2} {ry:.2} {cell:.2} {cell:.2} re f\n"));
            }
        }
    }

    // Безопасная ASCII-подпись адреса витрины внизу карточки.
    let safe_caption: String = slug_caption
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(48)
        .map(|c| match c {
            '\\' | '(' | ')' => '_',
            _ => c,
        })
        .collect();
    content.push_str(&format!(
        "BT /F1 13 Tf 0.043 0.067 0.102 rg 44 96 Td ({safe_caption}) Tj ET\n"
    ));

    let content_bytes = content.as_bytes();
    let mut pdf = Vec::with_capacity(content_bytes.len() + 1024);
    let mut offsets: Vec<usize> = Vec::with_capacity(6);

    pdf.extend_from_slice(b"%PDF-1.4\n");

    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    offsets.push(pdf.len());
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    offsets.push(pdf.len());
    pdf.extend_from_slice(
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 298 420] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n",
    );

    offsets.push(pdf.len());
    pdf.extend_from_slice(
        b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );

    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!("5 0 obj\n<< /Length {} >>\nstream\n", content_bytes.len()).as_bytes(),
    );
    pdf.extend_from_slice(content_bytes);
    pdf.extend_from_slice(b"endstream\nendobj\n");

    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_renderer_generates_valid_svg_png_and_pdf() {
        let renderer = NativeQrRenderer;
        let url = "https://example.test/q/fair-may-18";

        let svg = renderer.render_qr(url, "@anna-ceramics", QrDownloadFormat::Svg).unwrap();
        let svg_text = String::from_utf8(svg.bytes).unwrap();
        assert!(svg_text.starts_with("<svg"));
        assert!(svg_text.contains("#0B111A"));

        let png = renderer.render_qr(url, "@anna-ceramics", QrDownloadFormat::Png).unwrap();
        assert_eq!(&png.bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert!(png.bytes.len() > 200);

        let pdf = renderer.render_qr(url, "@anna-ceramics", QrDownloadFormat::Pdf).unwrap();
        assert!(pdf.bytes.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.bytes.ends_with(b"%%EOF\n"));
    }
}
