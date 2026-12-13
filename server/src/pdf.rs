//! Export as PDF for the web client (F095). The server typesets a note that the user can read,
//! with the attachments that the note refers to, and gives the PDF. The apps of the Mac and the
//! command-line tool make the PDF on the device with the same crate.

use crate::app::AppState;
use crate::oauth::bearer;
use crate::store::now_ms;
use crate::sync::{blocking, lock, parse_note, readable, refuse};
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

pub fn routes() -> Router<AppState> {
    Router::new().route("/v1/sync/notes/{id}/pdf", get(pdf))
}

/// The PDF of a note that the user owns or that a user shares with the user.
async fn pdf(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = readable(&state, &b.user, note)?;
        let store = state.stores.get(&owner)?;
        let s = lock(&store);
        let mut attachment = |h: &str| -> Option<Vec<u8>> {
            let (blob, _) = state.store.attachment(&owner, h).ok().flatten()?;
            state.store.get_blob(&blob).ok().flatten()
        };
        chaoz_pdf::note_pdf(&s, note, &mut attachment, now_ms() as u64).map_err(|e| match e {
            chaoz_pdf::Error::Store(e) => e.into(),
            e => {
                eprintln!("chaoz-server: pdf: {e}");
                refuse(StatusCode::UNPROCESSABLE_ENTITY, "pdf_failed", "the PDF could not be made")
            }
        })
    })
    .await;
    match result {
        Ok(bytes) => {
            let mut res = bytes.into_response();
            let h = res.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/pdf"));
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            res
        }
        Err(r) => r.into_response(),
    }
}
