# Fish completions for expd

function __expd_bin
    set -l cmd (commandline -opc)
    if test (count $cmd) -gt 0
        string replace -r '^~(?=/|$)' -- "$HOME" $cmd[1]
    else
        echo expd
    end
end

function __expd_plugin_list
    set -l bin (__expd_bin)
    $bin plugin list 2>/dev/null
end

function __expd_plugins
    set -l mode $argv[1]
    for line in (__expd_plugin_list)
        string match -qr '^(?<id>\S+)\s+v(?<ver>\S+)\s+\[(?<state>[^\]]+)\]' -- $line; or continue
        if test "$mode" = disabled; and test "$state" != disabled
            continue
        else if test "$mode" = enabled; and test "$state" = disabled
            continue
        end
        printf '%s\tv%s (%s)\n' $id $ver $state
    end
end

function __expd_plugin_slots
    set -l tokens (commandline -opc)
    test (count $tokens) -ge 4; or return
    set -l target $tokens[4]
    for line in (__expd_plugin_list)
        string match -qr '^(?<id>\S+)\s+.*bar=\[(?<bar>[^\]]*)\]\s+widgets=\[(?<widgets>[^\]]*)\]' -- $line; or continue
        test "$id" = "$target"; or continue
        for slot in (string split ',' -- $bar)
            test -n "$slot"; and printf '%s\tBar slot\n' $slot
        end
        for slot in (string split ',' -- $widgets)
            test -n "$slot"; and printf '%s\tWidget slot\n' $slot
        end
        break
    end
end

function __expd_plugin_ipc_cmds
    set -l tokens (commandline -opc)
    test (count $tokens) -ge 4; or return
    set -l target $tokens[4]
    for line in (__expd_plugin_list)
        string match -qr '^(?<id>\S+)\s+.*ipc=\[(?<ipc>[^\]]*)\]' -- $line; or continue
        test "$id" = "$target"; or continue
        for cmd in (string split ',' -- $ipc)
            test -n "$cmd"; and printf '%s\tPlugin IPC command\n' $cmd
        end
        break
    end
end

function __expd_arg_count
    set -l tokens (commandline -opc)
    echo (math (count $tokens) - 1)
end

function __expd_first_arg
    set -l tokens (commandline -opc)
    if test (count $tokens) -ge 2
        echo $tokens[2]
    end
end

function __expd_second_arg
    set -l tokens (commandline -opc)
    if test (count $tokens) -ge 3
        echo $tokens[3]
    end
end

# Clear any previous completions on reload
complete -c expd -e

# Disable file completion globally except where explicitly enabled
complete -c expd -f

# Daemon flags
complete -c expd -l replace -d 'Stop running instance and start a new one'
complete -c expd -l side-by-side -d 'Run alongside another shell'
complete -c expd -s h -l help -d 'Show help message'

# Top-level commands
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a toggle -d 'Toggle an overlay, tool, dock, or widgets'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a launcher -d 'Toggle the app launcher'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a wallpapers -d 'Toggle the wallpaper picker'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a session -d 'Toggle the power & session menu'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a settings -d 'Toggle Settings or open a tab'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a qs -d 'Open a Quick Settings subpage'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a sysmon -d 'Toggle the System Monitor subpage'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a close -d 'Close active overlay, menu, or capture UI'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a close-or-hide -d 'Hide focused scratchpad window, or close focused window'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a screenshot -d 'Open screenshot capture overlay'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a record -d 'Start/stop screen recording'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a stop-record -d 'Stop active screen recording'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a colorpicker -d 'Open color picker'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a color -d 'Open color picker'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a clipboard -d 'Open clipboard history popup'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a emoji -d 'Open emoji picker popup'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a lock -d 'Lock the session'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a dock -d 'Cycle dock mode'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a dock-mode -d 'Set dock mode'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a widgets -d 'Toggle desktop widgets visibility'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a widgets-toggle -d 'Toggle desktop widgets visibility'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a widgets-edit -d 'Enter desktop widget edit mode'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a plugin -d 'Manage plugins'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a stats -d 'Print daemon memory usage (PSS/RSS)'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a test-notification -d 'Send a test notification'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a test-polkit -d 'Open a test polkit prompt'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a quit -d 'Stop the running daemon'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a help -d 'Show help for a command'
complete -c expd -n 'test (__expd_arg_count) -eq 0' -a completions -d 'Print shell completion script'

# toggle <target>
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a 'qs quicksettings' -d 'Quick Settings shade'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a sysmon -d 'System Monitor subpage'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a calendar -d 'Calendar shade'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a media -d 'Media player shade'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a keyboard -d 'Keyboard layout shade'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a 'notifications notifs' -d 'Notifications shade'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a launcher -d 'App launcher'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a wallpapers -d 'Wallpaper picker'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a session -d 'Power & session menu'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a settings -d 'Settings window'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a screenshot -d 'Screenshot overlay'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a record -d 'Screen recording toggle'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a colorpicker -d 'Color picker overlay'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a clipboard -d 'Clipboard history popup'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a emoji -d 'Emoji picker popup'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a dock -d 'Cycle dock mode'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = toggle' -a widgets -d 'Desktop widgets visibility'

# settings [tab]
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = settings' -a 'general appearance bar dock wallpapers templates nightLight screenshots power compositor plugins system'

# qs <page>
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = qs' -a 'wifi bluetooth audio sysmon edit'

# dock-mode <mode>
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = dock-mode' -a popup -d 'Auto-hide dock'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = dock-mode' -a always -d 'Always visible dock'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = dock-mode' -a off -d 'Disable dock'

# help [topic]
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = help' -a 'toggle settings qs dock-mode plugin completions'

# completions <shell>
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = completions' -a 'fish bash zsh'

# plugin <subcommand>
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a list -d 'List discovered plugins'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a validate -d 'Validate a plugin directory'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a enable -d 'Enable a plugin'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a disable -d 'Disable a plugin'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a reload -d 'Reload all or one plugin'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a refresh -d 'Refresh plugin data source or slot'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a call -d 'Invoke a plugin IPC command'
complete -c expd -n 'test (__expd_arg_count) -eq 1; and test (__expd_first_arg) = plugin' -a help -d 'Show plugin command help'

# plugin validate <path> (allow filesystem path completion)
complete -c expd -n 'test (__expd_arg_count) -eq 2; and test (__expd_first_arg) = plugin; and test (__expd_second_arg) = validate' -F

# plugin <id> completions
complete -c expd -n 'test (__expd_arg_count) -eq 2; and test (__expd_first_arg) = plugin; and test (__expd_second_arg) = enable' -a '(__expd_plugins disabled)'
complete -c expd -n 'test (__expd_arg_count) -eq 2; and test (__expd_first_arg) = plugin; and test (__expd_second_arg) = disable' -a '(__expd_plugins enabled)'
complete -c expd -n 'test (__expd_arg_count) -eq 2; and test (__expd_first_arg) = plugin; and contains -- (__expd_second_arg) reload refresh call' -a '(__expd_plugins all)'

# plugin refresh <id> <slotId>
complete -c expd -n 'test (__expd_arg_count) -eq 3; and test (__expd_first_arg) = plugin; and test (__expd_second_arg) = refresh' -a '(__expd_plugin_slots)'

# plugin call <id> <cmd>
complete -c expd -n 'test (__expd_arg_count) -eq 3; and test (__expd_first_arg) = plugin; and test (__expd_second_arg) = call' -a '(__expd_plugin_ipc_cmds)'
