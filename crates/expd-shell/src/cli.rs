//! Zero-init synchronous `<2ms` CLI fast path, embedded shell completions, and complete CLI help.
//! Runs BEFORE Wayland, GPU, or Tokio initialization so keybind invocations are instantaneous.

use std::path::Path;

const BASH_COMPLETION: &str = include_str!("../../../completions/expd.bash");
const ZSH_COMPLETION: &str = include_str!("../../../completions/_expd");
const FISH_COMPLETION: &str = include_str!("../../../completions/expd.fish");

pub enum CliAction {
    /// Already handled synchronously — exit immediately with this code.
    Exit(i32),
    /// Launch the graphical daemon with parsed flags.
    RunDaemon { side_by_side: bool, replace: bool },
}

pub fn handle_cli(args: &[String]) -> CliAction {
    if args.is_empty() {
        return CliAction::RunDaemon {
            side_by_side: false,
            replace: false,
        };
    }

    // Daemon launch flags (`--side-by-side`, `--replace`, `--version`)
    if args.iter().all(|a| a.starts_with('-')) {
        if args.iter().any(|a| a == "-h" || a == "--help") {
            print_main_help();
            return CliAction::Exit(0);
        }
        if args.iter().any(|a| a == "-V" || a == "--version") {
            println!("expd {}", env!("CARGO_PKG_VERSION"));
            return CliAction::Exit(0);
        }
        let side_by_side = args.iter().any(|a| a == "--side-by-side");
        let replace = args.iter().any(|a| a == "--replace");
        let unknown: Vec<&String> = args
            .iter()
            .filter(|a| !matches!(a.as_str(), "--side-by-side" | "--replace"))
            .collect();
        if !unknown.is_empty() {
            eprintln!("Unknown option: {}", unknown[0]);
            print_main_help();
            return CliAction::Exit(2);
        }
        return CliAction::RunDaemon {
            side_by_side,
            replace,
        };
    }

    match args[0].as_str() {
        "help" | "-h" | "--help" => {
            print_topic_help(args.get(1).map(String::as_str));
            CliAction::Exit(0)
        }
        "version" => {
            println!("expd {}", env!("CARGO_PKG_VERSION"));
            CliAction::Exit(0)
        }
        "completions" => {
            let Some(shell) = args.get(1).map(String::as_str) else {
                print_topic_help(Some("completions"));
                return CliAction::Exit(1);
            };
            match shell {
                "bash" => {
                    print!("{BASH_COMPLETION}");
                    CliAction::Exit(0)
                }
                "zsh" => {
                    print!("{ZSH_COMPLETION}");
                    CliAction::Exit(0)
                }
                "fish" => {
                    print!("{FISH_COMPLETION}");
                    CliAction::Exit(0)
                }
                other => {
                    eprintln!("Unsupported shell '{other}'. Expected: bash, zsh, or fish.");
                    CliAction::Exit(1)
                }
            }
        }
        "plugin" => handle_plugin_cli(&args[1..]),
        "restart" => {
            if let Err(err) = crate::instance::spawn_detached_restart(&[]) {
                eprintln!("Failed to restart expd: {err}");
                return CliAction::Exit(1);
            }
            CliAction::Exit(0)
        }
        _ => {
            // Forward straight to running daemon over `$XDG_RUNTIME_DIR/expd.sock` (<2ms!).
            let line = args.join(" ");
            match expd_core::ipc::send_cli_command(&line) {
                Ok(reply) => {
                    if let Some(err) = reply.strip_prefix("err:") {
                        eprintln!("expd: {err}");
                        CliAction::Exit(1)
                    } else {
                        if !reply.is_empty() && reply != "ok" {
                            println!("{reply}");
                        }
                        CliAction::Exit(0)
                    }
                }
                Err(err) => {
                    eprintln!("{err}");
                    CliAction::Exit(1)
                }
            }
        }
    }
}

