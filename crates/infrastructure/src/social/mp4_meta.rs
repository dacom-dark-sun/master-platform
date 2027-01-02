/// Лёгкий разбор размеров (`tkhd`) и длительности (`mvhd`) MP4 без `ffprobe`.
/// Повторяет проверенный патч `~/postiz/patches/telegram.provider.js`,
/// чтобы Telegram не плющил вертикальные видео 1080x1920 в превью.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Mp4Meta {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_sec: Option<i32>,
}

pub fn parse_mp4_meta(head: &[u8]) -> Mp4Meta {
    let mut meta = Mp4Meta::default();

    // tkhd: ширина и высота в формате 16.16 с фиксированной точкой.
    if let Some(pos) = find_subslice(head, b"tkhd") {
        if pos + 5 < head.len() {
            let version = head[pos + 4];
            let base = if version == 1 { pos + 92 } else { pos + 80 };
            if base + 8 <= head.len() {
                let w = u32::from_be_bytes([
                    head[base],
                    head[base + 1],
                    head[base + 2],
                    head[base + 3],
                ]) >> 16;
                let h = u32::from_be_bytes([
                    head[base + 4],
                    head[base + 5],
                    head[base + 6],
                    head[base + 7],
                ]) >> 16;
                if w > 0 && h > 0 && w <= 8192 && h <= 8192 {
                    meta.width = Some(w as i32);
                    meta.height = Some(h as i32);
                }
            }
        }
    }

    // mvhd: timescale + duration.
    if let Some(pos) = find_subslice(head, b"mvhd") {
        if pos + 5 < head.len() {
            let version = head[pos + 4];
            let off = if version == 1 { pos + 24 } else { pos + 16 };
            if version == 1 && off + 12 <= head.len() {
                let timescale = u32::from_be_bytes([
                    head[off],
                    head[off + 1],
                    head[off + 2],
                    head[off + 3],
                ]) as u64;
                let duration = u64::from_be_bytes([
                    head[off + 4],
                    head[off + 5],
                    head[off + 6],
                    head[off + 7],
                    head[off + 8],
                    head[off + 9],
                    head[off + 10],
                    head[off + 11],
                ]);
                if timescale > 0 && duration > 0 {
                    meta.duration_sec = Some((duration / timescale) as i32);
                }
            } else if version == 0 && off + 8 <= head.len() {
                let timescale = u32::from_be_bytes([
                    head[off],
                    head[off + 1],
                    head[off + 2],
                    head[off + 3],
                ]);
                let duration = u32::from_be_bytes([
                    head[off + 4],
                    head[off + 5],
                    head[off + 6],
                    head[off + 7],
                ]);
                if timescale > 0 && duration > 0 {
                    meta.duration_sec = Some((duration / timescale) as i32);
                }
            }
        }
    }

    meta
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_width_height_and_duration_from_mp4_atoms() {
        let mut buf = vec![0u8; 160];
        // mvhd v0 at offset 8
        buf[8..12].copy_from_slice(b"mvhd");
        buf[12] = 0;
        buf[24..28].copy_from_slice(&1000u32.to_be_bytes()); // timescale = 1000
        buf[28..32].copy_from_slice(&45_000u32.to_be_bytes()); // duration = 45s

        // tkhd v0 at offset 40
        buf[40..44].copy_from_slice(b"tkhd");
        buf[44] = 0;
        let base = 40 + 80;
        buf[base..base + 4].copy_from_slice(&(1080u32 << 16).to_be_bytes());
        buf[base + 4..base + 8].copy_from_slice(&(1920u32 << 16).to_be_bytes());

        let meta = parse_mp4_meta(&buf);
        assert_eq!(meta.width, Some(1080));
        assert_eq!(meta.height, Some(1920));
        assert_eq!(meta.duration_sec, Some(45));
    }
}
