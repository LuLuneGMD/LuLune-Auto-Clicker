#!/bin/sh
# Load uinput now and at every boot, then apply the udev rule shipped with the
# package so Wayland sessions work without a reboot.
set -e
if [ -d /etc/modules-load.d ]; then
  echo uinput > /etc/modules-load.d/rustclicker-uinput.conf
fi
modprobe uinput 2>/dev/null || true
if command -v udevadm >/dev/null 2>&1; then
  udevadm control --reload-rules 2>/dev/null || true
  udevadm trigger --subsystem-match=misc --subsystem-match=input 2>/dev/null || true
fi
exit 0
