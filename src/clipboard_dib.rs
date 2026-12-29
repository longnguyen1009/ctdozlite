//! Checked DIB decoding independent of borrowed Win32 clipboard handles.
use anyhow::{ensure, Context, Result};

const MAX_PIXELS: usize = 16 * 1024 * 1024;
/// Maximum bytes accepted from one borrowed clipboard allocation.
pub(crate) const MAX_RAW: usize = 80 * 1024 * 1024;
fn word(bytes: &[u8], offset: usize) -> Result<u32> {
    let b = bytes
        .get(offset..offset + 4)
        .context("Clipboard header bị cắt")?;
    Ok(u32::from_le_bytes(b.try_into()?))
}
fn channel(value: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 255;
    }
    let shift = mask.trailing_zeros();
    let maximum = mask >> shift;
    ((((value & mask) >> shift) as u64 * 255 + maximum as u64 / 2) / maximum as u64) as u8
}
#[derive(Clone, Copy)]
struct Layout {
    width: usize,
    height: usize,
    signed_height: i32,
    masks: [u32; 4],
    offset: usize,
    bpp: usize,
    stride: usize,
    rgb: bool,
}

fn layout(bytes: &[u8]) -> Result<Layout> {
    ensure!(
        bytes.len() <= MAX_RAW && bytes.len() >= 40,
        "Clipboard bitmap quá lớn hoặc không hợp lệ"
    );
    let header = word(bytes, 0)? as usize;
    ensure!(
        matches!(header, 40 | 52 | 56 | 108 | 124) && header <= bytes.len(),
        "Không hỗ trợ header clipboard"
    );
    let width = word(bytes, 4)? as i32;
    let signed_height = word(bytes, 8)? as i32;
    ensure!(
        width > 0 && width <= 8192 && signed_height != 0 && signed_height.unsigned_abs() <= 8192,
        "Kích thước clipboard không hợp lệ"
    );
    let width = width as usize;
    let height = signed_height.unsigned_abs() as usize;
    ensure!(
        width.checked_mul(height).is_some_and(|n| n <= MAX_PIXELS),
        "Ảnh clipboard quá nhiều điểm ảnh"
    );
    let planes = u16::from_le_bytes(bytes[12..14].try_into()?);
    let bits = u16::from_le_bytes(bytes[14..16].try_into()?);
    let compression = word(bytes, 16)?;
    ensure!(
        planes == 1 && matches!(bits, 24 | 32) && matches!(compression, 0 | 3 | 6),
        "Không hỗ trợ định dạng clipboard"
    );
    ensure!(bits == 32 || compression == 0, "Không hỗ trợ bitmap nén");
    let masks = if compression == 0 {
        [
            0xff0000,
            0xff00,
            0xff,
            if bits == 32 { 0xff000000 } else { 0 },
        ]
    } else {
        [
            word(bytes, 40)?,
            word(bytes, 44)?,
            word(bytes, 48)?,
            if compression == 6 || header >= 56 {
                word(bytes, 52)?
            } else {
                0
            },
        ]
    };
    for (i, mask) in masks.iter().enumerate() {
        ensure!(
            (i == 3 || *mask != 0)
                && (*mask == 0
                    || (mask >> mask.trailing_zeros())
                        .wrapping_add(1)
                        .is_power_of_two()),
            "Mặt nạ màu clipboard không hợp lệ"
        );
        for other in masks.iter().take(i) {
            ensure!(mask & other == 0, "Mặt nạ màu clipboard chồng nhau");
        }
    }
    ensure!(
        compression != 6 || header == 40 || header >= 56,
        "Header clipboard thiếu alpha mask"
    );
    let offset = header
        + if header == 40 && compression != 0 {
            if compression == 6 {
                16
            } else {
                12
            }
        } else {
            0
        };
    let palette_bytes = (word(bytes, 32)? as usize)
        .checked_mul(4)
        .context("Bảng màu clipboard tràn")?;
    let offset = offset
        .checked_add(palette_bytes)
        .context("Vị trí pixel clipboard tràn")?;
    let bpp = bits as usize / 8;
    let stride = width
        .checked_mul(bpp)
        .and_then(|n| n.checked_add(3))
        .context("Clipboard stride tràn")?
        & !3;
    let end = stride
        .checked_mul(height)
        .and_then(|n| n.checked_add(offset))
        .context("Clipboard bitmap tràn")?;
    ensure!(end <= bytes.len(), "Clipboard bitmap bị cắt");
    Ok(Layout {
        width,
        height,
        signed_height,
        masks,
        offset,
        bpp,
        stride,
        rgb: compression == 0,
    })
}

