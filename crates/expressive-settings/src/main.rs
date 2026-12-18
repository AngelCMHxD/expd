fn main() {
    let cfg = expressive_core::config::ShellConfig::config_path();
    println!(
        "expressive-settings: standalone settings app (Milestone 2+) — config: {}",
        cfg.display()
    );
}
