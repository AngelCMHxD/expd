#pragma once

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QString>
#include <QStringList>

#include <cstdio>
#include <cstring>

namespace expd_cli {

inline void printMainHelp()
{
    std::puts(
        "expd - Material 3 Expressive Wayland desktop shell\n"
        "\n"
        "Usage:\n"
        "  expd [options]                Start the shell daemon\n"
        "  expd <command> [args...]      Send an IPC command to the running daemon\n"
        "\n"
        "Options:\n"
        "  --replace                     Stop any running expd instance and start a new one\n"
        "  --side-by-side                Run alongside another shell (skip polkit/idle)\n"
        "  -h, --help                    Show this help message\n"
        "\n"
        "Overlays & toggles:\n"
        "  toggle <target>               Toggle an overlay, capture tool, dock, or widgets\n"
        "  launcher                      Toggle the app launcher\n"
        "  wallpapers                    Toggle the wallpaper picker\n"
        "  session                       Toggle the power & session menu\n"
        "  settings [tab]                Toggle Settings, or open a specific tab\n"
        "  qs <page>                     Open a Quick Settings subpage\n"
        "  sysmon                        Toggle the System Monitor subpage\n"
        "  close                         Close active overlay, menu, or capture UI\n"
        "  close-or-hide                 Hide focused scratchpad window, or close focused window\n"
        "\n"
        "Capture & utilities:\n"
        "  screenshot                    Open screenshot capture overlay\n"
        "  record                        Start/stop screen recording\n"
        "  stop-record                   Stop active screen recording\n"
        "  colorpicker (color)           Open color picker\n"
        "  clipboard                     Open clipboard history popup\n"
        "  emoji                         Open emoji picker popup\n"
        "  lock                          Lock the session\n"
        "  test-notification             Send a test notification\n"
        "  test-polkit                   Open a test polkit prompt\n"
        "\n"
        "Dock & desktop widgets:\n"
        "  dock                          Cycle dock mode (popup -> always -> off)\n"
        "  dock-mode <mode>              Set dock mode: popup, always, off\n"
        "  game-mode                     Toggle dock Game Mode (suppress dock)\n"
        "  widgets (widgets-toggle)      Toggle desktop widgets visibility\n"
        "  widgets-edit                  Enter desktop widget edit mode\n"
        "\n"
        "Plugins & diagnostics:\n"
        "  plugin <subcommand> [...]     Manage plugins (run `expd help plugin`)\n"
        "  stats                         Print daemon memory usage (PSS/RSS)\n"
        "  quit                          Stop the running daemon\n"
        "  help [topic]                  Show help (general or for a specific command)\n"
        "  completions <shell>           Print shell completions (fish, bash, zsh)"
    );
}

inline void printTopicHelp(const char *topic)
{
    if (!topic || std::strcmp(topic, "general") == 0) {
        printMainHelp();
        return;
    }
    if (std::strcmp(topic, "toggle") == 0) {
        std::puts(
            "Usage: expd toggle <target>\n"
            "\n"
            "Targets:\n"
            "  qs, quicksettings             Quick Settings shade\n"
            "  sysmon                        System Monitor (Quick Settings subpage)\n"
            "  calendar                      Calendar shade\n"
            "  media                         Media player shade\n"
            "  keyboard                      Keyboard layout shade\n"
            "  notifications, notifs         Notifications shade\n"
            "  launcher                      App launcher\n"
            "  wallpapers                    Wallpaper picker\n"
            "  session                       Power & session menu\n"
            "  settings                      Settings window\n"
            "  screenshot                    Screenshot overlay\n"
            "  record                        Screen recording toggle\n"
            "  colorpicker                   Color picker overlay\n"
            "  clipboard                     Clipboard history popup\n"
            "  emoji                         Emoji picker popup\n"
            "  dock                          Cycle dock mode\n"
            "  widgets                       Desktop widgets visibility"
        );
        return;
    }
    if (std::strcmp(topic, "settings") == 0) {
        std::puts(
            "Usage: expd settings [tab]\n"
            "\n"
            "Tabs:\n"
            "  general, appearance, bar, dock, wallpapers, templates,\n"
            "  nightLight, screenshots, power, compositor, plugins, system"
        );
        return;
    }
    if (std::strcmp(topic, "qs") == 0) {
        std::puts(
            "Usage: expd qs <page>\n"
            "\n"
            "Pages:\n"
            "  wifi, bluetooth, audio, sysmon, edit"
        );
        return;
    }
    if (std::strcmp(topic, "dock-mode") == 0) {
        std::puts(
            "Usage: expd dock-mode <mode>\n"
            "\n"
            "Modes:\n"
            "  popup                         Auto-hide dock\n"
            "  always                        Always visible dock\n"
            "  off                           Disable dock"
        );
        return;
    }
    if (std::strcmp(topic, "plugin") == 0) {
        std::puts(
            "Usage: expd plugin <subcommand> [args...]\n"
            "\n"
            "Subcommands:\n"
            "  list                          List discovered plugins and slots/IPC commands\n"
            "  validate <path>               Validate a plugin directory (works offline)\n"
            "  enable <id>                   Enable a plugin\n"
            "  disable <id>                  Disable a plugin\n"
            "  reload [id]                   Reload all plugins or a single plugin\n"
            "  refresh <id> [slotId]         Refresh a plugin's data source or slot\n"
            "  call <id> <cmd> [args...]     Invoke a declared plugin IPC command\n"
            "  help                          Show this help message"
        );
        return;
    }
    if (std::strcmp(topic, "completions") == 0) {
        std::puts(
            "Usage: expd completions <fish|bash|zsh>\n"
            "\n"
            "Examples:\n"
            "  expd completions fish > ~/.config/fish/completions/expd.fish\n"
            "  expd completions bash > ~/.local/share/bash-completion/completions/expd\n"
            "  expd completions zsh  > ~/.local/share/zsh/site-functions/_expd"
        );
        return;
    }
    std::fprintf(stderr, "Unknown help topic: %s\n\n", topic);
    printMainHelp();
}

inline QString findCompletionsDir(const QString &appDir)
{
    const QString env = qEnvironmentVariable("EXPRESSIVE_COMPLETIONS_DIR");
    if (!env.isEmpty() && QFileInfo::exists(env + QStringLiteral("/expd.fish"))) {
        return QFileInfo(env).canonicalFilePath();
    }
    const QString qmlEnv = qEnvironmentVariable("EXPRESSIVE_QML_DIR");
    QStringList candidates;
    if (!qmlEnv.isEmpty()) {
        candidates.append(qmlEnv + QStringLiteral("/../completions"));
    }
    candidates.append({
        appDir + QStringLiteral("/completions"),
        appDir + QStringLiteral("/../completions"),
        appDir + QStringLiteral("/../share/expd/completions"),
        QStringLiteral("/usr/share/expd/completions"),
        QDir::currentPath() + QStringLiteral("/completions"),
    });
    for (const QString &c : candidates) {
        if (QFileInfo::exists(c + QStringLiteral("/expd.fish"))) {
            return QFileInfo(c).canonicalFilePath();
        }
    }
    return {};
}

inline int printCompletion(const char *shell, const char *argv0)
{
    QString filename;
    if (std::strcmp(shell, "fish") == 0) {
        filename = QStringLiteral("expd.fish");
    } else if (std::strcmp(shell, "bash") == 0) {
        filename = QStringLiteral("expd.bash");
    } else if (std::strcmp(shell, "zsh") == 0) {
        filename = QStringLiteral("_expd");
    } else {
        std::fprintf(stderr, "Unknown shell '%s'. Expected one of: fish, bash, zsh\n", shell);
        return 1;
    }

    QString exePath;
#ifdef __linux__
    exePath = QFileInfo(QStringLiteral("/proc/self/exe")).canonicalFilePath();
#endif
    if (exePath.isEmpty()) {
        exePath = QFileInfo(QString::fromLocal8Bit(argv0)).absoluteFilePath();
    }
    const QString appDir = QFileInfo(exePath).absolutePath();
    const QString dir = findCompletionsDir(appDir);
    if (dir.isEmpty()) {
        std::fprintf(stderr, "Could not locate completion scripts directory.\n");
        return 1;
    }
    QFile f(dir + QLatin1Char('/') + filename);
    if (!f.open(QIODevice::ReadOnly)) {
        std::fprintf(stderr, "Failed to read %s\n", f.fileName().toUtf8().constData());
        return 1;
    }
    const QByteArray data = f.readAll();
    std::fwrite(data.constData(), 1, static_cast<size_t>(data.size()), stdout);
    return 0;
}

} // namespace expd_cli
