//! WASM lifecycle hooks and asynchronous YouTube fetch + avatar decode orchestration.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use bmc_wasm_sdk::*;

use crate::config::WidgetConfig;
use crate::render::build_ui;
use crate::state::WidgetState;
use crate::youtube::{
    BROWSE_ENDPOINT, JsonLookup, REQUEST_HEADERS, RESOLVE_URL_ENDPOINT, build_browse_body,
    build_resolve_url_body, parse_browse_id, parse_channel_stats,
};

const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
const RETRY_DELAY_MS: u32 = 15_000;
const AVATAR_DECODE_PX: u32 = 160;
const AVATAR_SLOT: BitmapSlot = BitmapSlot::new("channel_avatar");

struct HostJson<'a>(&'a JsonDoc);

impl JsonLookup for HostJson<'_> {
    fn str_at(&self, path: &str) -> Option<String> {
        self.0.str(path)
    }
}

thread_local! {
    static STATE: RefCell<WidgetState> = RefCell::new(WidgetState::new(WidgetConfig::default()));
    static IN_FLIGHT: Cell<Option<FetchRequestId>> = const { Cell::new(None) };
    static AVATAR_FETCH: Cell<Option<FetchRequestId>> = const { Cell::new(None) };
    static AVATAR_DECODE_JOB: Cell<Option<ImageJobId>> = const { Cell::new(None) };
    static PENDING_AVATAR_URL: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[unsafe(no_mangle)]
pub extern "C" fn init() {
    let config = WidgetConfig::from_params(&params::current());
    STATE.with(|s| *s.borrow_mut() = WidgetState::new(config));
    start_fetch_cycle(0);
}

#[unsafe(no_mangle)]
pub extern "C" fn render(_delta_ms: u32) {
    let ws = widget_size();
    let shape = widget_viewport().shape;
    let tree = STATE.with(|s| build_ui(ws, shape, &s.borrow()));
    let _ = render_ui(ws.width, ws.height, tree);
}

#[unsafe(no_mangle)]
pub extern "C" fn on_params_update() {
    let next = WidgetConfig::from_params(&params::current());
    let handle_changed = STATE.with(|s| s.borrow_mut().apply_config(next));
    if handle_changed {
        cancel_avatar_work(true);
        start_fetch_cycle(0);
    } else {
        maybe_fetch_avatar();
    }
    request_frame();
}

/// Cancel any pending stats request and start or schedule the next fetch cycle.
fn start_fetch_cycle(delay_ms: u32) {
    if let Some(prev) = IN_FLIGHT.take() {
        let _ = net::cancel(prev);
    }

    let (handle, browse_id) = STATE.with(|s| {
        let state = s.borrow();
        (state.config.handle.clone(), state.cached_browse_id.clone())
    });

    match browse_id {
        Some(id) => send_browse(&id, delay_ms),
        None => send_resolve_url(&handle, delay_ms),
    }
}

fn send_resolve_url(handle: &str, delay_ms: u32) {
    let body = build_resolve_url_body(handle);
    let req = FetchRequest::post(RESOLVE_URL_ENDPOINT)
        .headers(REQUEST_HEADERS)
        .body(body.as_bytes())
        .timeout(FETCH_TIMEOUT);

    let id = if delay_ms == 0 {
        req.send(on_resolve_url_response)
    } else {
        req.send_after(delay_ms, on_resolve_url_response)
    };

    if id.is_none() {
        log_warn!("youtube-subscribers: resolve_url request rejected by host");
    }
    IN_FLIGHT.set(id);
}

fn on_resolve_url_response(response: &FetchResponse) {
    if IN_FLIGHT.get() != Some(response.request_id) {
        return;
    }
    IN_FLIGHT.set(None);

    let browse_id = if response.ok() {
        let doc = response.json();
        parse_browse_id(&HostJson(&doc))
    } else {
        log_warn!(
            "youtube-subscribers: resolve_url failed (status {})",
            response.status
        );
        None
    };

    if let Some(id) = browse_id {
        STATE.with(|s| s.borrow_mut().set_browse_id(id.clone()));
        send_browse(&id, 0);
    } else {
        log_warn!("youtube-subscribers: could not resolve handle to channel browseId");
        STATE.with(|s| s.borrow_mut().on_failure());
        request_frame();
        start_fetch_cycle(RETRY_DELAY_MS);
    }
}

fn send_browse(browse_id: &str, delay_ms: u32) {
    let body = build_browse_body(browse_id);
    let req = FetchRequest::post(BROWSE_ENDPOINT)
        .headers(REQUEST_HEADERS)
        .body(body.as_bytes())
        .timeout(FETCH_TIMEOUT);

    let id = if delay_ms == 0 {
        req.send(on_browse_response)
    } else {
        req.send_after(delay_ms, on_browse_response)
    };

    if id.is_none() {
        log_warn!("youtube-subscribers: browse request rejected by host");
    }
    IN_FLIGHT.set(id);
}

fn on_browse_response(response: &FetchResponse) {
    if IN_FLIGHT.get() != Some(response.request_id) {
        return;
    }
    IN_FLIGHT.set(None);

    let fallback_handle = STATE.with(|s| s.borrow().config.handle.clone());
    let stats = if response.ok() {
        let doc = response.json();
        parse_channel_stats(&HostJson(&doc), &fallback_handle)
    } else {
        log_warn!(
            "youtube-subscribers: browse failed (status {})",
            response.status
        );
        None
    };

    let next_delay_ms = if let Some(stats) = stats {
        let delay = STATE.with(|s| {
            let mut state = s.borrow_mut();
            state.on_stats(stats);
            state.config.refresh_interval_ms()
        });
        maybe_fetch_avatar();
        delay
    } else {
        log_warn!("youtube-subscribers: browse payload missing subscriber count");
        STATE.with(|s| s.borrow_mut().on_failure());
        RETRY_DELAY_MS
    };

    request_frame();
    start_fetch_cycle(next_delay_ms);
}

fn cancel_avatar_work(evict_slot: bool) {
    if let Some(prev) = AVATAR_FETCH.take() {
        let _ = net::cancel(prev);
    }
    AVATAR_DECODE_JOB.set(None);
    PENDING_AVATAR_URL.with(|u| *u.borrow_mut() = None);
    if evict_slot {
        AVATAR_SLOT.evict();
    }
}

fn maybe_fetch_avatar() {
    let Some(url) = STATE.with(|s| s.borrow().pending_avatar_url()) else {
        if STATE.with(|s| !s.borrow().config.show_channel_logo) {
            cancel_avatar_work(false);
        }
        return;
    };

    let already_pending = PENDING_AVATAR_URL.with(|u| u.borrow().as_deref() == Some(url.as_str()));
    if already_pending && (AVATAR_FETCH.get().is_some() || AVATAR_DECODE_JOB.get().is_some()) {
        return;
    }

    cancel_avatar_work(false);
    PENDING_AVATAR_URL.with(|u| *u.borrow_mut() = Some(url.clone()));

    let id = FetchRequest::get(&url)
        .timeout(FETCH_TIMEOUT)
        .send(on_avatar_response);

    if id.is_none() {
        log_warn!("youtube-subscribers: avatar fetch rejected by host");
        PENDING_AVATAR_URL.with(|u| *u.borrow_mut() = None);
    }
    AVATAR_FETCH.set(id);
}

fn on_avatar_response(response: &FetchResponse) {
    if AVATAR_FETCH.get() != Some(response.request_id) {
        return;
    }
    AVATAR_FETCH.set(None);

    let Some(url) = PENDING_AVATAR_URL.with(|u| u.borrow().clone()) else {
        return;
    };

    if !response.ok() || response.body().is_empty() {
        log_warn!(
            "youtube-subscribers: avatar fetch failed (status {})",
            response.status
        );
        PENDING_AVATAR_URL.with(|u| *u.borrow_mut() = None);
        return;
    }

    let job = AVATAR_SLOT.set_fit(
        response.body(),
        AVATAR_DECODE_PX,
        AVATAR_DECODE_PX,
        true,
        url.as_bytes(),
        on_avatar_decoded,
    );
    if job.is_none() {
        log_warn!("youtube-subscribers: avatar decode rejected by host");
        PENDING_AVATAR_URL.with(|u| *u.borrow_mut() = None);
    }
    AVATAR_DECODE_JOB.set(job);
}

fn on_avatar_decoded(job_id: ImageJobId, bitmap: Option<BitmapId>) {
    if AVATAR_DECODE_JOB.get() != Some(job_id) {
        return;
    }
    AVATAR_DECODE_JOB.set(None);

    let url = PENDING_AVATAR_URL.with(|u| u.borrow_mut().take());
    match (url, bitmap) {
        (Some(url), Some(bitmap_id)) => {
            STATE.with(|s| s.borrow_mut().on_avatar_loaded(url, bitmap_id));
            request_frame();
        }
        _ => {
            log_warn!("youtube-subscribers: avatar decode failed");
        }
    }
}