fn handle_plugin_cli(sub: &[String]) -> CliAction {
    if sub.is_empty() || matches!(sub[0].as_str(), "help" | "-h" | "--help") {
        print_topic_help(Some("plugin"));
        return CliAction::Exit(0);
    }
    if sub[0] == "validate" {
        let Some(dir) = sub.get(1) else {
            eprintln!("Usage: expd plugin validate <path>");
            return CliAction::Exit(1);
        };
        match expd_core::plugins::validate_plugin_dir(Path::new(dir)) {
            Ok(msg) => {
                println!("{msg}");
                return CliAction::Exit(0);
            }
            Err(err) => {
                eprintln!("Invalid plugin: {err}");
                return CliAction::Exit(1);
            }
        }
    }
    let mut line = String::from("plugin");
    for a in sub {
        line.push(' ');
        line.push_str(a);
    }
    match expd_core::ipc::send_cli_command(&line) {
        Ok(reply) => {
            if let Some(err) = reply.strip_prefix("err:") {
                eprintln!("expd plugin: {err}");
                CliAction::Exit(1)
            } else {
                if !reply.is_empty() && reply != "ok" {
                    println!("{reply}");
                }
                CliAction::Exit(0)
            }
        }
        Err(err) => {
            eprintln!("{err}");
            CliAction::Exit(1)
        }
    }
}

pub fn print_main_help() {
    println!(
        r#"expd {} — Material 3 Expressive Wayland Desktop Shell (Pure Rust / Iced)

USAGE:
  expd [--replace] [--side-by-side]     Launch the shell daemon
  expd <command> [args...]              Control a running expd daemon (<2ms IPC)

COMMANDS:
  toggle <target>        Toggle overlay (launcher|qs|notifications|calendar|media|
                         keyboard|wallpapers|session|settings|clipboard|emoji|capture|sysmon)
  launcher               Open the application launcher
  wallpapers             Open the wallpaper picker
  session                Open the session power overlay
  settings [tab]         Open/focus Settings window (optional tab name)
  qs [subpage]           Open Quick Settings (wifi|bluetooth|audio|nightlight|edit)
  capture [mode]         Open screenshot/recording overlay
  lock                   Lock the session immediately
  close                  Close active overlays
  close-or-hide          Hide focused scratchpad or close focused window
  stats [--detailed]     Show live PSS/RSS memory and daemon diagnostics
  plugin <subcommand>    Manage plugins (run `expd help plugin`)
  completions <shell>    Print shell completions (bash|zsh|fish)
  restart                Restart the running expd daemon cleanly
  quit                   Stop the running expd daemon
  help [topic]           Show help (topics: toggle, plugin, completions)
"#,
        env!("CARGO_PKG_VERSION")
    );
}

pub fn print_topic_help(topic: Option<&str>) {
    match topic {
        Some("plugin") => println!(
            r#"expd plugin — Manage expd plugins

SUBCOMMANDS:
  expd plugin list                  List installed plugins
  expd plugin validate <path>       Validate plugin manifest offline
  expd plugin reload                Reload all plugins
  expd plugin enable <id>           Enable a plugin
  expd plugin disable <id>          Disable a plugin
  expd plugin call <id> <cmd> [...] Invoke a plugin IPC command
  expd plugin logs <id>             Print recent plugin logs
  expd plugin catalog               Show cached/official catalog plugins
  expd plugin search <query>        Search plugin registries
  expd plugin install <id>          Install plugin from registry
  expd plugin update [id]           Update installed plugin(s)
  expd plugin remove <id>           Uninstall a plugin
  expd plugin sync                  Refresh plugin registries
"#
        ),
        Some("completions") => println!(
            r#"expd completions — Print shell completion scripts

USAGE:
  expd completions bash > ~/.local/share/bash-completion/completions/expd
  expd completions zsh  > ~/.zfunc/_expd
  expd completions fish > ~/.config/fish/completions/expd.fish
"#
        ),
        _ => print_main_help(),
    }
}
