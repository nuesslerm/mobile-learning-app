use crate::domain::digest;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub fn file(path: &Path) -> Result<Value, String> {
    let mime = match path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        _ => return Err("unknown file extension".into()),
    };
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Ok(json!({"mime":mime,"data":STANDARD.encode(bytes)}))
}

fn render(cmd: &mut Command, stdin: Option<&[u8]>) -> Result<(), String> {
    let program = cmd.get_program().to_string_lossy().to_string();
    let output = waits::output_with_input(cmd, stdin, Duration::from_secs(90))
        .map_err(|e| format!("{program}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(500)
                .collect::<String>()
        ));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn image(text: &str, dest: &Path) -> Result<(), String> {
    render(
        Command::new("swift")
            .args(["-e", include_str!("render.swift")])
            .arg(dest),
        Some(text.as_bytes()),
    )
}

#[cfg(not(target_os = "macos"))]
fn image(text: &str, dest: &Path) -> Result<(), String> {
    render(
        Command::new("convert")
            .args([
                "-background",
                "white",
                "-fill",
                "black",
                "-font",
                "DejaVu-Sans-Mono",
                "-pointsize",
                "30",
                "-bordercolor",
                "white",
                "-border",
                "36",
                &format!("label: {}", text.replace('%', "%%")),
            ])
            .arg(dest),
        None,
    )
}

fn speech(text: &str, dest: &Path, voice: &str) -> Result<(), String> {
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let audio = tmp.path().join(if cfg!(target_os = "macos") {
        "voice.aiff"
    } else {
        "voice.wav"
    });
    let mut cmd = if cfg!(target_os = "macos") {
        Command::new("say")
    } else {
        Command::new("espeak")
    };
    if !voice.is_empty() {
        cmd.args(["-v", voice]);
    }
    if cfg!(target_os = "macos") {
        cmd.arg("-o").arg(&audio);
    } else {
        cmd.args(["--stdin", "-w"]).arg(&audio);
    }
    render(&mut cmd, Some(text.as_bytes()))?;
    render(
        Command::new("ffmpeg")
            .args(["-v", "error", "-nostdin", "-y", "-i"])
            .arg(audio)
            .args(["-ar", "44100", "-ac", "1", "-c:a", "aac"])
            .arg(dest),
        None,
    )
}

pub fn generate(dir: &Path, kind: &str, text: &str, voice: &str) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Err("supply non-empty content".into());
    }
    let ext = match kind {
        "speech" => "m4a",
        "image" => "png",
        "video" => "mp4",
        _ => return Err("expected speech, image or video".into()),
    };
    let cache = dir.join("cache");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let key = digest(
        json!(["v1", std::env::consts::OS, kind, text, voice])
            .to_string()
            .as_bytes(),
    );
    let path = cache.join(format!("{key}.{ext}"));
    let hit = path.is_file();
    if !hit {
        let tmp = tempfile::Builder::new()
            .suffix(&format!(".{ext}"))
            .tempfile_in(&cache)
            .map_err(|e| e.to_string())?;
        match kind {
            "speech" => speech(text, tmp.path(), voice)?,
            "image" => image(text, tmp.path())?,
            _ => {
                let still = generate(dir, "image", text, "")?;
                render(
                    Command::new("ffmpeg")
                        .args([
                            "-v",
                            "error",
                            "-nostdin",
                            "-y",
                            "-loop",
                            "1",
                            "-i",
                            still["path"].as_str().ok_or("no frame")?,
                            "-t",
                            "2",
                            "-vf",
                            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                            "-pix_fmt",
                            "yuv420p",
                            "-c:v",
                            "libx264",
                        ])
                        .arg(tmp.path()),
                    None,
                )?;
            }
        }
        if tmp.as_file().metadata().map_err(|e| e.to_string())?.len() == 0 {
            return Err("generator returned empty media".into());
        }
        match tmp.persist_noclobber(&path) {
            Err(e) if e.error.kind() != std::io::ErrorKind::AlreadyExists => {
                return Err(e.to_string())
            }
            _ => {}
        }
    }
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    Ok(json!({"ok":true,"path":path,"bytes":bytes.len(),"hash":digest(&bytes),"cached":hit}))
}
