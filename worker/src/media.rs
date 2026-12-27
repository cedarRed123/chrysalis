//! Plain picture, audio and video conversions with ffmpeg, no size target.

use anyhow::{bail, Context, Result};
use std::path::Path;
use tokio::process::Command;

use crate::fit::{strings, AUDIO, IMAGE, VIDEO};

pub async fn ffmpeg(input: &Path, args: &[String], output: &Path) -> Result<u64> {
    let out = Command::new("ffmpeg")
        .args(["-y", "-nostdin", "-v", "error", "-i"])
        .arg(input)
        .args(args)
        .arg(output)
        .kill_on_drop(true)
        .output()
        .await
        .context("could not run ffmpeg (is it on PATH?)")?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        bail!("ffmpeg could not convert this file: {}", text.lines().last().unwrap_or("no details"));
    }
    Ok(tokio::fs::metadata(output).await?.len())
}

/// Picture filters. Formats without transparency get a white background instead of black.
pub fn picture_filter(ext: &str, scale: &str) -> String {
    let chain = if scale.is_empty() { "null" } else { scale };
    match ext {
        "jpg" | "jpeg" | "bmp" => format!(
            "{chain},format=rgba,split[a][b];[a]drawbox=c=white:t=fill:replace=1[bg];[bg][b]overlay=format=auto,format=rgb24"
        ),
        "gif" => format!("{chain},split[a][b];[a]palettegen[p];[b][p]paletteuse"),
        _ => chain.to_string(),
    }
}

/// Encoder arguments for a quality of 1..=100. Lossless formats ignore it.
pub fn picture_quality(ext: &str, quality: u32) -> Vec<String> {
    match ext {
        "jpg" | "jpeg" => strings(&["-pix_fmt", "yuvj420p", "-q:v", &(31 - quality * 29 / 100).to_string()]),
        "webp" => strings(&["-c:v", "libwebp", "-quality", &quality.to_string()]),
        "avif" => strings(&[
            "-c:v", "libaom-av1", "-still-picture", "1", "-cpu-used", "6", "-crf",
            &(55 - quality * 37 / 100).to_string(),
        ]),
        _ => Vec::new(),
    }
}

pub async fn transcode(input: &Path, output: &Path, ext: &str, quality: u32, keep_metadata: bool) -> Result<()> {
    let mut args = if IMAGE.contains(&ext) {
        let mut a = strings(&["-vf", &picture_filter(ext, ""), "-frames:v", "1"]);
        a.extend(picture_quality(ext, quality));
        a
    } else if AUDIO.contains(&ext) || matches!(ext, "wav" | "flac") {
        let codec: &[&str] = match ext {
            "mp3" => &["-c:a", "libmp3lame", "-q:a", "2"],
            "ogg" | "opus" => &["-c:a", "libopus", "-b:a", "160k"],
            "wav" => &["-c:a", "pcm_s16le"],
            "flac" => &["-c:a", "flac"],
            _ => &["-c:a", "aac", "-b:a", "192k"],
        };
        let mut a = strings(&["-vn"]);
        a.extend(strings(codec));
        a
    } else if VIDEO.contains(&ext) {
        let mut a = strings(&["-map", "0:v:0", "-map", "0:a:0?", "-pix_fmt", "yuv420p", "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2"]);
        a.extend(match ext {
            "webm" => strings(&[
                "-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-deadline", "realtime", "-cpu-used", "7",
                "-row-mt", "1", "-c:a", "libopus", "-b:a", "128k",
            ]),
            _ => strings(&["-c:v", "libx264", "-preset", "veryfast", "-crf", "21", "-c:a", "aac", "-b:a", "160k"]),
        });
        if matches!(ext, "mp4" | "m4v" | "mov") {
            a.extend(strings(&["-movflags", "+faststart"]));
        }
        if ext == "m4v" {
            a.extend(strings(&["-f", "mp4"]));
        }
        a
    } else {
        bail!("the server can't make .{ext} files");
    };
    if !keep_metadata {
        args.extend(strings(&["-map_metadata", "-1", "-map_chapters", "-1"]));
    }
    ffmpeg(input, &args, output).await?;
    Ok(())
}
