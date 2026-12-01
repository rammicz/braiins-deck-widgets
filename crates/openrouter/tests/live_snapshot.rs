//! Optional live-snapshot integration test (skipped in offline `cargo test`).
//! Run with: `OPENROUTER_RSC_PATH=/path/to/rsc.txt cargo test -p openrouter -- --ignored --nocapture`

use openrouter::{AgentFilter, TimeWindow, parse_apps_from_rsc, parse_models_from_rsc};

#[test]
#[ignore = "requires OPENROUTER_RSC_PATH pointing to a captured https://openrouter.ai/rankings (RSC: 1) body"]
fn parses_live_openrouter_rankings_snapshot() {
    let path = std::env::var("OPENROUTER_RSC_PATH").expect("set OPENROUTER_RSC_PATH");
    let body = std::fs::read_to_string(&path).expect("read snapshot");

    let models = parse_models_from_rsc(&body).expect("parse_models_from_rsc returned None");
    assert!(models.top_models.len() >= 5, "expected at least 5 models");
    let top_model = models.leader().unwrap();
    println!(
        "LIVE TOP MODEL: {} ({}) = {} tokens",
        top_model.display_name, top_model.author, top_model.total_tokens
    );

    let agents = parse_apps_from_rsc(&body, TimeWindow::Week, AgentFilter::AgentsOnly)
        .expect("parse_apps_from_rsc returned None");
    assert!(agents.top_apps.len() >= 3, "expected at least 3 agents");
    let top_agent = agents.leader().unwrap();
    println!(
        "LIVE TOP AGENT (7D): {} = {} tokens, pace_trend={:?}%, pace_pts={}",
        top_agent.title,
        top_agent.total_tokens,
        top_agent.pace_trend_pct(),
        top_agent.pace_baseline_series().len()
    );
}
