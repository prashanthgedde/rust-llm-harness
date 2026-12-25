# Time vs duration

> `Instant` answers **"how long?"** — `chrono` answers **"when?"**

## `std::time::Instant` — monotonic clock

- Counts forward; unaffected by clock changes (NTP, timezone, manual).
- Only gives **elapsed** time (`started.elapsed()`), no calendar date.
- Use for measuring durations.

## `chrono::Utc::now()` / `Local::now()` — wall clock

- Gives a calendar date/time with timezone, e.g. `2026-12-25 05:30:16 +05:30 IST`.
- Can go backwards (NTP) or jump.
- Use for timestamps / telling the model the date.

## In this codebase

| Use | Type |
|---|---|
| `request took 3.21s` | `Instant::now()` / `.elapsed()` |
| `get_current_time` / `datetime::now_in_zone` | `chrono` + `chrono-tz` |

## Why

Measuring the 210s request with two wall-clock reads could go negative or
wrong if the clock adjusts mid-request. `Instant` is guaranteed monotonic.

## Gotcha we hit

The model got the weekday wrong when we only sent a date string. Put the
weekday, offset and zone explicitly in the time (`%A %Y-%m-%d %H:%M:%S %:z %Z`)
— don't make the model compute it.
