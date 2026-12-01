//! WASM lifecycle hooks, touch cycling, and asynchronous GitHub issue + avatar fetching.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use bmc_wasm_sdk::*;

use crate::config::WidgetConfig;
use crate::github::{JsonLookup, build_headers, build_search_url, parse_trending_issues};
use crate::render::{CYCLE_TOUCH_KEY, build_ui};
use crate::state::WidgetState;

const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
const RETRY_DELAY_MS: u32 = 30_000;
const AVATAR_DECODE_PX: u32 = 160;
const AVATAR_SLOT: BitmapSlot = BitmapSlot::new("gh_author_avatar");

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
pub extern "C" fn on_touch() {
    request_frame();
}

#[unsafe(no_mangle)]
pub extern "C" fn render(_delta_ms: u32) {
    let ws = widget_size();
    let shape = widget_viewport().shape;
    let tree = STATE.with(|s| build_ui(ws, shape, &s.borrow()));
    let result = render_ui(ws.width, ws.height, tree);

    if result.clicks.contains_key(CYCLE_TOUCH_KEY) {
        let cycled = STATE.with(|s| s.borrow_mut().cycle_next());
        if cycled {
            cancel_avatar_work(true);
            maybe_fetch_avatar();
            request_frame();
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_params_update() {
    let next = WidgetConfig::from_params(&params::current());
    let query_changed = STATE.with(|s| s.borrow_mut().apply_config(next));
    if query_changed {
        cancel_avatar_work(true);
        start_fetch_cycle(0);
    } else {
        maybe_fetch_avatar();
    }
    request_frame();
}

fn start_fetch_cycle(delay_ms: u32) {
    if let Some(prev) = IN_FLIGHT.take() {
        let _ = net::cancel(prev);
    }

    let cfg = STATE.with(|s| s.borrow().config.clone());
    let now_secs = SystemTime::now().unix_secs;
    let url = build_search_url(&cfg, now_secs);
    let headers = build_headers(&cfg.github_token);

    let req = FetchRequest::get(&url)
        .headers(&headers)
        .timeout(FETCH_TIMEOUT);
    let id = if delay_ms == 0 {
        req.send(on_issues_response)
    } else {
        req.send_after(delay_ms, on_issues_response)
    };
    IN_FLIGHT.set(id);
}

fn on_issues_response(response: &FetchResponse) {
    if IN_FLIGHT.get() != Some(response.request_id) {
        return;
    }
    IN_FLIGHT.set(None);

    let next_delay = if response.ok() {
        let doc = response.json();
        let issues = parse_trending_issues(&HostJson(&doc));
        let delay = STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.on_issues(issues);
            st.config.refresh_interval_ms()
        });
        maybe_fetch_avatar();
        delay
    } else {
        log_warn!(
            "github-trending-issue: GitHub Search API failed (status {})",
            response.status
        );
        STATE.with(|s| s.borrow_mut().on_failure());
        RETRY_DELAY_MS
    };

    request_frame();
    start_fetch_cycle(next_delay);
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
        if STATE.with(|s| !s.borrow().config.show_avatar) {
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
    if let (Some(url), Some(bitmap_id)) = (url, bitmap) {
        STATE.with(|s| s.borrow_mut().on_avatar_loaded(url, bitmap_id));
        request_frame();
    }
}
