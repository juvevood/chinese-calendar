use crate::data::subscription::{ImportedEvent, SubscriptionRepo};
use crate::error::{AppError, Result};
use rusqlite::Connection;
use std::time::Instant;

/// Object-safe trait for HTTP GET with optional `If-None-Match`. Bounded by
/// `Send + Sync` because `App::trigger_fetch` moves a `Box<dyn HttpFetch>`
/// into a worker thread.
pub trait HttpFetch: Send + Sync {
    fn get(&self, url: &str, etag: Option<&str>) -> Result<HttpResponse>;
}

/// Response of an HTTP GET against an iCal feed.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub body: String,
    pub etag: Option<String>,
    pub not_modified: bool,
}

/// Outcome of a `fetch_and_replace` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchStats {
    pub total: usize,
    pub inserted: usize,
    pub skipped: usize,
    pub duration_ms: u64,
}

/// Default `HttpFetch` impl backed by the `ureq` crate. Translates HTTP 304
/// into `HttpResponse { not_modified: true, .. }`.
pub struct UreqHttpFetch;

impl HttpFetch for UreqHttpFetch {
    fn get(&self, url: &str, etag: Option<&str>) -> Result<HttpResponse> {
        let mut req = ureq::get(url);
        if let Some(e) = etag {
            req = req.set("If-None-Match", e);
        }
        match req.call() {
            Ok(resp) => {
                let etag = resp.header("ETag").map(|s| s.to_string());
                let body = resp.into_string().map_err(AppError::Io)?;
                Ok(HttpResponse {
                    body,
                    etag,
                    not_modified: false,
                })
            }
            Err(ureq::Error::Status(304, resp)) => {
                let etag = resp.header("ETag").map(|s| s.to_string());
                Ok(HttpResponse {
                    body: String::new(),
                    etag,
                    not_modified: true,
                })
            }
            Err(e) => Err(AppError::Http(e)),
        }
    }
}

/// Fetches the URL, parses events, and replaces the subscription's imported
/// events in a single pass. On 304 we update only the fetch timestamp and
/// leave the existing imported events untouched.
pub fn fetch_and_replace(
    http: Box<dyn HttpFetch>,
    conn: &Connection,
    sub_id: i64,
    url: &str,
    current_etag: Option<&str>,
) -> Result<FetchStats> {
    let start = Instant::now();
    let resp = http.get(url, current_etag)?;
    let repo = SubscriptionRepo::new(conn);
    let now = chrono::Utc::now().timestamp();

    if resp.not_modified {
        // 304: keep the etag we already had, refresh the timestamp.
        repo.update_fetch_meta(sub_id, now, current_etag)?;
        return Ok(FetchStats {
            total: 0,
            inserted: 0,
            skipped: 0,
            duration_ms: start.elapsed().as_millis() as u64,
        });
    }

    let events: Vec<ImportedEvent> = crate::ics::parser::parse_ics(&resp.body)?;
    let total = events.len();
    let inserted = repo.replace_imported(sub_id, &events)?;
    repo.update_fetch_meta(sub_id, now, resp.etag.as_deref())?;
    Ok(FetchStats {
        total,
        inserted,
        skipped: 0,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}