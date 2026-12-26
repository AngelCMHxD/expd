#!/bin/sh
set -eu
TIME_STR=$(date '+%H:%M:%S')
LOAD_STR=$(cut -d' ' -f1 /proc/loadavg 2>/dev/null || echo "?")
printf '{"icon":"󰒋","text":"%s","subtext":"Load %s","tooltip":"Plugin %s · Cache: %s","tone":"primary","visible":true,"items":[{"label":"Load avg","value":"%s"},{"label":"Instance","value":"%s"}]}\n' \
  "$TIME_STR" "$LOAD_STR" "${EXPD_PLUGIN_ID:-?}" "${EXPD_PLUGIN_CACHE_DIR:-?}" "$LOAD_STR" "${EXPD_PLUGIN_INSTANCE_ID:-shared}"
