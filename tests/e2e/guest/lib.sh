# Helpers for scenarios.sh: Hyprland queries, waiting, checks and screenshots.
H=/usr/bin/hyprhyde

hc() { timeout 20 hyprctl "$@"; }
dispatch() { echo "dispatch $1 -> $(hc dispatch "$1")"; }

# check <name> <command...>: record whether the command holds.
check() {
    name=$1
    shift
    if "$@"; then result=PASS; else result=FAIL; fi
    echo "$result $name" | tee -a $R/results.txt
}

# wait_for <seconds> <command...>: retry until the command holds or the time is up.
wait_for() {
    tries=$(($1 * 4))
    shift
    for _ in $(seq $tries); do
        "$@" && return 0
        sleep 0.25
    done
    return 1
}

shot() { timeout 60 grim ${2:+-o "$2"} "$R/$1.png"; }

workspace_of() { hc -j clients | jq -r --arg a "$1" '.[] | select(.address == $a) | .workspace.name'; }
active_workspace() { hc -j activeworkspace | jq -r '"\(.address) \(.name)"'; }
active() { hc -j activewindow | jq -r '.address // empty'; }
bubbles() { hc -j layers | jq '[.. | objects | select(.namespace? == "hyprhyde")] | length'; }
bubbles_on() {
    hc -j layers | jq --arg m "$1" '[.[$m].levels[][] | select(.namespace == "hyprhyde")] | length'
}
bubble_size() {
    hc -j layers | jq -r 'first(.. | objects | select(.namespace? == "hyprhyde") | "\(.w)x\(.h)")'
}
shown_on() { [ "$(bubbles_on "$1")" = 1 ]; }
addresses() { hc -j clients | jq -r '.[].address' | sort; }
unit_pid() { systemctl --user show -P MainPID hyprhyde.service; }

not() { ! "$@"; }
is() { [ "$1" = "$2" ] || { echo "  expected '$2', got '$1'"; return 1; }; }
on() { [ "$(workspace_of "$1")" = "$2" ]; }
bubble_count() { [ "$(bubbles)" = "$1" ]; }
focused() { [ "$(active)" = "$1" ]; }
changed() { [ "$(addresses)" != "$1" ]; }
# GL and Vulkan drivers are the glvnd vendor and Vulkan ICD libraries, such as libEGL_nvidia.
loads_gpu_driver() { grep -qE 'libEGL_|libGLX_|libvulkan_' "/proc/$1/maps"; }
restarted_times() { [ "$(systemctl --user show -P NRestarts hyprhyde.service)" -ge "$1" ]; }
restarted() { [ "$(unit_pid)" != 0 ] && [ "$(unit_pid)" != "$1" ]; }
glib_logged() {
    journalctl -b -o verbose --no-pager _SYSTEMD_USER_UNIT=hyprhyde.service | grep -q GLIB_DOMAIN=
}

# Open a foot window with the given foot options and print its address once Hyprland lists it.
open_window() {
    before=$(addresses)
    foot "$@" > /dev/null 2>&1 &
    wait_for 60 changed "$before"
    addresses | grep -vxF "$before" | head -1
}

# Put the pointer at layout position x y: clamp to the top-left corner, then move.
pointer_to() {
    wlrctl pointer move -10000 -10000
    wlrctl pointer move "$1" "$2"
}
click() { wlrctl pointer click left; }
