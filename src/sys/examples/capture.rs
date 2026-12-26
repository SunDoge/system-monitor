//! Capture 40 seconds of real data with a full 60-point chart history.
//! Only aggregate resources are stored, never processes, paths, or arguments.
use std::io;
use std::thread;
use std::time::{Duration, Instant};

use monitor_sys::ResourceSampler;

fn main() -> io::Result<()> {
    let mut sampler = ResourceSampler::default();
    let mut frames = Vec::with_capacity(40);
    let mut next = Instant::now();

    while frames.len() < 40 {
        if let Some(sample) = sampler.sample_resources()
            && sample.history.len() >= 62
        {
            frames.push(sample);
        }

        next += Duration::from_secs(1);
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }

    serde_json::to_writer(io::stdout().lock(), &frames)?;
    Ok(())
}
