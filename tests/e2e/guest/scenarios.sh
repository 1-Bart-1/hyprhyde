# The end-to-end scenarios. The corner bubble's centre on the 1280x800 output, bottom-right with a
# 16 px margin, is at x, y below.
X=1242
Y=762

HYPRLAND_INSTANCE_SIGNATURE=none timeout 30 $H daemon > $R/daemon-no-hyprland.log 2>&1
check "a daemon that finds no Hyprland exits with a failure" is "$?" 1

# Under its unit, a daemon that fails at once is retried past systemd's default limit of 5 starts.
override=$XDG_RUNTIME_DIR/systemd/user/hyprhyde.service.d
mkdir -p "$override"
printf '[Service]\nExecStart=\nExecStart=/usr/bin/false\n' > "$override/fail.conf"
systemctl --user daemon-reload
systemctl --user start hyprhyde.service
check "the unit keeps retrying a daemon that fails at once" wait_for 60 restarted_times 8
systemctl --user stop hyprhyde.service
rm -r "$override"
systemctl --user daemon-reload

GSK_DEBUG=renderer $H daemon > $R/daemon.log 2>&1 &
daemon=$!
sleep 5
check "nothing on screen without hidden windows" is "$(bubbles)" 0

# Hide, hover and click on a numbered workspace.
alpha=$(open_window)
wait_for 10 focused "$alpha"
shot 01-window
$H hide
wait_for 20 bubble_count 1
check "hide parks the window in special:hyprhyde-1" is "$(workspace_of "$alpha")" special:hyprhyde-1
check "one bubble after hiding" is "$(bubbles)" 1
check "the bubble is 44 px across" is "$(bubble_size)" 44x44
check "the daemon draws with GTK's cairo renderer" \
    grep -q "Using renderer 'GskCairoRenderer'" $R/daemon.log
check "the daemon loads no GPU driver" not loads_gpu_driver $daemon
shot 02-bubble
pointer_to $X $Y
sleep 2
shot 03-hover
click
wait_for 20 on "$alpha" 1
check "a click restores the window to workspace 1" is "$(workspace_of "$alpha")" 1
check "a click focuses the restored window" is "$(active)" "$alpha"
wait_for 5 bubble_count 0
check "the bubble goes once its window is back" is "$(bubbles)" 0
shot 04-restored

# Bubbles stack and belong to their workspace.
beta=$(open_window)
gamma=$(open_window)
$H hide
sleep 3
$H hide
wait_for 10 bubble_count 2
check "two hidden windows stack two bubbles" is "$(bubbles)" 2
shot 05-stacked
dispatch "hl.dsp.focus({ workspace = 2 })"
wait_for 10 bubble_count 0
check "another workspace shows none of them" is "$(bubbles)" 0
dispatch "hl.dsp.focus({ workspace = 1 })"
wait_for 10 bubble_count 2
check "they come back with their workspace" is "$(bubbles)" 2

# The daemon under its systemd unit picks up what was hidden before, keeps a renderer named in
# its environment and logs to the journal; a second daemon leaves it running.
kill $daemon
wait $daemon
systemctl --user set-environment GSK_RENDERER=gl G_MESSAGES_DEBUG=all
systemctl --user start hyprhyde.service
wait_for 20 bubble_count 2
check "the daemon started by its unit shows the bubbles left from before" is "$(bubbles)" 2
daemon=$(unit_pid)
check "a renderer named in GSK_RENDERER is the one used" loads_gpu_driver $daemon
check "the daemon's GLib messages reach the journal" glib_logged
systemctl --user unset-environment GSK_RENDERER G_MESSAGES_DEBUG
timeout 30 $H daemon > $R/daemon-second.log 2>&1
check "a second daemon exits at once" is "$?" 0
check "the first daemon keeps running" kill -0 $daemon
check "the bubbles stay after a second daemon" is "$(bubbles)" 2

# A daemon that aborts comes back on its own.
kill -ABRT $daemon
wait_for 60 restarted $daemon
wait_for 20 bubble_count 2
check "the unit restarts a daemon killed by SIGABRT" restarted $daemon
check "the restarted daemon shows the bubbles again" is "$(bubbles)" 2

# Clicking the corner twice without moving restores both (focus warps the pointer by default).
hc eval 'hl.config({ cursor = { no_warps = true } })'
pointer_to $X $Y
click
wait_for 10 bubble_count 1
click
wait_for 10 bubble_count 0
check "two clicks on the corner restore both stacked windows" \
    is "$(workspace_of "$beta") $(workspace_of "$gamma")" "1 1"
hc eval 'hl.config({ cursor = { no_warps = false } })'

# A named workspace.
dispatch "hl.dsp.focus({ workspace = 'name:foo' })"
named=$(open_window)
$H hide
wait_for 10 bubble_count 1
check "a window hidden from workspace foo waits in special:hyprhyde-foo" \
    is "$(workspace_of "$named")" special:hyprhyde-foo
