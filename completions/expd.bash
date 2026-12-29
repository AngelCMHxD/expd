# Bash completions for expd

_expd_plugin_ids() {
    local bin="$1"
    "$bin" plugin list 2>/dev/null | awk '/^[^[:space:]]+[[:space:]]+v/{print $1}'
}

_expd_plugin_field() {
    local bin="$1" target="$2" field="$3"
    "$bin" plugin list 2>/dev/null | awk -v id="$target" -v fld="$field" '
        $1 == id {
            if (match($0, fld "=\\[[^\\]]*\\]")) {
                s = substr($0, RSTART + length(fld) + 2, RLENGTH - length(fld) - 3)
                n = split(s, a, ",")
                for (i = 1; i <= n; i++) if (a[i] != "") print a[i]
            }
        }
    '
}

_expd_completions() {
    local cur prev bin cmd sub
    COMPREPLY=()
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    bin="${COMP_WORDS[0]}"
    cmd="${COMP_WORDS[1]}"
    sub="${COMP_WORDS[2]}"

    local top_cmds="toggle launcher wallpapers session settings qs sysmon close close-or-hide screenshot record stop-record colorpicker color clipboard emoji lock dock dock-mode widgets widgets-toggle widgets-edit plugin stats test-notification test-polkit quit help completions"
    local top_flags="--replace --side-by-side --help -h"

    if [[ $COMP_CWORD -eq 1 ]]; then
        if [[ "$cur" == -* ]]; then
            COMPREPLY=( $(compgen -W "$top_flags" -- "$cur") )
        else
            COMPREPLY=( $(compgen -W "$top_cmds" -- "$cur") )
        fi
        return 0
    fi

    case "$cmd" in
        toggle)
            [[ $COMP_CWORD -eq 2 ]] && COMPREPLY=( $(compgen -W "qs quicksettings sysmon calendar media keyboard notifications notifs launcher wallpapers session settings screenshot record colorpicker clipboard emoji dock widgets" -- "$cur") )
            ;;
        settings)
            [[ $COMP_CWORD -eq 2 ]] && COMPREPLY=( $(compgen -W "general appearance bar dock wallpapers templates nightLight screenshots power compositor plugins system" -- "$cur") )
            ;;
        qs)
            [[ $COMP_CWORD -eq 2 ]] && COMPREPLY=( $(compgen -W "wifi bluetooth audio sysmon edit" -- "$cur") )
            ;;
        dock-mode)
            [[ $COMP_CWORD -eq 2 ]] && COMPREPLY=( $(compgen -W "popup always off" -- "$cur") )
            ;;
        help)
            [[ $COMP_CWORD -eq 2 ]] && COMPREPLY=( $(compgen -W "toggle settings qs dock-mode plugin completions" -- "$cur") )
            ;;
        completions)
            [[ $COMP_CWORD -eq 2 ]] && COMPREPLY=( $(compgen -W "fish bash zsh" -- "$cur") )
            ;;
        plugin)
            if [[ $COMP_CWORD -eq 2 ]]; then
                COMPREPLY=( $(compgen -W "list validate enable disable reload refresh call help" -- "$cur") )
            elif [[ $COMP_CWORD -eq 3 ]]; then
                case "$sub" in
                    validate)
                        COMPREPLY=( $(compgen -d -- "$cur") )
                        ;;
                    enable|disable|reload|refresh|call)
                        COMPREPLY=( $(compgen -W "$(_expd_plugin_ids "$bin")" -- "$cur") )
                        ;;
                esac
            elif [[ $COMP_CWORD -eq 4 ]]; then
                case "$sub" in
                    call)
                        COMPREPLY=( $(compgen -W "$(_expd_plugin_field "$bin" "$prev" "ipc")" -- "$cur") )
                        ;;
                    refresh)
                        local slots
                        slots="$(_expd_plugin_field "$bin" "$prev" "bar") $(_expd_plugin_field "$bin" "$prev" "widgets")"
                        COMPREPLY=( $(compgen -W "$slots" -- "$cur") )
                        ;;
                esac
            fi
            ;;
    esac
}

complete -F _expd_completions expd
