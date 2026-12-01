//! WASM lifecycle hooks and zero-fuel-overhead hybrid OpenRouter model fetching.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use bmc_wasm_sdk::*;
use deck_charts::format_utc_date;
use openrouter::{
    JsonQuery, RANKINGS_RSC_HEADERS, RANKINGS_RSC_URL, build_auth_headers,
    build_rankings_daily_url, extract_model_links_json, extract_models_data_json,
    parse_models_from_query, parse_rankings_daily_from_query,
};

use crate::config::WidgetConfig;
use crate::render::build_ui;
use crate::state::WidgetState;

const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY_DELAY_MS: u32 = 30_000;
const KV_HISTORY_KEY: &str = "openrouter_top_model_history";

struct HostJson<'a>(&'a JsonDoc);

impl JsonQuery for HostJson<'_> {
    fn str_at(&self, ptr: &str) -> Option<String> {
        self.0.str(ptr)
    }

    fn u128_at(&self, ptr: &str) -> Option<u128> {
        if let Some(n) = self.0.i64(ptr)
            && n >= 0
        {
            return Some(n as u128);
        }
        self.0.str(ptr)?.trim().parse::<u128>().ok()
    }

    fn len_at(&self, ptr: &str) -> Option<usize> {
        self.0.len(ptr)
    }
}

thread_local! {
    static STATE: RefCell<WidgetState> = RefCell::new(WidgetState::new(WidgetConfig::default()));
    static IN_FLIGHT: Cell<Option<FetchRequestId>> = const { Cell::new(None) };
}

#[unsafe(no_mangle)]
pub extern "C" fn init() {
    let config = WidgetConfig::from_params(&params::current());
    let mut state = WidgetState::new(config);
    if let Some(saved) = kv::get_string(KV_HISTORY_KEY) {
        state.restore_history(&saved);
    }
    STATE.with(|s| *s.borrow_mut() = state);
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
    let refetch = STATE.with(|s| s.borrow_mut().apply_config(next));
    if refetch {
        start_fetch_cycle(0);
    }
    request_frame();
}

#[unsafe(no_mangle)]
pub extern "C" fn unload() {
    persist_history();
}

fn persist_history() {
    let encoded = STATE.with(|s| s.borrow().history.encode());
    kv::set(KV_HISTORY_KEY, encoded.as_bytes());
}

fn start_fetch_cycle(delay_ms: u32) {
    if let Some(prev) = IN_FLIGHT.take() {
        let _ = net::cancel(prev);
    }

    let (api_key, history_days) = STATE.with(|s| {
        let st = s.borrow();
        (st.config.api_key.clone(), st.config.history_days)
    });

    if !api_key.is_empty() {
        send_data_api_request(&api_key, history_days, delay_ms);
    } else {
        send_public_rsc_request(delay_ms);
    }
}

fn send_data_api_request(api_key: &str, history_days: i32, delay_ms: u32) {
    let now_secs = SystemTime::now().unix_secs;
    let end_date = format_utc_date(now_secs);
    let start_date = format_utc_date(now_secs.saturating_sub(i64::from(history_days) * 86_400));
    let url = build_rankings_daily_url(&start_date, &end_date);
    let headers = build_auth_headers(api_key);

    let req = FetchRequest::get(&url)
        .headers(&headers)
        .timeout(FETCH_TIMEOUT);
    let id = if delay_ms == 0 {
        req.send(on_data_api_response)
    } else {
        req.send_after(delay_ms, on_data_api_response)
    };
    IN_FLIGHT.set(id);
}

fn on_data_api_response(response: &FetchResponse) {
    if IN_FLIGHT.get() != Some(response.request_id) {
        return;
    }
    IN_FLIGHT.set(None);

    let parsed = if response.ok() {
        let doc = response.json();
        parse_rankings_daily_from_query(&HostJson(&doc))
    } else {
        log_warn!(
            "openrouter-top-model: Data API returned {}, falling back to public rankings",
            response.status
        );
        None
    };

    if let Some(lb) = parsed {
        let now_secs = SystemTime::now().unix_secs;
        let delay = STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.on_leaderboard(lb, now_secs);
            st.config.refresh_interval_ms()
        });
        persist_history();
        request_frame();
        start_fetch_cycle(delay);
    } else {
        send_public_rsc_request(0);
    }
}

fn send_public_rsc_request(delay_ms: u32) {
    let req = FetchRequest::get(RANKINGS_RSC_URL)
        .headers(RANKINGS_RSC_HEADERS)
        .timeout(FETCH_TIMEOUT);
    let id = if delay_ms == 0 {
        req.send(on_public_rsc_response)
    } else {
        req.send_after(delay_ms, on_public_rsc_response)
    };
    IN_FLIGHT.set(id);
}

fn on_public_rsc_response(response: &FetchResponse) {
    if IN_FLIGHT.get() != Some(response.request_id) {
        return;
    }
    IN_FLIGHT.set(None);

    let parsed = if response.ok() {
        let body = response.body();
        extract_models_data_json(body).and_then(|models_slice| {
            let models_doc = JsonDoc::parse(models_slice);
            let links_doc = extract_model_links_json(body).map(JsonDoc::parse);
            let links_q = links_doc.as_ref().map(HostJson);
            parse_models_from_query(&HostJson(&models_doc), links_q.as_ref())
        })
    } else {
        log_warn!(
            "openrouter-top-model: public rankings fetch failed (status {})",
            response.status
        );
        None
    };

    let next_delay = if let Some(lb) = parsed {
        let now_secs = SystemTime::now().unix_secs;
        let delay = STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.on_leaderboard(lb, now_secs);
            st.config.refresh_interval_ms()
        });
        persist_history();
        delay
    } else {
        log_warn!("openrouter-top-model: failed to parse model rankings");
        STATE.with(|s| s.borrow_mut().on_failure());
        RETRY_DELAY_MS
    };

    request_frame();
    start_fetch_cycle(next_delay);
}
