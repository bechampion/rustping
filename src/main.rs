use std::io::Write;
use std::process::Command;
use std::time::{Duration, Instant};

const VER: &str = env!("CARGO_PKG_VERSION");
const DIM: &str = "\x1b[38;2;88;91;112m";
const TXT: &str = "\x1b[38;2;205;214;244m";
const LAB: &str = "\x1b[38;2;203;166;247m";
const RST: &str = "\x1b[0m";

fn rgb(ms: Option<f64>) -> (u8, u8, u8) {
    match ms {
        None => (255, 70, 110),
        Some(m) if m < 5.0 => (60, 255, 225),   // teal
        Some(m) if m < 20.0 => (90, 255, 120),  // green
        Some(m) if m < 60.0 => (255, 230, 60),  // yellow
        Some(m) if m < 150.0 => (255, 140, 40), // peach
        Some(_) => (255, 70, 110),              // red
    }
}

// block height grows with latency (log-ish scale)
// fade towards the dark base colour with age (i = 0 newest)
fn col(ms: Option<f64>, i: usize, n: usize) -> String {
    let (r, g, b) = rgb(ms);
    let k = 1.0 - 0.4 * (i as f64 / n.max(1) as f64);
    let m = |c: u8, base: f64| (base + (c as f64 - base) * k) as u8;
    format!("\x1b[38;2;{};{};{}m", m(r, 30.0), m(g, 30.0), m(b, 46.0))
}

// shade texture by latency band
fn shade(ms: Option<f64>) -> char {
    match ms { None => '⣿', Some(m) if m < 5.0 => '⣀', Some(m) if m < 20.0 => '⣤', Some(m) if m < 60.0 => '⣶', Some(_) => '⣿' }
}

fn glyph(ms: Option<f64>) -> char {
    const G: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    match ms {
        None => '█',
        Some(m) => {
            let i = if m < 5.0 { 0 } else if m < 10.0 { 1 } else if m < 20.0 { 2 }
                else if m < 40.0 { 3 } else if m < 80.0 { 4 } else if m < 160.0 { 5 }
                else if m < 320.0 { 6 } else { 7 };
            G[i]
        }
    }
}

fn ping(host: &str, wait: f64) -> Option<f64> {
    let w = format!("{:.2}", wait);
    let o = Command::new("ping").args(["-c", "1", "-W", &w, host]).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout);
    s.split("time=").nth(1)?.split_whitespace().next()?.parse().ok()
}

// (iface, src ip, gateway)
fn route(host: &str) -> (String, String, String) {
    let o = Command::new("ip").args(["-o", "route", "get", host]).output().ok();
    let s = o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let t: Vec<&str> = s.split_whitespace().collect();
    let f = |k: &str| t.iter().position(|x| *x == k).and_then(|i| t.get(i + 1)).map(|x| x.to_string());
    (f("dev").unwrap_or("?".into()), f("src").unwrap_or("?".into()), f("via").unwrap_or("direct".into()))
}

fn cols() -> usize {
    Command::new("sh").args(["-c", "stty size </dev/tty 2>/dev/null"]).output().ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().nth(1).and_then(|c| c.parse().ok()))
        .or_else(|| std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()))
        .unwrap_or(80)
}

fn main() {
    let mut host = "192.168.0.249".to_string();
    let mut width: usize = 0; // 0 = auto (fill terminal)
    let mut every = 1.0f64;
    let mut pos = 0;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-f" | "--fast" => every = 0.2,
            "-i" => every = args.next().and_then(|v| v.parse().ok()).unwrap_or(1.0f64).max(0.05),
            _ => { if pos == 0 { host = a } else if let Ok(w) = a.parse() { width = w }; pos += 1; }
        }
    }
    let auto = width == 0;
    let wait = every.max(0.3).min(1.0);
    let mut hist: Vec<Option<f64>> = Vec::new();
    let (mut sent, mut lost) = (0u32, 0u32);
    let (mut mn, mut mx, mut sum, mut got) = (f64::MAX, 0.0f64, 0.0f64, 0u32);
    let mut prev: Option<f64> = None;
    let mut jit = 0.0f64;
    let started = Instant::now();
    let mut rt = route(&host);
    const N: usize = 6;
    print!("{}", "\n".repeat(N - 1));
    loop {
        let t0 = Instant::now();
        let tc = cols();
        let up = started.elapsed().as_secs();
        let t5: String = format!("myping v{} every {}s  up {:>2}m{:02}s  <5 teal · <20 green · <60 yellow · <150 peach · else red · █ red = lost · newest left", VER, every, up / 60, up % 60);
        let full = t5.chars().count().min(tc.saturating_sub(1));
        if auto { width = (full.saturating_sub(2) / 2).max(5); }
        let r = ping(&host, wait);
        sent += 1;
        match r {
            None => lost += 1,
            Some(m) => {
                got += 1; sum += m; mn = mn.min(m); mx = mx.max(m);
                if let Some(p) = prev { jit += ((m - p).abs() - jit) / 16.0; }
                prev = Some(m);
            }
        }
        if r.is_none() { prev = None; }
        if sent % 20 == 0 { rt = route(&host); }
        hist.insert(0, r);
        hist.truncate(width);

        // line 1: textured, separated blocks: empty slots as dotted cells
        let mut l1 = format!("{DIM}▕{RST}");
        let mut l1b = format!("{DIM}▕{RST}");
        for (i, h) in hist.iter().enumerate() {
            let c = col(*h, i, width);
            l1 += &format!("{}{}{DIM}╎{RST}", c, glyph(*h));
            l1b += &format!("{}{}{DIM}╎{RST}", c, shade(*h));
        }
        for _ in 0..(width - hist.len()) { l1 += &format!("{DIM}·╎{RST}"); l1b += &format!("{DIM}┈╎{RST}"); }
        l1b += &format!("{DIM}▏{RST}");
        l1 += &format!("{DIM}▏{RST}");
        let now = match r { Some(m) => format!("{:.0} ms", m), None => "lost".into() };
        l1 += &format!(" {}{}{RST}", col(r, 0, width), now);

        let l2 = format!("{DIM}{}{RST}", "─".repeat(full));
        let l3 = format!("{LAB}target{RST} {TXT}{}{RST}  {LAB}if{RST} {TXT}{}{RST}  {LAB}src{RST} {TXT}{}{RST}  {LAB}via{RST} {TXT}{}{RST}", host, rt.0, rt.1, rt.2);
        let (avg, mnv) = if got > 0 { (sum / got as f64, mn) } else { (0.0, 0.0) };
        let l4 = format!("{LAB}min/avg/max{RST} {TXT}{:.0}/{:.0}/{:.0} ms{RST}  {LAB}jitter{RST} {TXT}{:.1}{RST}  {LAB}loss{RST} {TXT}{:.1}% ({}/{}){RST}", mnv, avg, mx, jit, 100.0 * lost as f64 / sent as f64, lost, sent);
        let t5: String = t5.chars().take(full).collect();
        let l5 = format!("{DIM}{}{RST}", t5);

        print!("\x1b[{}A\r", N - 1);
        for (i, l) in [l1, l1b, l2, l3, l4, l5].iter().enumerate() {
            print!("\x1b[K{}{}", l, if i < N - 1 { "\n" } else { "" });
        }
        std::io::stdout().flush().ok();
        let el = t0.elapsed();
        let iv = Duration::from_secs_f64(every);
        if el < iv { std::thread::sleep(iv - el); }
    }
}
