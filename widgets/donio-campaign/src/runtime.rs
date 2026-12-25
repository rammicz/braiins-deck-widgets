//! WASM lifecycle hooks and asynchronous Donio RSC + cover image orchestration.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use bmc_wasm_sdk::*;

use crate::config::WidgetConfig;
use crate::donio::{
    JsonLookup, RSC_REQUEST_HEADERS, extract_project_json, parse_campaign_stats,
};
use crate::render::build_ui;
use crate::state::WidgetState;

const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
const RETRY_DELAY_MS: u32 = 15_000;
// 16:9, matching the cover slot in the layout.
const COVER_DECODE_W: u32 = 480;
const COVER_DECODE_H: u32 = 270;
const COVER_SLOT: BitmapSlot = BitmapSlot::new("campaign_cover");

struct HostJson<'a>(&'a JsonDoc);

impl JsonLookup for HostJson<'_> {
    fn str_at(&self, path: &str) -> Option<String> {
        self.0.str(path)
    }

    fn i64_at(&self, path: &str) -> Option<i64> {
        self.0.i64(path)
    }

    fn len_at(&self, path: &str) -> Option<usize> {
        self.0.len(path)
    }
}

thread_local! {
    static STATE: RefCell<WidgetState> = RefCell::new(WidgetState::new(WidgetConfig::default()));
    static IN_FLIGHT: Cell<Option<FetchRequestId>> = const { Cell::new(None) };
    static COVER_FETCH: Cell<Option<FetchRequestId>> = const { Cell::new(None) };
    static COVER_DECODE_JOB: Cell<Option<ImageJobId>> = const { Cell::new(None) };
    static PENDING_COVER_URL: RefCell<Option<String>> = const { RefCell::new(None) };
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
    let target_changed = STATE.with(|s| s.borrow_mut().apply_config(next));
    if target_changed {
        cancel_cover_work(true);
        start_fetch_cycle(0);
    } else {
        maybe_fetch_cover();
    }
    request_frame();
}

fn start_fetch_cycle(delay_ms: u32) {
    if let Some(prev) = IN_FLIGHT.take() {
        let _ = net::cancel(prev);
    }

    let url = STATE.with(|s| s.borrow().config.target.url.clone());
    let req = FetchRequest::get(&url)
        .headers(RSC_REQUEST_HEADERS)
        .timeout(FETCH_TIMEOUT);

    let id = if delay_ms == 0 {
        req.send(on_campaign_response)
    } else {
        req.send_after(delay_ms, on_campaign_response)
    };

    if id.is_none() {
        log_warn!("donio-campaign: fetch request rejected by host");
    }
    IN_FLIGHT.set(id);
}

fn on_campaign_response(response: &FetchResponse) {
    if IN_FLIGHT.get() != Some(response.request_id) {
        return;
    }
    IN_FLIGHT.set(None);

    let target = STATE.with(|s| s.borrow().config.target.clone());
    let now_secs = SystemTime::now().unix_secs;

    let parsed = if response.ok() {
        extract_project_json(response.body()).and_then(|slice| {
            let doc = JsonDoc::parse(slice);
            parse_campaign_stats(&HostJson(&doc), &target, now_secs)
        })
    } else {
        log_warn!(
            "donio-campaign: fetch failed for {} (status {})",
            target.url,
            response.status
        );
        None
    };

    let next_delay_ms = if let Some(stats) = parsed {
        let delay = STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.on_stats(stats);
            st.config.refresh_interval_ms()
        });
        maybe_fetch_cover();
        delay
    } else {
        log_warn!("donio-campaign: response missing project statistics");
        STATE.with(|s| s.borrow_mut().on_failure());
        RETRY_DELAY_MS
    };

    request_frame();
    start_fetch_cycle(next_delay_ms);
}

fn cancel_cover_work(evict_slot: bool) {
    if let Some(prev) = COVER_FETCH.take() {
        let _ = net::cancel(prev);
    }
    COVER_DECODE_JOB.set(None);
    PENDING_COVER_URL.with(|u| *u.borrow_mut() = None);
    if evict_slot {
        COVER_SLOT.evict();
    }
}

fn maybe_fetch_cover() {
    let Some(url) = STATE.with(|s| s.borrow().pending_cover_url()) else {
        if STATE.with(|s| !s.borrow().config.show_cover_image) {
            cancel_cover_work(false);
        }
        return;
    };

    let already_pending = PENDING_COVER_URL.with(|u| u.borrow().as_deref() == Some(url.as_str()));
    if already_pending && (COVER_FETCH.get().is_some() || COVER_DECODE_JOB.get().is_some()) {
        return;
    }

    cancel_cover_work(false);
    PENDING_COVER_URL.with(|u| *u.borrow_mut() = Some(url.clone()));

    let id = FetchRequest::get(&url)
        .timeout(FETCH_TIMEOUT)
        .send(on_cover_response);

    if id.is_none() {
        log_warn!("donio-campaign: cover fetch rejected by host");
        PENDING_COVER_URL.with(|u| *u.borrow_mut() = None);
    }
    COVER_FETCH.set(id);
}

fn on_cover_response(response: &FetchResponse) {
    if COVER_FETCH.get() != Some(response.request_id) {
        return;
    }
    COVER_FETCH.set(None);

    let Some(url) = PENDING_COVER_URL.with(|u| u.borrow().clone()) else {
        return;
    };

    if !response.ok() || response.body().is_empty() {
        log_warn!(
            "donio-campaign: cover fetch failed (status {})",
            response.status
        );
        PENDING_COVER_URL.with(|u| *u.borrow_mut() = None);
        return;
    }

    let job = COVER_SLOT.set_fit(
        response.body(),
        COVER_DECODE_W,
        COVER_DECODE_H,
        true,
        url.as_bytes(),
        on_cover_decoded,
    );
    if job.is_none() {
        log_warn!("donio-campaign: cover decode rejected by host");
        PENDING_COVER_URL.with(|u| *u.borrow_mut() = None);
    }
    COVER_DECODE_JOB.set(job);
}

fn on_cover_decoded(job_id: ImageJobId, bitmap: Option<BitmapId>) {
    if COVER_DECODE_JOB.get() != Some(job_id) {
        return;
    }
    COVER_DECODE_JOB.set(None);

    let url = PENDING_COVER_URL.with(|u| u.borrow_mut().take());
    match (url, bitmap) {
        (Some(url), Some(bitmap_id)) => {
            STATE.with(|s| s.borrow_mut().on_cover_loaded(url, bitmap_id));
            request_frame();
        }
        _ => {
            log_warn!("donio-campaign: cover decode failed");
        }
    }
}
