#!/usr/bin/env bash
# Makes a systemd Linux PC (x86-64) the CI runner for this repository only. Run it on that PC:
#
#   sudo bash setup-linux-runner.sh --register <file>   install, with a new registration
#   sudo bash setup-linux-runner.sh                     update; keeps the stored registration
#   sudo bash setup-linux-runner.sh --uninstall         remove everything it made
#
# <file> holds the runner's UUID and its token on a line each. It is deleted once the runner has them.
#
# Jobs run in rootless podman containers of the user "airs-cli-ci", which has no password, no sudo and
# no access to other people's home folders. root in a job is that user, not root on this PC.
# docs/TESTING.md ("Continuous integration") describes the runner.
set -euo pipefail

instance=https://git.cdot.io/
repository=cdot.io/prisma-airs-cli
image=registry.cdot.io/dockerhub/catthehacker/ubuntu:act-22.04

runner_version=13.3.0
runner_sha256=29c95bf65db9444abdd08851c46c26fd81fc6849033d2b055cadcedb1014c5de

# Two jobs at a time. The slice limits hold for all jobs together, whatever a job does.
jobs=2
job_options="--memory=18g --memory-swap=18g --cpus=8 --pids-limit=4096"
all_jobs_memory=40G
all_jobs_cpu=1600%
# Everything CI writes is on a disk image of this size. It takes only what is used.
disk_size=80G

# The only ports of this PC that jobs can reach: the runner's cache.
cache_port=38471
cache_proxy_port=38472

user=airs-cli-ci
home=/var/lib/$user
disk=/var/lib/$user-disk
mount_unit=/etc/systemd/system/$(systemd-escape --path --suffix=mount "$home")
prefix=/opt/$user
config=$prefix/config.yaml
service=$user.service
sysctl_file=/etc/sysctl.d/99-pasta-uploads.conf
unit=/etc/systemd/system/$service

