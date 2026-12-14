use tsume_lab::native::{analyze, Limits};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let sfen = args
        .next()
        .ok_or("Usage: rt-native '<SFEN>' [stage-ms] [--complement] [--verification-nodes=N]")?;
    let mut limits = Limits::default();
    let mut complement = false;
    for arg in args {
        if arg == "--complement" {
            complement = true;
        } else if let Some(nodes) = arg.strip_prefix("--verification-nodes=") {
            limits.verification_nodes = nodes
                .parse()
                .map_err(|_| "invalid verification node budget")?;
        } else {
            limits.stage_ms = arg
                .parse::<u64>()
                .ok()
                .filter(|ms| *ms <= 60_000)
                .ok_or("stage-ms must be in 0..=60000")?;
        }
    }
    let report = analyze(&sfen, complement, limits)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}
