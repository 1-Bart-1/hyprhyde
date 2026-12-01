# Install hyprhyde as the package does, start root's systemd user manager and Hyprland on the
# guest's display, then run the scenarios against them.
R=/e/results
install -m755 /e/hyprhyde /usr/bin/hyprhyde
install -m644 /e/hyprhyde.service /usr/lib/systemd/user/hyprhyde.service
udevadm settle
seatd -g root > $R/seatd.log 2>&1 &
systemctl start user@0.service
export LIBSEAT_BACKEND=seatd XDG_RUNTIME_DIR=/run/user/0 HOME=/root
export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
mkdir -p /root/.config/gtk-4.0
printf '[Settings]\ngtk-icon-theme-name=Papirus-Dark\n' > /root/.config/gtk-4.0/settings.ini
Hyprland --i-am-really-stupid -c /e/hyprland.lua > $R/hyprland-stdout.log 2>&1 &
for _ in $(seq 240); do
    timeout 5 hyprctl -i 0 version > /dev/null 2>&1 && break
    sleep 0.5
done
HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr)
export HYPRLAND_INSTANCE_SIGNATURE WAYLAND_DISPLAY=wayland-1
systemctl --user import-environment HYPRLAND_INSTANCE_SIGNATURE WAYLAND_DISPLAY
. /e/lib.sh
. /e/scenarios.sh
cp $XDG_RUNTIME_DIR/hypr/*/hyprland.log $R/
journalctl -b --no-pager > $R/journal.log
