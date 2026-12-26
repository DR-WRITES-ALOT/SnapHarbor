use crate::{db, sync_engine::file_kind, AppState};
use http_range::HttpRange;
use std::{
    fs::File,
    io::{self, Read, Seek},
    path::{Path, PathBuf},
};
use tauri::{
    http::{header, Method, Request, Response, StatusCode},
    AppHandle, Manager,
};

const CHUNK_LIMIT: u64 = 4 * 1024 * 1024;
const FULL_PREVIEW_LIMIT: u64 = 48 * 1024 * 1024;

pub fn indexed_path(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    let path = app
        .state::<AppState>()
        .with_db(|conn| db::media_path(conn, id))?
        .ok_or("This file is no longer in the backup index.")?;
    if !file_kind(&path.to_string_lossy()).0 {
        return Err("This record is outside the photo and video library.".into());
    }
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    if !path.is_file() {
        return Err("The backup file is unavailable.".into());
    }
    Ok(path)
}

fn content_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    match extension.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "jxl" => "image/jxl",
        "mp4" | "mov" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "3gp" => "video/3gpp",
        "3g2" => "video/3gpp2",
        "mpeg" | "mpg" => "video/mpeg",
        "mts" | "m2ts" | "ts" => "video/mp2t",
        _ => "application/octet-stream",
    }
}

pub fn respond(app: &AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let Some(id) = request
        .uri()
        .path()
        .strip_prefix('/')
        .and_then(|id| id.parse().ok())
    else {
        return error(StatusCode::NOT_FOUND);
    };
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return error(StatusCode::METHOD_NOT_ALLOWED);
    }
    let Ok(path) = indexed_path(app, id) else {
        return error(StatusCode::NOT_FOUND);
    };
    serve(&path, &request).unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR))
}

fn error(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .body(Vec::new())
        .expect("valid response")
}

fn serve(path: &Path, request: &Request<Vec<u8>>) -> io::Result<Response<Vec<u8>>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut response = Response::builder()
        .header(header::CONTENT_TYPE, content_type(path))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-cache");
    let (start, length) = if let Some(range) = request.headers().get(header::RANGE) {
        let range = range
            .to_str()
            .ok()
            .and_then(|text| HttpRange::parse(text, size).ok());
        let Some([range]) = range.as_deref() else {
            return Ok(response
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                .body(Vec::new())
                .expect("valid range error"));
        };
        let length = range.length.min(CHUNK_LIMIT);
        response = response.status(StatusCode::PARTIAL_CONTENT).header(
            header::CONTENT_RANGE,
            format!("bytes {}-{}/{size}", range.start, range.start + length - 1),
        );
        (range.start, length)
    } else {
        if request.method() != Method::HEAD && size > FULL_PREVIEW_LIMIT {
            return Ok(error(StatusCode::PAYLOAD_TOO_LARGE));
        }
        (0, size)
    };
    let mut bytes = Vec::new();
    if request.method() != Method::HEAD {
        file.seek(io::SeekFrom::Start(start))?;
        file.take(length).read_to_end(&mut bytes)?;
    }
    response
        .header(header::CONTENT_LENGTH, length)
        .header("X-Content-Type-Options", "nosniff")
        .body(bytes)
        .map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn video_preview_serves_metadata_and_seek_ranges() {
        let mut file = tempfile::Builder::new().suffix(".MP4").tempfile().unwrap();
        file.write_all(b"0123456789").unwrap();
        let head = Request::head("/1").body(Vec::new()).unwrap();
        let response = serve(file.path(), &head).unwrap();
        assert_eq!(response.headers()[header::CONTENT_TYPE], "video/mp4");
        assert_eq!(response.headers()[header::CONTENT_LENGTH], "10");
        assert!(response.body().is_empty());
        let request = Request::get("/1")
            .header(header::RANGE, "bytes=4-7")
            .body(Vec::new())
            .unwrap();
        let response = serve(file.path(), &request).unwrap();
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[header::CONTENT_RANGE], "bytes 4-7/10");
        assert_eq!(response.body(), b"4567");
    }
}
