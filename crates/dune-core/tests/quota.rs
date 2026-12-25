// Adapted from moe (crates/moe-core/src/sleep.rs), AGPL-3.0-only.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_core::quota::{
    CONTINUE_PROMPT, FALLBACK_SLEEP_SECS, WAKE_GRACE_SECS, choose_until, is_codex_plan_limit,
    is_context_limit, is_plan_limit, parse_reset,
};

fn ts(s: &str) -> i64 {
    s.parse::<jiff::Timestamp>().unwrap().as_second()
}

// 2026-12-02 15:00 UTC = 12:00 in Sao Paulo (UTC-3).
const NOW: &str = "2026-12-02T15:00:00Z";

#[test]
fn constants_match_the_spec() {
    assert_eq!(WAKE_GRACE_SECS, 60);
    assert_eq!(FALLBACK_SLEEP_SECS, 1800);
    assert_eq!(CONTINUE_PROMPT, "continue");
}

#[test]
fn an_hour_with_a_timezone_is_parsed() {
    let got = parse_reset(
        "Usage limit reached · You've hit your 5-hour limit · resets 1pm (America/Sao_Paulo)",
        ts(NOW),
        Some("UTC"),
    );
    assert_eq!(got, Some(ts("2026-12-02T16:00:00Z")));
}

#[test]
fn an_hour_without_a_timezone_uses_utc() {
    assert_eq!(
        parse_reset("resets 9pm", ts(NOW), Some("America/Sao_Paulo")),
        Some(ts("2026-12-03T00:00:00Z"))
    );
    assert_eq!(
        parse_reset("resets 9pm", ts(NOW), Some("UTC")),
        Some(ts("2026-12-02T21:00:00Z"))
    );
    assert_eq!(
        parse_reset("resets 9pm", ts(NOW), None),
        Some(ts("2026-12-02T21:00:00Z"))
    );
}

#[test]
fn minutes_and_another_zone_are_parsed() {
    assert_eq!(
        parse_reset("resets 1:30pm (Europe/London)", ts(NOW), Some("UTC")),
        Some(ts("2026-12-03T13:30:00Z"))
    );
    assert_eq!(
        parse_reset("resets 4:30pm (Europe/London)", ts(NOW), Some("UTC")),
        Some(ts("2026-12-02T16:30:00Z"))
    );
}

#[test]
fn a_past_time_rolls_over_to_the_next_day() {
    assert_eq!(
        parse_reset("resets 11am (America/Sao_Paulo)", ts(NOW), None),
        Some(ts("2026-12-03T14:00:00Z"))
    );
    assert_eq!(
        parse_reset("resets 12pm (America/Sao_Paulo)", ts(NOW), None),
        Some(ts("2026-12-03T15:00:00Z"))
    );
    assert_eq!(
        parse_reset("resets 12am (UTC)", ts(NOW), None),
        Some(ts("2026-12-03T00:00:00Z"))
    );
}

#[test]
fn an_explicit_date_rolls_over_the_year() {
    assert_eq!(
        parse_reset("resets Dec 3, 9am (Europe/London)", ts(NOW), None),
        Some(ts("2026-12-03T09:00:00Z"))
    );
    assert_eq!(
        parse_reset("resets Jan 5, 9am (UTC)", ts(NOW), None),
        Some(ts("2027-01-05T09:00:00Z"))
    );
    assert_eq!(
        parse_reset("resets Dec 2, 9am (UTC)", ts(NOW), None),
        Some(ts("2027-12-02T09:00:00Z"))
    );
}

#[test]
fn twenty_four_hour_times_and_garbage() {
    assert_eq!(
        parse_reset("resets 13:00 (UTC)", ts(NOW), None),
        Some(ts("2026-12-03T13:00:00Z"))
    );
    assert_eq!(parse_reset("no reset here", ts(NOW), None), None);
    assert_eq!(parse_reset("resets soon", ts(NOW), None), None);
    assert_eq!(parse_reset("resets 13pm", ts(NOW), None), None);
    assert_eq!(
        parse_reset("resets 9pm (Mars/Base)", ts(NOW), Some("UTC")),
        Some(ts("2026-12-02T21:00:00Z"))
    );
}

