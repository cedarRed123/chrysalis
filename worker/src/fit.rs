//! Make a video, audio file or picture fit under a size in bytes.

use anyhow::{bail, Result};
use std::path::Path;

use crate::media::{ffmpeg, picture_filter, picture_quality};
use crate::video::{compress_to_size, probe_duration, Job};

pub const VIDEO: &[&str] = &["mp4", "m4v", "mov", "mkv", "webm", "avi"];
pub const AUDIO: &[&str] = &["mp3", "m4a", "aac", "ogg", "opus"];
pub const IMAGE: &[&str] = &["jpg", "jpeg", "png", "webp", "avif", "gif", "bmp", "tiff"];

pub async fn fit(input: &Path, output: &Path, ext: &str, target: u64) -> Result<()> {
    if VIDEO.contains(&ext) {
        compress_to_size(&Job { input: input.into(), output: output.into(), target_bytes: target }).await?;
        Ok(())
    } else if AUDIO.contains(&ext) {
        audio(input, output, ext, target).await
    } else if IMAGE.contains(&ext) {
        image(input, output, ext, target).await
    } else {
        bail!("a target size doesn't work for .{ext}; pick a compressed format such as mp4, mp3, jpg or webp")
    }
}

pub fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

async fn audio(input: &Path, output: &Path, ext: &str, target: u64) -> Result<()> {
    let seconds = probe_duration(input).await?;
    let codec = match ext {
        "mp3" => "libmp3lame",
        "ogg" | "opus" => "libopus",
        _ => "aac",
    };
    let mut kbps = ((target as f64 * 8.0 / seconds / 1000.0) * 0.96).min(320.0);
    for _ in 0..4 {
        if kbps < 8.0 {
            break;
        }
        let args = strings(&["-vn", "-c:a", codec, "-b:a", &format!("{}k", kbps as u64)]);
        if ffmpeg(input, &args, output).await? <= target {
            return Ok(());
        }
        kbps *= 0.88;
    }
    bail!("that size is too small for audio this long")
}

fn image_args(ext: &str, scale: f64, quality: u32) -> Vec<String> {
    let size = format!("scale='max(2,trunc(iw*{scale:.4}/2)*2)':'max(2,trunc(ih*{scale:.4}/2)*2)':flags=lanczos");
    let mut args = strings(&["-vf", &picture_filter(ext, &size), "-frames:v", "1"]);
    args.extend(picture_quality(ext, quality));
    args
}

async fn image(input: &Path, output: &Path, ext: &str, target: u64) -> Result<()> {
    let lossy = matches!(ext, "jpg" | "jpeg" | "webp" | "avif");
    let mut scale = 1.0_f64;
    for _ in 0..14 {
        let smallest = ffmpeg(input, &image_args(ext, scale, if lossy { 20 } else { 100 }), output).await?;
        if smallest <= target {
            if lossy {
                // best quality that still fits at this scale
                let (mut low, mut high) = (20, 100);
                while high - low > 4 {
                    let mid = (low + high) / 2;
                    if ffmpeg(input, &image_args(ext, scale, mid), output).await? <= target {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                ffmpeg(input, &image_args(ext, scale, low), output).await?;
            }
            return Ok(());
        }
        scale *= (target as f64 / smallest as f64).sqrt().clamp(0.4, 0.9);
    }
    bail!("could not get this picture that small")
}
