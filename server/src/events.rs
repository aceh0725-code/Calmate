//! Live updates while the app is open (SSE). Each change sends the id of the
//! user whose diary changed; a stream passes it on only to that user and their
//! friends, and the app reloads the day it shows. Web Push covers closed apps.

use std::convert::Infallible;

use axum::extract::State;
use axum::response::IntoResponse;
use axum::response::sse::{Event, KeepAlive, Sse};
use tokio::sync::broadcast::error::RecvError;

use crate::auth::User;
use crate::{AppState, friends};

/// A diary of `owner` changed.
pub(crate) fn changed(st: &AppState, owner: i64) {
    let _ = st.0.events.send(owner); // nobody listening is fine
}

pub(crate) async fn stream(State(st): State<AppState>, User(uid): User) -> impl IntoResponse {
    let rx = st.0.events.subscribe();
    let events = futures_util::stream::unfold((st, rx), move |(st, mut rx)| async move {
        loop {
            let owner = match rx.recv().await {
                Ok(owner) => owner,
                // Missed some: "0" tells the app to reload whatever it shows.
                Err(RecvError::Lagged(_)) => 0,
                Err(RecvError::Closed) => return None,
            };
            let mine = owner == 0 || owner == uid || friends::are_friends(&st.db(), uid, owner).unwrap_or(false);
            if mine {
                return Some((Ok::<_, Infallible>(Event::default().data(owner.to_string())), (st, rx)));
            }
        }
    });
    // A reverse proxy (Synology nginx) must not hold the stream back.
    ([("x-accel-buffering", "no")], Sse::new(events).keep_alive(KeepAlive::default()))
}
