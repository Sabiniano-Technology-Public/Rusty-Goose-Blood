#!/usr/bin/env bash
# Run the mandatory Landlock test in a disposable Linux guest. The host may
# itself be a container without Landlock. No host mounts, KVM or network.
set -euo pipefail
work=${1:?temporary directory required}
testbin=${2:?part test executable required}
test -x "$testbin"
mkdir -p "$work"/{packages,tools,fs/{bin,dev,proc,sys,tmp,usr,lib,lib64,etc}}
tools=$work/tools
fs=$work/fs
(
  cd "$work/packages"
  apt-get -s --no-install-recommends install qemu-system-x86 seabios > plan
  awk '/^Inst / { print $2 }' plan > names
  kernel=$(apt-cache depends linux-image-cloud-amd64 | awk '/Depends: linux-image-[0-9].*cloud-amd64$/ {print $2; exit}')
  test -n "$kernel"
  printf '%s\n' "$kernel" busybox-static cpio qemu-system-x86 qemu-system-data seabios >> names
  sort -u names | xargs apt-get download
  for file in ./*.deb; do dpkg-deb -x "$file" "$tools"; done
)
grep -qx 'CONFIG_SECURITY_LANDLOCK=y' "$tools"/boot/config-*
cp "$(find "$tools" -type f -name busybox -executable -size +500k -print -quit)" "$fs/bin/"
cp /bin/bash "$fs/bin/bash"
cp "$testbin" "$fs/part"
# Only the system runtime for bash and the unmodified Rust test binary.
ldd /bin/bash "$testbin" | awk '{for(i=1;i<=NF;i++) if($i~/^\// && $i!~/:$/)print $i}' | sort -u > "$work/libs"
while read -r lib; do
  case "$lib" in /lib/*|/lib64/*|/usr/lib/*) cp -L --parents "$lib" "$fs";; *) exit 1;; esac
done < "$work/libs"
cat >"$fs/init" <<'INIT'
#!/bin/busybox sh
export PATH=/bin
/bin/busybox mount -t devtmpfs devtmpfs /dev
exec </dev/console >/dev/console 2>&1
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox ip link set lo up
export CI=true TMPDIR=/tmp HOME=/tmp
/bin/busybox uname -r
if /part --exact the_sandbox_holds --nocapture > /tmp/result 2>&1 &&
   /bin/busybox grep -q '1 passed; 0 failed; 0 ignored' /tmp/result; then
  /bin/busybox cat /tmp/result
  echo LANDLOCK_TEST_PASSED
else
  /bin/busybox cat /tmp/result
  echo LANDLOCK_TEST_FAILED
fi
/bin/busybox poweroff -f
INIT
chmod 755 "$fs/init" "$fs/bin/busybox" "$fs/bin/bash" "$fs/part"
"$fs/bin/busybox" sh -n "$fs/init"
grep '^CONFIG_BINFMT_SCRIPT=' "$tools"/boot/config-*
ls -l "$fs/bin" "$fs/init" "$fs/part"
(
  cd "$fs"
  find . -print0 | "$tools/usr/bin/cpio" --null --create --owner 0:0 --format=newc | gzip -1 > "$work/initrd"
)
export LD_LIBRARY_PATH="$tools/usr/lib/x86_64-linux-gnu"
export QEMU_MODULE_DIR="$tools/usr/lib/x86_64-linux-gnu/qemu"
timeout 120 "$tools/usr/bin/qemu-system-x86_64" -no-user-config -nodefaults \
  -accel tcg -cpu max -m 384 -smp 1 -display none -serial stdio -nic none -no-reboot \
  -L "$tools/usr/share/qemu" -bios "$tools/usr/share/seabios/bios-256k.bin" \
  -kernel "$tools"/boot/vmlinuz-* -initrd "$work/initrd" \
  -append 'console=ttyS0 rdinit=/bin/busybox quiet panic=1 lsm=landlock -- sh /init' | tee "$work/serial"
grep -q '^LANDLOCK_TEST_PASSED' "$work/serial"
