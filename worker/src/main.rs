//! Chrysalis worker: conversions that run on a server instead of in the browser.
//!
//! - POST /api/office     office documents and PDF, through LibreOffice and poppler
//! - POST /api/transcode  pictures, audio and video, through ffmpeg
//! - POST /api/fit        the same, squeezed under a file size
//! - GET  /health, GET /version
//!
//! Auth: if WORKER_TOKEN is set, every /api request needs a matching X-Worker-Token
//! header. Without it the server only binds to loopback.
//! CORS: WORKER_CORS_ORIGINS is a comma-separated list of allowed browser origins.

mod convert;
mod fit;
mod media;
mod video;

use anyhow::{bail, Result};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use clap::{Parser, Subcommand};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};
use tempfile::TempDir;
use tokio::{
    io::AsyncWriteExt,
    sync::{OwnedSemaphorePermit, Semaphore},
};
use tokio_stream::StreamExt;
use tokio_util::io::ReaderStream;
use tower_http::cors::{AllowOrigin, CorsLayer};
use video::{compress_to_size, Job};

#[derive(Parser)]
#[command(version, about = "VERT worker: video size targets and office/PDF conversion")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compress one video from the command line.
    Compress {
        input: PathBuf,
        output: PathBuf,
        #[arg(long)]
        target_mb: f64,
    },
    /// Run the HTTP server.
    Serve {
        #[arg(long, default_value = "127.0.0.1:8080")]
        bind: SocketAddr,
    },
}

/// Bumped when the HTTP API changes, so the node screen can spot outdated workers.
const API_VERSION: &str = "2";

#[derive(Clone)]
struct AppState {
    worker_token: Option<Arc<String>>,
    /// Limits how many conversions run at once; the rest wait their turn.
    jobs: Arc<Semaphore>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Compress { input, output, target_mb } => {
            let target_bytes = mb_to_bytes(target_mb)?;
            let outcome = compress_to_size(&Job { input, output: output.clone(), target_bytes }).await?;
            println!(
                "wrote {} ({} bytes, video {} kbit/s, {} attempt(s))",
                output.display(),
                outcome.output_bytes,
                outcome.video_kbps,
                outcome.attempts
            );
            Ok(())
        }
        Command::Serve { bind } => serve(bind).await,
    }
}

fn mb_to_bytes(target_mb: f64) -> Result<u64> {
    if !target_mb.is_finite() || target_mb <= 0.0 {
        bail!("target size must be a positive number of MB");
    }
    Ok((target_mb * 1_000_000.0) as u64)
}

async fn serve(bind: SocketAddr) -> Result<()> {
    let worker_token = std::env::var("WORKER_TOKEN").ok().filter(|t| !t.is_empty()).map(Arc::new);
    if worker_token.is_none() && !bind.ip().is_loopback() {
        bail!("refusing to listen on {bind} without WORKER_TOKEN set");
    }

    let origins: Vec<HeaderValue> = std::env::var("WORKER_CORS_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| HeaderValue::from_str(s).ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::POST, Method::GET])
        .allow_headers([header::CONTENT_TYPE, header::HeaderName::from_static("x-worker-token")])
        .expose_headers([header::CONTENT_DISPOSITION]);

    let jobs = std::env::var("WORKER_JOBS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| (n.get() / 4).clamp(1, 4)));
    let state = AppState { worker_token, jobs: Arc::new(Semaphore::new(jobs)) };
    let app = Router::new()
        .route("/api/office", post(convert_file))
        .route("/api/transcode", post(transcode_media))
        .route("/api/fit", post(fit_size))
        // checked before any of the upload is read
        .route_layer(middleware::from_fn_with_state(state.clone(), require_token))
        .route("/health", get(|| async { "ok" }))
        .route("/version", get(|| async { API_VERSION }))
        .layer(cors)
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024 * 1024))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(bind).await?;
    println!("listening on http://{bind}, {jobs} job(s) at a time");
    axum::serve(listener, app).await?;
    Ok(())
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

fn internal(err: anyhow::Error) -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}"))
}

fn failed(err: anyhow::Error) -> ApiError {
    ApiError(StatusCode::UNPROCESSABLE_ENTITY, format!("{err:#}"))
}

async fn require_token(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if let Some(expected) = &state.worker_token {
        let given = request.headers().get("x-worker-token").and_then(|v| v.to_str().ok()).unwrap_or("");
        if !constant_time_eq(given.as_bytes(), expected.as_bytes()) {
            return ApiError(StatusCode::UNAUTHORIZED, "bad or missing X-Worker-Token".into()).into_response();
        }
    }
    next.run(request).await
}

/// One received request: the file on disk plus the text fields.
struct Upload {
    work: TempDir,
    input: PathBuf,
    output_ext: String,
    fields: HashMap<String, String>,
}