shot 06-named
pointer_to $X $Y
click
wait_for 10 on "$named" foo
check "a click restores it to workspace foo" is "$(workspace_of "$named")" foo
check "and focuses it" is "$(active)" "$named"

# A workspace name that ends in a bracket.
dispatch "hl.dsp.focus({ workspace = 'name:[dev]' })"
bracketed=$(open_window)
$H hide
wait_for 10 bubble_count 1
check "a window hides from workspace [dev]" \
    is "$(workspace_of "$bracketed")" "special:hyprhyde-[dev]"
pointer_to $X $Y
click
wait_for 10 on "$bracketed" "[dev]"
check "a click restores it to workspace [dev]" is "$(workspace_of "$bracketed")" "[dev]"

# A workspace keeps its windows and bubbles when its display name changes.
for origin in 5 name:notes; do
    dispatch "hl.dsp.focus({ workspace = '$origin' })"
    renamed=$(open_window)
    address=${origin#name:}
    dispatch "hl.dsp.workspace.rename({ workspace = '$origin', name = 'web-$address' })"
    $H hide
    wait_for 10 bubble_count 1
    pointer_to $X $Y
    click
    wait_for 10 focused "$renamed"
    check "a window hidden from workspace $address, renamed, comes back to it" \
        is "$(active) $(active_workspace)" "$renamed $address web-$address"
done
dispatch "hl.dsp.focus({ workspace = 8 })"
open_window > /dev/null
$H hide
wait_for 10 bubble_count 1
dispatch "hl.dsp.workspace.rename({ workspace = 8, name = 'mail' })"
open_window > /dev/null
sleep 3
check "renaming a workspace keeps its bubbles" is "$(bubbles)" 1

# Hyprland cuts event data at 1024 bytes. With these names the cut of an openwindow event falls
# inside a two-byte character for one of the two titles.
dispatch "hl.dsp.focus({ workspace = 7 })"
daemon=$(unit_pid)
long=$(printf 'é%.0s' $(seq 600))
open_window --app-id="$long" --title="$long" > /dev/null
open_window --app-id="$long" --title="a$long" > /dev/null
$H hide
wait_for 10 bubble_count 1
check "an event cut inside a character leaves the daemon running" \
    is "$(unit_pid) $(bubbles)" "$daemon 1"

# Fullscreen windows.
dispatch "hl.dsp.focus({ workspace = 3 })"
full=$(open_window)
dispatch "hl.dsp.window.fullscreen()"
sleep 3
$H hide
wait_for 10 bubble_count 1
check "a fullscreen window hides" is "$(workspace_of "$full")" special:hyprhyde-3
shot 07-fullscreen-hidden
pointer_to $X $Y
click
wait_for 10 on "$full" 3
check "it comes back to workspace 3" is "$(workspace_of "$full")" 3
check "it comes back focused" is "$(active)" "$full"
check "it comes back fullscreen" is "$(hc -j activewindow | jq .fullscreen)" 2
shot 08-fullscreen-restored
other=$(open_window)
wait_for 10 focused "$other"
$H hide
wait_for 10 bubble_count 1
dispatch "hl.dsp.focus({ window = [[address:$full]] })"
[ "$(hc -j activewindow | jq .fullscreen)" = 2 ] || dispatch "hl.dsp.window.fullscreen()"
sleep 3
shot 09-bubble-under-fullscreen
pointer_to $X $Y
click
sleep 3
check "a fullscreen window covers the bubble" is "$(workspace_of "$other")" special:hyprhyde-3
dispatch "hl.dsp.window.fullscreen()"
sleep 3
pointer_to $X $Y
click
wait_for 10 on "$other" 3
check "the bubble restores once nothing covers it" is "$(workspace_of "$other")" 3

# Two outputs: bubbles follow the focused one.
hc output create headless
sleep 5
second=$(hc -j monitors | jq -r '.[] | select(.name != "Virtual-1") | .name')
dispatch "hl.dsp.focus({ monitor = '$second' })"
sleep 3
open_window > /dev/null
$H hide
wait_for 10 bubble_count 1
check "the bubble shows on the focused second output" is "$(bubbles_on "$second")" 1
shot 10-second-output "$second"
dispatch "hl.dsp.focus({ monitor = 'Virtual-1' })"
wait_for 10 bubble_count 0
check "and leaves it when focus moves to the first" is "$(bubbles_on "$second")" 0

# The second output goes and comes back at once.
dispatch "hl.dsp.focus({ monitor = '$second' })"
wait_for 10 bubble_count 1
replugged=$(hc -j activeworkspace | jq -r .address)
hc --batch "output remove $second ; output create headless $second ; \
    dispatch hl.dsp.focus({ monitor = '$second' }) ; \
    dispatch hl.dsp.focus({ workspace = $replugged })"
wait_for 60 shown_on "$second"
check "the bubble is back on an output that was replugged" is "$(bubbles_on "$second")" 1
echo DONE >> $R/results.txt