/// Validate the bounded layout before copying a borrowed Win32 clipboard buffer.
/// # Errors
/// Rejects truncated, oversized or unsupported DIB headers, masks and pixel data.
pub(crate) fn validate_dib(bytes: &[u8]) -> Result<()> {
    layout(bytes).map(|_| ())
}

/// Decode a packed 24/32-bit DIB after the clipboard handle has been unlocked.
/// # Errors
/// Rejects invalid dimensions, compression, masks or missing pixel bytes before allocating pixels.
pub fn decode_dib(bytes: &[u8]) -> Result<image::RgbaImage> {
    let Layout {
        width,
        height,
        signed_height,
        masks,
        offset,
        bpp,
        stride,
        rgb,
    } = layout(bytes)?;
    let opaque_rgb = rgb
        && (bpp == 3
            || !(0..height)
                .any(|y| (0..width).any(|x| bytes[offset + y * stride + x * bpp + 3] != 0)));
    let mut image = image::RgbaImage::new(width as u32, height as u32);
    for y in 0..height {
        let source = if signed_height < 0 { y } else { height - 1 - y };
        for x in 0..width {
            let p = offset + source * stride + x * bpp;
            let value = if bpp == 4 {
                word(bytes, p)?
            } else {
                u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], 0])
            };
            image.put_pixel(
                x as u32,
                y as u32,
                image::Rgba([
                    channel(value, masks[0]),
                    channel(value, masks[1]),
                    channel(value, masks[2]),
                    if opaque_rgb {
                        255
                    } else {
                        channel(value, masks[3])
                    },
                ]),
            );
        }
    }
    Ok(image)
}

/// Encode tightly packed `width x height` RGBA8 pixels into a 32-bit `BI_RGB` bottom-up DIB
/// (`BITMAPINFOHEADER` 40 bytes + BGRA rows) compatible with Win32 `CF_DIB`.
///
/// # Errors
/// Rejects zero or oversized dimensions (`> 8192` per axis or `> MAX_PIXELS` total) and
/// RGBA buffers whose byte length does not match `width * height * 4`.
pub fn encode_dib_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        width > 0 && width <= 8192 && height > 0 && height <= 8192,
        "Kích thước ảnh clipboard không hợp lệ"
    );
    let w = width as usize;
    let h = height as usize;
    let pixel_count = w
        .checked_mul(h)
        .filter(|&n| n <= MAX_PIXELS)
        .context("Ảnh clipboard quá nhiều điểm ảnh")?;
    let pixel_bytes = pixel_count
        .checked_mul(4)
        .context("Kích thước pixel clipboard tràn")?;
    ensure!(
        rgba.len() == pixel_bytes,
        "Độ dài dữ liệu pixel RGBA không khớp kích thước ảnh"
    );
    let total_bytes = 40usize
        .checked_add(pixel_bytes)
        .filter(|&n| n <= MAX_RAW)
        .context("Clipboard bitmap vượt quá kích thước cho phép")?;

    let mut out = Vec::with_capacity(total_bytes);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let row_bytes = w * 4;
    for dst_row in 0..h {
        let src_y = h - 1 - dst_row;
        let row = &rgba[src_y * row_bytes..(src_y + 1) * row_bytes];
        for px in row.as_chunks::<4>().0 {
            out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }
    Ok(out)
}