/// Write the `file` part to a temp folder and collect the text fields.
/// The client's filename is only used for its extension, because LibreOffice
/// and poppler pick the reader from it.
async fn receive(mut multipart: Multipart) -> Result<Upload, ApiError> {
    let work = tempfile::tempdir().map_err(|e| internal(e.into()))?;
    let mut fields = HashMap::new();
    let mut input = None;
    while let Some(mut field) = multipart.next_field().await.map_err(|e| bad(e.to_string()))? {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            let ext = field.file_name().and_then(safe_extension).unwrap_or_else(|| "bin".into());
            let path = work.path().join(format!("input.{ext}"));
            let mut file = tokio::fs::File::create(&path).await.map_err(|e| internal(e.into()))?;
            while let Some(chunk) = field.chunk().await.map_err(|e| bad(e.to_string()))? {
                file.write_all(&chunk).await.map_err(|e| internal(e.into()))?;
            }
            file.flush().await.map_err(|e| internal(e.into()))?;
            input = Some(path);
        } else {
            fields.insert(name, field.text().await.map_err(|e| bad(e.to_string()))?);
        }
    }
    let output_ext = fields
        .get("output")
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.len() <= 5 && s.chars().all(|c| c.is_ascii_alphanumeric()))
        .ok_or_else(|| bad("missing or bad output field"))?;
    Ok(Upload { work, input: input.ok_or_else(|| bad("missing file field"))?, output_ext, fields })
}

async fn turn(state: &AppState) -> Result<OwnedSemaphorePermit, ApiError> {
    state.jobs.clone().acquire_owned().await.map_err(|e| internal(e.into()))
}

/// POST /api/transcode with fields: file, output, and optionally quality (1-100,
/// pictures) and metadata ("0" removes it). Pictures, audio and video.
async fn transcode_media(State(state): State<AppState>, multipart: Multipart) -> Result<Response, ApiError> {
    let up = receive(multipart).await?;
    let _turn = turn(&state).await?;
    let quality = up.fields.get("quality").and_then(|q| q.trim().parse().ok()).unwrap_or(90u32).clamp(1, 100);
    let keep_metadata = up.fields.get("metadata").is_none_or(|m| m.trim() != "0");
    let output = up.work.path().join(format!("output.{}", up.output_ext));
    media::transcode(&up.input, &output, &up.output_ext, quality, keep_metadata).await.map_err(failed)?;
    send_file(up.work, &output, "application/octet-stream").await
}

/// POST /api/fit with fields: file, output, target_mb.
async fn fit_size(State(state): State<AppState>, multipart: Multipart) -> Result<Response, ApiError> {
    let up = receive(multipart).await?;
    let target_mb: f64 = up
        .fields
        .get("target_mb")
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| bad("target_mb must be a number"))?;
    let target = mb_to_bytes(target_mb).map_err(|e| bad(e.to_string()))?;
    let _turn = turn(&state).await?;
    let output = up.work.path().join(format!("output.{}", up.output_ext));
    fit::fit(&up.input, &output, &up.output_ext, target).await.map_err(failed)?;
    send_file(up.work, &output, "application/octet-stream").await
}

/// POST /api/office with fields: file, output (extension, e.g. "pdf", "xlsx", "png").
/// Office documents and PDF. Several results (PDF pages, sheets) come back as one zip.
async fn convert_file(State(state): State<AppState>, multipart: Multipart) -> Result<Response, ApiError> {
    let up = receive(multipart).await?;
    let _turn = turn(&state).await?;
    let produced = convert::convert(&up.input, &up.output_ext, up.work.path()).await.map_err(failed)?;
    if let [only] = produced.as_slice() {
        return send_file(up.work, only, mime_for(&up.output_ext)).await;
    }
    let zip = up.work.path().join("result.zip");
    let target = zip.clone();
    tokio::task::spawn_blocking(move || convert::zip_files(&produced, &target))
        .await
        .map_err(|e| internal(e.into()))?
        .map_err(internal)?;
    send_file(up.work, &zip, "application/zip").await
}

fn safe_extension(name: &str) -> Option<String> {
    let ext = std::path::Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
    if !ext.is_empty() && ext.len() <= 8 && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        Some(ext)
    } else {
        None
    }
}

fn mime_for(ext: &str) -> &'static str {
    match ext {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "txt" | "csv" => "text/plain",
        "html" => "text/html",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        _ => "application/octet-stream",
    }
}

/// Stream a result from disk. The temp folder is deleted once the last byte is sent.
async fn send_file(work: TempDir, path: &Path, mime: &'static str) -> Result<Response, ApiError> {
    let file = tokio::fs::File::open(path).await.map_err(|e| internal(e.into()))?;
    let size = file.metadata().await.map_err(|e| internal(e.into()))?.len();
    let stream = ReaderStream::new(file).map(move |chunk| {
        let _keep = &work;
        chunk
    });
    Ok(([(header::CONTENT_TYPE, mime.to_string()), (header::CONTENT_LENGTH, size.to_string())], Body::from_stream(stream))
        .into_response())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