say() { printf '==> %s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

slice_folder() { printf '/etc/systemd/system/user-%s.slice.d' "$1"; }

# The user's own systemd, which runs podman.
user_systemctl() {
    local id
    id=$(id -u "$user")
    runuser -u "$user" -- env HOME="$home" XDG_RUNTIME_DIR="/run/user/$id" \
        DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$id/bus" systemctl --user "$@"
}

check_pc() {
    [ "$(id -u)" = 0 ] || fail "run it with sudo"
    [ "$(uname -sm)" = "Linux x86_64" ] || fail "this script is for x86-64 Linux"
    [ -d /run/systemd/system ] || fail "this PC does not run systemd"
    local tool
    for tool in podman pasta nft mkfs.ext4 systemd-escape curl sha256sum runuser loginctl useradd usermod; do
        command -v "$tool" >/dev/null || fail "$tool is missing"
    done
}

stop_service() {
    [ -e "$unit" ] || return 0
    say "Stopping the runner (a running job gets one minute)"
    systemctl disable --now "$service"
}

# A block of 65536 IDs for the containers, above every block that is in use.
add_container_ids() {
    grep -q "^$user:" /etc/subuid && grep -q "^$user:" /etc/subgid && return
    local first
    first=$(cat /etc/subuid /etc/subgid | awk -F: 'BEGIN {m = 300000} $2 + $3 > m {m = $2 + $3} END {print m}')
    usermod --add-subuids "$first-$((first + 65535))" --add-subgids "$first-$((first + 65535))" "$user"
}

create_disk() {
    if [ ! -e "$disk/image" ]; then
        if [ -e "$disk" ] || [ -L "$disk" ]; then fail "$disk exists without its image; remove it first"; fi
        say "Creating a disk image that can grow to $disk_size"
        # A subvolume of its own keeps CI data out of the system's snapshots.
        if [ "$(stat -f -c %T /var/lib)" = btrfs ]; then
            btrfs subvolume create "$disk" >/dev/null
            chattr +C "$disk"
        else
            mkdir "$disk"
        fi
        chmod 700 "$disk"
        truncate -s "$disk_size" "$disk/image.new"
        mkfs.ext4 -q -m 0 "$disk/image.new"
        mv "$disk/image.new" "$disk/image"
    fi
    [ -d "$home" ] || mkdir -m 700 "$home"
    cat >"$mount_unit" <<UNIT
[Unit]
Description=Disk of the Forgejo runner for $repository

[Mount]
What=$disk/image
Where=$home
Type=ext4
Options=loop,discard,noatime
UNIT
    chmod 644 "$mount_unit"
    systemctl daemon-reload
    systemctl start "$(basename "$mount_unit")"
    mountpoint -q "$home" || fail "$home is not mounted"
}

create_user() {
    if id -u "$user" >/dev/null 2>&1; then
        [ "$(getent passwd "$user" | cut -d: -f6)" = "$home" ] || fail "a user named $user exists that this script did not make"
    else
        if [ -e "$home" ] || [ -L "$home" ]; then fail "$home exists without its user; remove it first"; fi
        say "Creating the user $user"
        useradd --system --user-group --home-dir "$home" --no-create-home \
            --shell /usr/bin/nologin --comment "prisma-airs-cli CI" "$user"
    fi
    create_disk
    [ -d "$home" ] && [ ! -L "$home" ] || fail "$home is not a folder"
    chown "$user:$user" "$home"
    chmod 700 "$home"
    add_container_ids
}

check_isolation() {
    say "Checking what $user can reach"
    local group other open=
    for group in wheel sudo docker libvirt root; do
        if id -nG "$user" | tr ' ' '\n' | grep -qx "$group"; then fail "$user is in the group $group; remove it"; fi
    done
    for other in /home/* /root; do
        [ -d "$other" ] || continue
        if runuser -u "$user" -- ls "$other" >/dev/null 2>&1; then
            printf 'CI jobs could read %s. Close it with: sudo chmod go-rx "%s"\n' "$other" "$other" >&2
            open=yes
        fi
    done
    [ -z "$open" ] || fail "close the folders above, then run this again (the runner is not running)"
}

install_runner() {
    say "Installing forgejo-runner $runner_version in $prefix"
    curl --proto '=https' --tlsv1.2 --retry 3 -fsSL -o "$download/forgejo-runner" \
        "https://code.forgejo.org/forgejo/runner/releases/download/v$runner_version/forgejo-runner-$runner_version-linux-amd64"
    printf '%s  %s\n' "$runner_sha256" "$download/forgejo-runner" | sha256sum -c - >/dev/null ||
        fail "wrong checksum for forgejo-runner"
    install -d -o root -g root -m 755 "$prefix"
    install -o root -g root -m 755 "$download/forgejo-runner" "$prefix/forgejo-runner"
    "$prefix/forgejo-runner" --version
}

write_config() {
    local uuid token
    if [ -n "$registration" ]; then
        # The last line may lack its newline.
        { read -r uuid && { read -r token || [ -n "$token" ]; }; } <"$registration" || fail "$registration needs two lines"
    else
        [ -f "$config" ] || fail "there is no stored registration; use --register <file>"
        uuid=$(awk '$1 == "uuid:" {print $2}' "$config")
        token=$(awk '$1 == "token:" {print $2}' "$config")
    fi
    [[ $uuid =~ ^[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}$ ]] || fail "that is not a runner UUID"
    [[ $token =~ ^[A-Za-z0-9_-]{20,}$ ]] || fail "that does not look like a runner token"

    # Jobs are in containers and never see this file.
    install -o root -g "$user" -m 640 /dev/null "$config.new"
    cat >"$config.new" <<YAML
log:
  level: info
runner:
  capacity: $jobs
  timeout: 3h
  shutdown_timeout: 1m
  labels:
    - "prisma-airs-cli:docker://$image"
cache:
  enabled: true
  dir: $home/cache
  host: host.containers.internal
  port: $cache_port
  proxy_port: $cache_proxy_port
container:
  network: ""
  privileged: false
  docker_host: "-"
  options: "$job_options"
  valid_volumes: []
server:
  connections:
    forgejo:
      url: $instance
      uuid: $uuid
      token: $token
YAML
    mv "$config.new" "$config"
    if [ -n "$registration" ]; then rm -f "$registration"; fi
}

# Jobs reach the internet and the network, but of this PC only name lookups and the runner's cache.
# Rootless containers connect as the user, so the rule can go by the user.
write_firewall() {
    local table=${user//-/_}
    cat >"$prefix/firewall.nft" <<RULES
table inet $table
delete table inet $table
table inet $table {
    chain output {
        type filter hook output priority 0; policy accept;
        meta skuid $(id -u "$user") fib daddr type local jump this_pc
    }
    chain this_pc {
        ct state established,related accept
        udp dport 53 accept
        tcp dport { 53, $cache_port, $cache_proxy_port } accept
        reject
    }
}
RULES
    chmod 644 "$prefix/firewall.nft"
    nft -c -f "$prefix/firewall.nft" || fail "the firewall rules are not valid"
}

# Some desktops lower tcp_notsent_lowat. pasta, which connects the containers, then uploads at well
# under 1 MB/s. This is the kernel's own default, and it applies to the whole PC.
fix_uploads() {
    say "Setting net.ipv4.tcp_notsent_lowat to the kernel's default"
    echo 'net.ipv4.tcp_notsent_lowat = 4294967295' >"$sysctl_file"
    chmod 644 "$sysctl_file"
    sysctl -q -p "$sysctl_file"
}

start_podman() {
    say "Limiting all jobs together to $all_jobs_memory of memory and $all_jobs_cpu CPU"
    local id folder tries=0
    id=$(id -u "$user")
    folder=$(slice_folder "$id")
    # The user's systemd must not start before the disk is there.
    install -d -m 755 "/etc/systemd/system/user@$id.service.d"
    printf '[Unit]\nRequiresMountsFor=%s\n' "$home" >"/etc/systemd/system/user@$id.service.d/50-$user.conf"
    install -d -m 755 "$folder"
    cat >"$folder/50-$user.conf" <<UNIT
[Slice]
MemoryMax=$all_jobs_memory
MemorySwapMax=0
CPUQuota=$all_jobs_cpu
CPUWeight=20
UNIT
    chmod 644 "$folder/50-$user.conf"
    systemctl daemon-reload
    loginctl enable-linger "$user"
    systemctl start "user@$id.service"
    until user_systemctl enable --now podman.socket 2>"$download/podman.log"; do
        tries=$((tries + 1))
        [ "$tries" -lt 15 ] || { cat "$download/podman.log" >&2; fail "podman does not start for $user"; }
        sleep 1
    done
}

start_service() {
    say "Starting the runner; it also starts when the PC does"
    local id
    id=$(id -u "$user")
    cat >"$unit" <<UNIT
[Unit]
Description=Forgejo runner for $repository
RequiresMountsFor=$home
Requires=user@$id.service
After=user@$id.service network-online.target
Wants=network-online.target
StartLimitIntervalSec=0

[Service]
User=$user
Group=$user
WorkingDirectory=$home
Environment=HOME=$home
Environment=XDG_RUNTIME_DIR=/run/user/$id
Environment=DOCKER_HOST=unix:///run/user/$id/podman/podman.sock
# Without the rules the runner does not start.
ExecStartPre=+$(command -v nft) -f $prefix/firewall.nft
ExecStart=$prefix/forgejo-runner daemon --config $config
Restart=always
RestartSec=30
TimeoutStopSec=90
NoNewPrivileges=yes
ProtectSystem=full
InaccessiblePaths=/home /root
PrivateTmp=yes
MemoryMax=4G

[Install]
WantedBy=multi-user.target
UNIT
    chmod 644 "$unit"
    systemctl daemon-reload
    systemctl enable --now "$service"
    sleep 12
    say "Last lines of its log"
    journalctl -u "$service" -n 8 --no-pager -o cat
    if [ "$(systemctl show "$service" -p ActiveState --value)" != active ] ||
        [ "$(systemctl show "$service" -p NRestarts --value)" != 0 ]; then
        fail "the runner does not stay up; see the lines above"
    fi
}

uninstall() {
    local answer id
    printf 'This removes the user %s with %s, %s and the runner service. Continue? [y/N] ' "$user" "$home" "$prefix"
    read -r answer </dev/tty
    [ "$answer" = y ] || fail "nothing was removed"
    if id -u "$user" >/dev/null 2>&1; then
        [ "$(getent passwd "$user" | cut -d: -f6)" = "$home" ] || fail "a user named $user exists that this script did not make"
    fi
    stop_service
    rm -f "$unit"
    if id=$(id -u "$user" 2>/dev/null); then
        loginctl disable-linger "$user" || true
        systemctl stop "user@$id.service" || true
        loginctl terminate-user "$user" 2>/dev/null || true
        rm -f "$(slice_folder "$id")/50-$user.conf"
        rmdir "$(slice_folder "$id")" 2>/dev/null || true
        rm -f "/etc/systemd/system/user@$id.service.d/50-$user.conf"
        rmdir "/etc/systemd/system/user@$id.service.d" 2>/dev/null || true
        if mountpoint -q "$home"; then systemctl stop "$(basename "$mount_unit")"; fi
        ! mountpoint -q "$home" || fail "$home is still in use; restart the PC and run this again"
        rm -f "$mount_unit"
        rmdir /var/lib/airs-cli-ci
        rm -rf /var/lib/airs-cli-ci-disk
        userdel "$user"
    fi
    nft delete table inet "${user//-/_}" 2>/dev/null || true
    rm -rf /opt/airs-cli-ci
    rm -f "$sysctl_file"
    systemctl daemon-reload
    say "Removed. Also delete the runner at $instance$repository/settings/actions/runners"
}

main() {
    registration=
    case "${1:-}" in
        "") ;;
        --register)
            registration=${2:-}
            [ -n "$registration" ] && [ -f "$registration" ] || fail "--register needs the file with the UUID and the token"
            registration=$(realpath -- "$registration")
            ;;
        --uninstall) ;;
        *) fail "usage: setup-linux-runner.sh [--register <file> | --uninstall]" ;;
    esac
    check_pc
    if [ "${1:-}" = --uninstall ]; then
        uninstall
        return
    fi
    download=$(mktemp -d)
    trap 'rm -rf "$download"' EXIT
    cd /
    stop_service
    create_user
    check_isolation
    install_runner
    write_config
    write_firewall
    fix_uploads
    start_podman
    start_service
    say "Done. $instance$repository/settings/actions/runners should show the runner as idle"
}

# Everything is read before anything runs.
main "$@"
exit
