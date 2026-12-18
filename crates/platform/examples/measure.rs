//! Dev tool: real vs requested speed with the real OS timer. No input is sent.
//!
//!     cargo run -p clicker-platform --release --example measure
//!
//! Environment: `CPS_WINDOW_SECS` (default 10), `CPS_RATES` (comma list),
//! `CLICKER_TIMER_SPIN_US` (Windows end-of-sleep spin, default 60).
//! Exits with status 1 if fixed timing misses by `CPS_MAX_ERROR` percent
//! (default 1) or more.

fn main() {
    let window: f64 = std::env::var("CPS_WINDOW_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let rates: Vec<f64> = std::env::var("CPS_RATES")
        .ok()
        .map(|v| v.split(',').filter_map(|r| r.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![10.0, 50.0, 100.0, 250.0, 500.0, 1000.0]);
    let _priority = clicker_platform::ClickPriority::enter();

    println!("window {window} s per run, no input is sent\n");
    println!(
        "{:>8} {:>7} {:>10} {:>9} {:>11} {:>11} {:>7}",
        "request", "random", "measured", "error", "late p50", "late p99", "cpu"
    );
    let us = |v: Option<f64>| v.map_or("-".to_string(), |v| format!("{v:.0}us"));
    let mut worst_fixed: f64 = 0.0;
    for randomize in [None, Some(35.0)] {
        for &rate in &rates {
            let r = clicker_platform::bench::measure(rate, randomize, window);
            if randomize.is_none() {
                worst_fixed = worst_fixed.max(r.error_percent.abs());
            }
            println!(
                "{:>8.0} {:>7} {:>10.3} {:>8.3}% {:>11} {:>11} {:>6.1}%",
                rate,
                randomize.map_or("off".to_string(), |p| format!("{p:.0}%")),
                r.measured,
                r.error_percent,
                us(r.late_p50_us),
                us(r.late_p99_us),
                r.cpu_percent
            );
        }
    }
    let max_error: f64 = std::env::var("CPS_MAX_ERROR").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    println!("\nworst error with fixed timing: {worst_fixed:.4}% (target < {max_error}%)");
    if worst_fixed >= max_error {
        std::process::exit(1);
    }
}
