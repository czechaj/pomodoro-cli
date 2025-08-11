use chrono::{DateTime, Local};
use clap::Parser;
use crossterm::{
    event::{self, Event, KeyCode},
    terminal::{disable_raw_mode, enable_raw_mode},
};
use notify_rust::Notification;
use std::env;
use std::fs::OpenOptions;
use std::io::Result;
use std::path::PathBuf;
use std::{
    io::{self, Write},
    thread,
    time::{Duration, Instant},
};

#[derive(Parser, Debug)]
#[command(name = "Pomodoro CLI")]
#[command(about = "⏳ A simple Pomodoro timer in Rust 🦀", long_about = None)]
struct Args {
    /// Work duration in minutes
    #[arg(long, default_value_t = 40)]
    work: u64,

    /// Short break duration in minutes
    #[arg(long, default_value_t = 10)]
    short: u64,

    /// Long break duration in minutes
    #[arg(long, default_value_t = 15)]
    long: u64,

    /// Number of pomodoro cycles
    #[arg(long, default_value_t = 4)]
    cycles: u64,
}

fn main() -> io::Result<()> {
    let args = Args::parse();

    let long_break_after = args.cycles / 2;

    for i in 1..=args.cycles {
        println!("\n🍅 Pomodoro #{i}/{}", args.cycles);
        if !run_timer(args.work, "Work")? {
            break;
        }

        if i == long_break_after && i != args.cycles {
            // Long break at the middle
            if !run_timer(args.long, "Long Break")? {
                break;
            }
        } else if i < args.cycles {
            // Short break otherwise
            if !run_timer(args.short, "Short Break")? {
                break;
            }
        }
    }

    println!("\n🎉 All Pomodoro cycles complete!");
    Ok(())
}

fn run_timer(minutes: u64, label: &str) -> io::Result<bool> {
    let total_secs = minutes * 60;
    let start = Instant::now();
    let mut paused = false;
    let mut paused_at = Instant::now();
    let mut pause_offset = Duration::ZERO;

    enable_raw_mode()?;
    println!("\n🕒 Starting {}: {} minutes", label, minutes);

    loop {
        // Pause / Resume / Quit handling
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('p') => {
                        paused = !paused;
                        if paused {
                            paused_at = Instant::now();
                            println!("\n⏸️ Paused. Press 'p' to resume.");
                        } else {
                            let resumed_at = Instant::now();
                            pause_offset += resumed_at - paused_at;
                            println!("\n▶️ Resumed.");
                        }
                        wait_for_key_release(KeyCode::Char('p'))?;
                    }
                    KeyCode::Char('q') => {
                        println!("\n⏹️ Quit early.");
                        disable_raw_mode()?;
                        return Ok(false);
                    }
                    _ => {}
                }
            }
        }

        if paused {
            thread::sleep(Duration::from_millis(200));
            continue;
        }

        let elapsed = Instant::now() - start - pause_offset;
        let elapsed_secs = elapsed.as_secs().min(total_secs);
        let remaining = total_secs.saturating_sub(elapsed_secs);

        // Render progress
        let mins = remaining / 60;
        let secs = remaining % 60;
        let progress_bar = build_progress_bar(elapsed_secs, total_secs);

        print!("\r⏳ {:02}:{:02} {} ", mins, secs, progress_bar);
        io::stdout().flush()?;

        if elapsed_secs >= total_secs {
            break;
        }

        thread::sleep(Duration::from_millis(200));
    }

    disable_raw_mode()?;
    println!("\n✅ {} complete!", label);
    send_notification(&format!("{} complete!", label));

    log_session(label, minutes);

    Ok(true)
}

fn build_progress_bar(elapsed: u64, total: u64) -> String {
    let bar_length: usize = 30;
    let percent = elapsed as f64 / total as f64;
    let filled = (percent * bar_length as f64).round() as usize;
    let filled_bar = "=".repeat(filled);
    let empty_bar = " ".repeat(bar_length.saturating_sub(filled));
    format!("[{}>{}]", filled_bar, empty_bar)
}

fn send_notification(message: &str) {
    let _ = Notification::new()
        .summary("Pomodoro Timer")
        .body(message)
        .show();
}

fn wait_for_key_release(target: KeyCode) -> Result<()> {
    loop {
        if !event::poll(Duration::from_millis(100))? {
            break;
        }
        if let Event::Key(e) = event::read()? {
            if e.code != target {
                break;
            }
        }
    }
    Ok(())
}

fn log_session(label: &str, duration_minutes: u64) {
    let now: DateTime<Local> = Local::now();
    let end = now + chrono::Duration::minutes(duration_minutes as i64);
    let log_line = format!(
        "{},{},{},{}\n",
        now.date_naive(),
        label,
        now.time(),
        end.time()
    );

    let log_path = get_log_file_path();
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .expect("Failed to open log file");

    if let Err(e) = file.write_all(log_line.as_bytes()) {
        eprintln!("⚠️ Failed to write log: {e}");
    }
}

fn get_log_file_path() -> PathBuf {
    let home_dir = env::var("HOME")
        .or_else(|_| env::var("USERPROFILE")) // Windows fallback
        .expect("Could not find home directory");

    PathBuf::from(home_dir).join(".pomodoro_log.csv")
}
