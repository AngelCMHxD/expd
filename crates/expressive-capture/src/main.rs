fn main() {
    let cfg = expressive_core::config::ShellConfig::config_path();
    println!(
        "expressive-capture: standalone screenshot & color picker tool (Milestone 2+) — config: {}",
        cfg.display()
    );
}
