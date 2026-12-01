#!/system/bin/sh
# Cryo WALT: load sched-walt.ko (provides the "walt" cpufreq governor) and select it at runtime.
# Runs from the root manager's service stage (after boot), never during early boot.
#
# Safety:
#   - If "walt" is already available (e.g. the ROM loaded its own sched-walt), no module is loaded.
#   - A guard file is created before insmod and removed right after. If the device crashed while
#     loading, the guard is still there on the next boot and the load is skipped (remove it to retry).
#   - insmod rejects a module built for another kernel (vermagic/signature); the next file is tried.
#   - The governor is only changed if "walt" really shows up in scaling_available_governors.
#
# The variables below can be overridden from the environment (used for testing).

MODDIR="${MODDIR:-${0%/*}}"
LOG="${LOG:-/data/local/tmp/cryo-walt.log}"
CPUFREQ="${CPUFREQ:-/sys/devices/system/cpu/cpufreq}"
INSMOD="${INSMOD:-insmod}"
GETPROP="${GETPROP:-getprop}"
SLEEP="${SLEEP:-sleep}"
GOV="${GOV:-walt}"
GUARD="$MODDIR/.loading"

log() { echo "$(date '+%F %T') $*" >> "$LOG"; }

has_gov() {
  for f in "$CPUFREQ"/policy*/scaling_available_governors; do
    [ -r "$f" ] && grep -qw "$GOV" "$f" && return 0
  done
  return 1
}

apply_gov() {
  ok=0; total=0
  for d in "$CPUFREQ"/policy*; do
    [ -w "$d/scaling_governor" ] || continue
    total=$((total + 1))
    echo "$GOV" > "$d/scaling_governor" 2>/dev/null
    [ "$(cat "$d/scaling_governor" 2>/dev/null)" = "$GOV" ] && ok=$((ok + 1))
  done
  log "governor $GOV set on $ok/$total policies"
  [ "$total" -gt 0 ] && [ "$ok" -eq "$total" ]
}

: > "$LOG"
log "start (kernel: $(uname -r 2>/dev/null))"

# Wait for boot to finish (max ~3 minutes), then let the ROM's own perf setup run first.
i=0
while [ "$($GETPROP sys.boot_completed 2>/dev/null)" != "1" ] && [ "$i" -lt 90 ]; do
  $SLEEP 2
  i=$((i + 1))
done
$SLEEP "${SETTLE:-10}"

if ! has_gov; then
  if [ -e "$GUARD" ]; then
    log "previous load attempt did not finish (crash?). Skipping. Remove $GUARD to retry."
    exit 0
  fi
  loaded=0
  for ko in "$MODDIR"/walt/sched-walt*.ko; do
    [ -f "$ko" ] || continue
    : > "$GUARD"
    if $INSMOD "$ko" >> "$LOG" 2>&1; then
      log "loaded $(basename "$ko")"
      loaded=1
      rm -f "$GUARD"
      break
    fi
    log "insmod failed for $(basename "$ko"), trying next"
    rm -f "$GUARD"
  done
  [ "$loaded" -eq 1 ] || { log "no module could be loaded; governor unchanged"; exit 0; }
  $SLEEP 2
fi

if ! has_gov; then
  log "$GOV not in scaling_available_governors; governor unchanged"
  exit 0
fi

apply_gov
# Some ROMs re-apply their own governor shortly after boot; set it once more.
$SLEEP "${REAPPLY:-60}"
apply_gov
exit 0