/// Decode encoded image bytes (PNG/JPEG/WebP/GIF/BMP/etc.) into `(png_bytes, dib_bytes)` ready
/// for OS clipboard placement.
///
/// # Errors
/// Rejects empty, oversized, corrupt, or dimension-exceeding inputs.
pub fn encode_image_bytes_for_clipboard(raw_bytes: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    use image::ImageEncoder;

    ensure!(!raw_bytes.is_empty(), "Dữ liệu hình ảnh trống");
    ensure!(
        raw_bytes.len() <= MAX_RAW,
        "Dữ liệu hình ảnh vượt quá giới hạn cho phép"
    );

    let rgba = match image::load_from_memory(raw_bytes) {
        Ok(dyn_img) => {
            let w = dyn_img.width();
            let h = dyn_img.height();
            ensure!(
                w > 0 && w <= 8192 && h > 0 && h <= 8192,
                "Kích thước ảnh clipboard không hợp lệ"
            );
            ensure!(
                (w as usize)
                    .checked_mul(h as usize)
                    .is_some_and(|n| n <= MAX_PIXELS),
                "Ảnh clipboard quá nhiều điểm ảnh"
            );
            dyn_img.into_rgba8()
        }
        Err(primary_err) => {
            let is_jxl = raw_bytes.starts_with(&[0xff, 0x0a])
                || raw_bytes.starts_with(&[0, 0, 0, 12, b'J', b'X', b'L', b' ', 13, 10, 135, 10]);
            if is_jxl {
                crate::backup::decode_backup_image(raw_bytes)
                    .with_context(|| format!("Không thể giải mã hình ảnh: {primary_err}"))?
            } else {
                return Err(primary_err).context("Không thể giải mã hình ảnh");
            }
        }
    };

    let (width, height) = rgba.dimensions();
    let dib_bytes = encode_dib_rgba(width, height, rgba.as_raw())?;

    let mut png_bytes = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
    encoder
        .write_image(
            rgba.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .context("Không thể mã hóa PNG cho bộ nhớ tạm")?;

    Ok((png_bytes, dib_bytes))
}

/// Hard timeout for external clipboard helper processes (`xclip`, `wl-paste`, `wl-copy`) so an
/// unresponsive X11/Wayland clipboard owner can never freeze the GUI or leak orphan children.
pub const CLIPBOARD_CMD_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(1500);

/// Returns `true` when an X11 `xclip -o -t TARGETS` listing advertises a plain-text target.
///
/// Prevents reading raw PNG bytes as text when the clipboard holds only an image (#420).
pub fn x11_targets_advertise_text(targets_stdout: &str) -> bool {
    targets_stdout.lines().any(|line| {
        let atom = line.trim();
        matches!(atom, "UTF8_STRING" | "STRING" | "TEXT" | "text/plain")
            || atom.starts_with("text/plain;")
    })
}

/// Returns `true` when an X11 `xclip -o -t TARGETS` listing advertises `text/uri-list`.
pub fn x11_targets_advertise_uri_list(targets_stdout: &str) -> bool {
    targets_stdout.lines().any(|line| {
        let atom = line.trim();
        atom == "text/uri-list" || atom.starts_with("text/uri-list;")
    })
}

/// Returns `true` when an X11 `xclip -o -t TARGETS` listing advertises `image/png`.
pub fn x11_targets_advertise_image(targets_stdout: &str) -> bool {
    targets_stdout.lines().any(|line| {
        let atom = line.trim();
        atom == "image/png" || atom.starts_with("image/png;")
    })
}

/// Execute a clipboard helper subprocess with optional bounded `stdin`, optional bounded `stdout`
/// (`max_output_bytes == 0` redirects `stdout` to null for write-only helpers), and a hard
/// `timeout` that kills and reaps the child process so it cannot hang or leak orphans (#420).
pub fn run_clipboard_command_bounded(
    cmd: &mut std::process::Command,
    stdin_bytes: Option<&[u8]>,
    timeout: std::time::Duration,
    max_output_bytes: usize,
) -> std::result::Result<Vec<u8>, String> {
    use std::io::{Read, Write};
    use std::process::Stdio;

    cmd.stdin(if stdin_bytes.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(if max_output_bytes > 0 {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stderr(Stdio::null());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn clipboard helper: {e}"))?;

    let stdin_thread = stdin_bytes.and_then(|bytes| {
        child.stdin.take().map(|mut stdin| {
            let payload = bytes.to_vec();
            std::thread::spawn(move || {
                let res = stdin.write_all(&payload).and_then(|()| stdin.flush());
                drop(stdin);
                res
            })
        })
    });

    let stdout_thread = if max_output_bytes > 0 {
        child.stdout.take().map(|stdout| {
            std::thread::spawn(move || {
                let cap = max_output_bytes.saturating_add(1) as u64;
                let mut buf = Vec::new();
                let _ = stdout.take(cap).read_to_end(&mut buf);
                buf
            })
        })
    } else {
        None
    };

    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "clipboard helper timed out after {} ms",
                        timeout.as_millis()
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("clipboard helper wait failed: {e}"));
            }
        }
    };

    if let Some(handle) = stdin_thread {
        if let Ok(Err(e)) = handle.join() {
            return Err(format!("clipboard helper stdin failed: {e}"));
        }
    }

    let output = stdout_thread
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if !status.success() {
        return Err(format!("clipboard helper exited with {status}"));
    }
    if max_output_bytes > 0 && output.len() > max_output_bytes {
        return Err(format!(
            "clipboard helper output exceeded {} bytes",
            max_output_bytes
        ));
    }
    Ok(output)
}
