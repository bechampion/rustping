use std::io::Write;
use std::process::Command;
use std::time::{Duration, Instant};

fn colour(ms: Option<f64>) -> &'static str {
    match ms {
        None => "\x1b[38;2;243;139;168m", // red: lost
        Some(m) if m < 20.0 => "\x1b[38;2;166;227;161m",
        Some(m) if m < 60.0 => "\x1b[38;2;249;226;175m",
        Some(m) if m < 150.0 => "\x1b[38;2;250;179;135m",
        Some(_) => "\x1b[38;2;235;160;172m",
    }
}

fn ping(host: &str) -> Option<f64> {
    let o = Command::new("ping").args(["-c", "1", "-W", "1", host]).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout);
    let t = s.split("time=").nth(1)?;
    t.split_whitespace().next()?.parse().ok()
}

fn main() {
    let host = std::env::args().nth(1).unwrap_or_else(|| "192.168.0.249".into());
    let width: usize = std::env::args().nth(2).and_then(|w| w.parse().ok()).unwrap_or(40);
    let mut hist: Vec<Option<f64>> = Vec::new();
    let (mut sent, mut lost) = (0u32, 0u32);
    loop {
        let t0 = Instant::now();
        let r = ping(&host);
        sent += 1;
        if r.is_none() { lost += 1; }
        hist.push(r);
        if hist.len() > width { hist.remove(0); }
        let mut line = String::from("\r\x1b[K");
        for h in &hist {
            line += colour(*h);
            line += if h.is_some() { "█" } else { "▒" };
        }
        line += "\x1b[0m ";
        match r {
            Some(m) => line += &format!("{:.0} ms", m),
            None => line += "lost",
        }
        line += &format!("  {:.0}% loss ({}/{})", 100.0 * lost as f64 / sent as f64, lost, sent);
        print!("{}", line);
        std::io::stdout().flush().ok();
        let el = t0.elapsed();
        if el < Duration::from_secs(1) { std::thread::sleep(Duration::from_secs(1) - el); }
    }
}
