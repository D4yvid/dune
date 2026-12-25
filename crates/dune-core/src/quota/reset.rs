// Adapted from moe (crates/moe-core/src/sleep.rs), AGPL-3.0-only.

//! Reads the reset moment out of a plan-limit message.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

use super::{WAKE_GRACE_SECS, is_codex_plan_limit};

fn zone(name: Option<&str>) -> TimeZone {
    name.and_then(|n| TimeZone::get(n).ok())
        .unwrap_or(TimeZone::UTC)
}

fn month(word: &str) -> Option<i8> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let w = word.get(..3)?.to_ascii_lowercase();
    let index = MONTHS.iter().position(|m| *m == w)?;

    i8::try_from(index + 1).ok()
}

/// `1pm`, `1:30pm`, `9 PM`, `13:00` to (hour, minute).
fn clock_time(s: &str) -> Option<(i8, i8)> {
    let s = s.trim().to_ascii_lowercase();
    let (body, pm) = match (s.strip_suffix("pm"), s.strip_suffix("am")) {
        (Some(b), _) => (b.trim(), Some(true)),
        (_, Some(b)) => (b.trim(), Some(false)),
        _ => (s.as_str(), None),
    };
    let (h, m) = body.split_once(':').unwrap_or((body, "0"));
    let h: i8 = h.trim().parse().ok()?;
    let m: i8 = m.trim().parse().ok()?;

    if !(0..60).contains(&m) {
        return None;
    }

    let hour = match pm {
        Some(pm) if (1..=12).contains(&h) => h % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None if (0..24).contains(&h) => h,
        None => return None,
    };

    Some((hour, m))
}

/// Splits `resets Dec 3, 9am (Europe/London)` after the marker into the time text and the zone.
fn split_zone(rest: &str) -> (&str, Option<&str>) {
    match rest.split_once('(') {
        Some((w, t)) => (w.trim(), t.split(')').next().map(str::trim)),
        None => (rest, None),
    }
}

/// An explicit `Dec 3` day: this year's, or next year's when it has passed.
fn dated(day: &str, now: i64, now_z: &Zoned, at: &dyn Fn(Date) -> Option<Zoned>) -> Option<Zoned> {
    let (mo, dd) = day.split_once(' ')?;
    let mo = month(mo)?;
    let dd: i8 = dd.trim().parse().ok()?;
    let year = now_z.year();
    let this_year = at(Date::new(year, mo, dd).ok()?)?;

    if this_year.timestamp().as_second() >= now {
        return Some(this_year);
    }

    at(Date::new(year.checked_add(1)?, mo, dd).ok()?)
}

/// Reads the reset moment (unix seconds) out of a plan-limit message, for example
/// `You've hit your 5-hour limit · resets 1pm (America/Sao_Paulo)`, `resets 9pm` or
/// `resets Dec 3, 9am (Europe/London)`. A time without a date is the next such time after
/// `now`; a missing or unknown zone means `local` (a zone name; `None` is UTC). Codex's
/// `try again at 7:08 PM` is read the same way.
pub fn parse_reset(text: &str, now: i64, local: Option<&str>) -> Option<i64> {
    let lower = text.to_ascii_lowercase();
    let codex_hint = is_codex_plan_limit(text) && lower.contains("try again at ");
    let marker = if codex_hint {
        "try again at "
    } else {
        "resets"
    };
    let rest = text.get(lower.find(marker)? + marker.len()..)?.trim();
    let (when, tz) = split_zone(rest);
    let tz = tz
        .and_then(|n| TimeZone::get(n).ok())
        .unwrap_or_else(|| zone(local));
    let (day, time) = match when.split_once(',') {
        Some((d, t)) => (Some(d.trim()), t),
        None => (None, when),
    };
    let (h, m) = clock_time(time.trim_end_matches(['.', ' ']))?;
    let now_z = Timestamp::from_second(now).ok()?.to_zoned(tz.clone());
    let at = |d: Date| d.at(h, m, 0, 0).to_zoned(tz.clone()).ok();

    if let Some(d) = day {
        return Some(dated(d, now, &now_z, &at)?.timestamp().as_second());
    }

    let today = at(now_z.date())?.timestamp().as_second();

    if today > now {
        return Some(today);
    }

    if codex_hint && now - today < 2 * WAKE_GRACE_SECS {
        // The first minute covers clock rounding, the second covers reset propagation.
        return Some(now + 1);
    }

    Some(at(now_z.date().tomorrow().ok()?)?.timestamp().as_second())
}
