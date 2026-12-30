/// Collect a macOS sample in the persistent SSH exec shell. Retain only the
/// previous interface counters and their timestamp between samples.
fn build_darwin_metrics_command() -> String {
    r#"
export LC_ALL=C

sample_time=$(date +%s)
interfaces=$(netstat -ibn 2>/dev/null | awk '
  # Each interface can have several address rows. Only the link row is unique
  # and includes counters even when there is no hardware address.
  $3 ~ /^<Link#[0-9]+>$/ && $1 !~ /^lo[0-9]+\*?$/ &&
    $(NF-4) ~ /^[0-9]+$/ && $(NF-1) ~ /^[0-9]+$/ {
      sub(/\*$/, "", $1)
      printf "%s|%s|%s\n", $1, $(NF-4), $(NF-1)
    }')
elapsed=$((sample_time - ${darwin_previous_time:-sample_time}))
printf '%s\n' "__IFACE_RATES_START__"
printf '%s\n' "${darwin_previous_interfaces-}" "__CURRENT__" "$interfaces" |
  awk -F'|' -v elapsed="$elapsed" '
    $0 == "__CURRENT__" { current=1; next }
    NF != 3 { next }
    !current { rx[$1]=$2; tx[$1]=$3; next }
    {
      rx_rate=(elapsed > 0 && $1 in rx && $2 >= rx[$1]) ? ($2-rx[$1])/elapsed : 0
      tx_rate=(elapsed > 0 && $1 in tx && $3 >= tx[$1]) ? ($3-tx[$1])/elapsed : 0
      sum_rx+=rx_rate; sum_tx+=tx_rate
      printf "%s|%s|%s|%.2f|%.2f\n", $1, $2, $3, rx_rate, tx_rate
    }
    END { printf "__IFACE_RATES_END__\n__RATES__%.2f|%.2f\n", sum_rx, sum_tx }'
darwin_previous_time=$sample_time
darwin_previous_interfaces=$interfaces
printf '__IFACES__%s\n' "$(printf '%s\n' "$interfaces" | cut -d'|' -f1 | paste -sd, -)"

os_version=$(sw_vers -productVersion 2>/dev/null)
boot_time=$(sysctl -n kern.boottime 2>/dev/null | awk -F '[ =,{}]+' '$2 == "sec" { print $3 }')
load=$(sysctl -n vm.loadavg 2>/dev/null | tr -d '{}' | awk 'NF >= 3 { printf "%s, %s, %s", $1, $2, $3 }')
host_ip=$(printf '%s\n' "${SSH_CONNECTION-}" | awk '{ print $3 }')
printf '%s\n' "__PLATFORM__darwin" "__OS__macOS${os_version:+ $os_version}" \
  "__KERNEL_NAME__$(uname -s)" "__KERNEL_VERSION__$(uname -r)" "__ARCH__$(uname -m)" \
  "__HOSTNAME__$(hostname)" "__IP__$host_ip" "__LOAD__$load"
if [ -n "$boot_time" ] && [ "$sample_time" -ge "$boot_time" ]; then
  printf '__UPTIME_SECONDS__%s\n' "$((sample_time-boot_time))"
fi

# top's first sample covers time since boot; use the subsequent one-second sample.
top -l 2 -s 1 -n 0 -F -R -stats pid 2>/dev/null | awk '
  /^CPU usage:/ && ++sample == 2 {
    user=$3+0; kernel=$5+0; idle=$7+0
    printf "__CPU__%.2f\n__CPU_USAGE__%.2f|%.2f|0|%.2f|0|0|0|0\n", 100-idle, user, kernel, idle
  }'
cpu_model=$(sysctl -n machdep.cpu.brand_string 2>/dev/null)
cpu_cores=$(sysctl -n hw.ncpu 2>/dev/null)
printf '%s\n' "__CPUINFO_START__" "$cpu_model|$cpu_cores|-|-|-" "__CPUINFO_END__"

vm_stat 2>/dev/null | awk -v total="$(sysctl -n hw.memsize 2>/dev/null)" '
  NR == 1 && /page size of [0-9]+ bytes/ {
    sub(/^.*page size of /, ""); page_size=$1+0
  }
  /^Anonymous pages:/ { anonymous=$NF+0 }
  /^Pages purgeable:/ { purgeable=$NF+0 }
  /^Pages wired down:/ { wired=$NF+0 }
  /^Pages occupied by compressor:/ { compressed=$NF+0 }
  END {
    if (page_size <= 0 || total <= 0 || wired <= 0) exit
    # Exclude reclaimable filesystem cache and count compressed pages at their physical size.
    used=(anonymous+wired+compressed-purgeable)*page_size
    if (used < 0) used=0
    if (used > total) used=total
    available=total-used
    printf "__MEM_BYTES__%.0f|%.0f|%.0f|%.2f\n", used, total, available, used*100/total
  }'
sysctl -n vm.swapusage 2>/dev/null | awk '
  function bytes(value) {
    if (value ~ /[Tt]$/) return value * 1099511627776
    if (value ~ /[Gg]$/) return value * 1073741824
    if (value ~ /[Mm]$/) return value * 1048576
    if (value ~ /[Kk]$/) return value * 1024
    return value+0
  }
  $1 == "total" && $4 == "used" && $7 == "free" {
    total=bytes($3); used=bytes($6); available=bytes($9)
    percent=(total > 0) ? used*100/total : 0
    printf "__SWAP_BYTES__%.0f|%.0f|%.0f|%.2f\n", used, total, available, percent
  }'

printf '%s\n' "__FILESYSTEMS_START__"
apfs_devices=$(mount -t apfs 2>/dev/null | awk '{ printf "%s ", $1 }')
df -klP 2>/dev/null | awk -v devices="$apfs_devices" '
  BEGIN {
    count=split(devices, device_names, " ")
    for (i=1; i<=count; i++) apfs[device_names[i]]=1
  }
  NR > 1 && match($0, /[[:space:]]+[0-9]+[[:space:]]+[0-9]+[[:space:]]+[0-9]+[[:space:]]+[0-9]+%[[:space:]]+/) {
    device=substr($0, 1, RSTART-1)
    columns=substr($0, RSTART, RLENGTH)
    mount_point=substr($0, RSTART+RLENGTH)
    sub(/^[[:space:]]+/, "", columns)
    split(columns, space, /[[:space:]]+/)
    total=space[1]+0; used=space[2]+0; available=space[3]+0; capacity=space[4]
    if (total <= 0) next
    # APFS df mixes volume usage with shared container capacity and free space.
    if (device in apfs) {
      if (available > total) available=total
      used=total-available
      capacity=sprintf("%.1f%%", used*100/total)
    }
    printf "%s|%.0fK|%.0fK|%s|%.0fK|%s\n", device, total, used, capacity, available, mount_point
  }'
printf '%s\n' "__FILESYSTEMS_END__"

procs=$(ps -axww -o pid=,user=,rss=,pcpu=,pmem=,command= 2>/dev/null | awk -v cores="$cpu_cores" '
  NF >= 6 {
    args=$6
    for (i=7; i<=NF; i++) args=args " " $i
    gsub(/[|\r]/, " ", args)
    cpu=cores > 0 ? $4/cores : $4
    printf "%s|%s|%.1fM|%.1f|%s|%s\n", $1, $2, $3/1024, cpu, $5, substr(args, 1, 200)
  }')
__SELECT_PROCESS_ROWS__
printf '%s\n' "__PROCS_START__" "$procs" "__PROCS_END__" "__FILETERM_METRICS_COMPLETE__"
"#
    .replace("__SELECT_PROCESS_ROWS__", select_posix_process_rows_script())
}