#[test]
fn a_codex_local_time_and_the_reset_minute() {
    let msg = "You’ve hit your usage limit. Upgrade to Pro or try again at 7:08 PM.";
    let sp = Some("America/Sao_Paulo");
    assert_eq!(
        parse_reset(msg, ts(NOW), sp),
        Some(ts("2026-12-02T22:08:00Z"))
    );
    let reset_minute = ts("2026-12-02T22:08:48Z");
    assert_eq!(parse_reset(msg, reset_minute, sp), Some(reset_minute + 1));
    let delayed = ts("2026-12-02T22:09:10Z");
    assert_eq!(parse_reset(msg, delayed, sp), Some(delayed + 1));
    assert!(!is_codex_plan_limit("Context limit reached"));
    assert_eq!(
        parse_reset(msg, ts("2026-12-03T01:00:00Z"), sp),
        Some(ts("2026-12-03T22:08:00Z"))
    );
    assert_eq!(
        parse_reset(
            "Too many requests, try again at 7:08 PM.",
            ts(NOW),
            Some("UTC")
        ),
        None
    );
    assert_eq!(
        parse_reset(
            "Codex usage limit: try again at Feb 30, 7:08 PM.",
            ts(NOW),
            Some("UTC")
        ),
        None
    );
}

#[test]
fn text_beats_exact_beats_the_fallback() {
    assert_eq!(choose_until(Some(500), Some(400), 100), 400);
    assert_eq!(choose_until(Some(500), None, 100), 500);
    assert_eq!(choose_until(None, Some(400), 100), 400);
    assert_eq!(choose_until(Some(50), Some(400), 100), 400);
    assert_eq!(choose_until(Some(500), Some(50), 100), 500);
    assert_eq!(choose_until(None, None, 100), 100 + FALLBACK_SLEEP_SECS);
}

#[test]
fn only_plan_limits_sleep() {
    assert!(is_plan_limit(
        "Usage limit reached · You've hit your 5-hour limit"
    ));
    assert!(is_plan_limit("You've hit your limit"));
    assert!(is_plan_limit("usage limit"));
    assert!(!is_plan_limit("overloaded"));
    assert!(!is_plan_limit("API Error: 529 overloaded_error"));
    assert!(!is_plan_limit("429 Too Many Requests"));
    assert!(!is_plan_limit("rate limit"));
}

#[test]
fn a_prompt_too_long_is_a_context_limit_not_a_plan_limit() {
    let e = "Prompt is too long · the request is ~1142937 tokens (limit 1000000) but this conversation is only ~629969 tokens";
    assert!(is_context_limit(e));
    assert!(!is_plan_limit(e));
    assert!(!is_context_limit("You've hit your 5-hour limit"));
}

#[test]
fn a_time_in_the_spring_forward_gap_lands_after_the_gap() {
    // 2027-03-14 02:30 does not exist in New York; the clock jumps to 03:30 EDT.
    let now = ts("2027-03-13T22:00:00Z");
    assert_eq!(
        parse_reset("resets 2:30am (America/New_York)", now, None),
        Some(ts("2027-03-14T07:30:00Z"))
    );
}

#[test]
fn a_repeated_fall_back_hour_takes_the_first_occurrence() {
    // 2027-11-07 01:30 happens twice in New York; the first is EDT (UTC-4).
    let now = ts("2027-11-06T20:00:00Z");
    assert_eq!(
        parse_reset("resets 1:30am (America/New_York)", now, None),
        Some(ts("2027-11-07T05:30:00Z"))
    );
}

#[test]
fn feb_29_in_a_non_leap_year_is_unparsed() {
    assert_eq!(parse_reset("resets Feb 29, 9am (UTC)", ts(NOW), None), None);
}
