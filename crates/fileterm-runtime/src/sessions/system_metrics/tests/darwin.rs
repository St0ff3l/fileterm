use super::{build_posix_collector_metrics_command, parse_system_metrics};
use std::process::Command;

#[test]
fn darwin_collector_parses_native_formats_and_network_counter_changes() {
    let fixture = r#"
sw_vers() { echo '27.2'; }
date() { echo "$fixture_time"; }
sysctl() {
  case "$2" in
    kern.boottime) echo '{ sec = 900, usec = 123456 } Thu Jan  1 00:15:00 1970' ;;
    vm.loadavg) echo '{ 2.09 1.93 1.69 }' ;;
    hw.ncpu) echo 8 ;;
    hw.memsize) echo 17179869184 ;;
    machdep.cpu.brand_string) echo 'Apple Silicon' ;;
    vm.swapusage) echo 'total = 2.00G  used = 512.00M  free = 1536.00M  (encrypted)' ;;
  esac
}
vm_stat() {
  printf '%s\n' 'Mach Virtual Memory Statistics: (page size of 16384 bytes)' \
    'Anonymous pages:             600000.' 'Pages purgeable:               20000.' \
    'Pages wired down:            100000.' 'Pages occupied by compressor:  50000.'
}
top() {
  printf '%s\n' 'CPU usage: 25.00% user, 25.00% sys, 50.00% idle' \
    'CPU usage: 10.00% user, 5.00% sys, 85.00% idle'
}
mount() {
  printf '%s\n' '/dev/disk3s1s1 on / (apfs, sealed, local, read-only)' \
    '/dev/disk3s5 on /System/Volumes/Data (apfs, local)' \
    '/dev/disk8s2 on /Volumes/APFS External (apfs, local)'
}
df() {
  printf '%s\n' 'Filesystem 1024-blocks Used Available Capacity Mounted on' \
    '/dev/disk3s1s1 482797652 13442096 12632384 52% /' \
    '/dev/disk3s5 482797652 436145452 12632384 98% /System/Volumes/Data' \
    '/dev/disk8s2 1048576 100 786432 1% /Volumes/APFS External' \
    '/dev/disk4s1 1048576 524288 262144 67% /Volumes/Media | Backup'
}
netstat() {
  printf '%s\n' 'Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes Coll' \
    'lo0 16384 <Link#1> 1 0 9999 1 0 9999 0' \
    "en0 1500 <Link#2> 00:00:5e:00:53:01 1 0 $fixture_rx 1 0 $fixture_tx 0" \
    "en0 1500 192.0.2 192.0.2.10 1 - $fixture_rx 1 - $fixture_tx -" \
    'utun0* 1500 <Link#3> 1 0 99 1 0 100 0'
}
ps() { echo '10 fixture 1024 20.0 1.0 fixture-process'; }
fixture_time=1000 fixture_rx=1000 fixture_tx=2000
"#;
    let command = build_posix_collector_metrics_command("darwin");
    let output = Command::new("sh")
        .args([
            "-c",
            &format!(
                "{fixture}\n{command}\n\
                 fixture_time=1002 fixture_rx=1200 fixture_tx=400\n{command}"
            ),
        ])
        .output()
        .expect("start Darwin metrics fixture");
    assert!(output.status.success());
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = String::from_utf8(output.stdout).unwrap();
    let mut samples = output.split("__FILETERM_METRICS_COMPLETE__");
    let first = parse_system_metrics(samples.next().unwrap(), "unknown");
    let second = parse_system_metrics(samples.next().unwrap(), "unknown");

    assert_eq!(first["platform"], "darwin");
    assert_eq!(first["identity"]["osName"], "macOS 27.2");
    assert_eq!(first["uptimeSeconds"], 100);
    assert_eq!(first["load"], "2.09, 1.93, 1.69");
    assert_eq!(first["cpuPercent"], 15.0);
    assert_eq!(first["memoryRaw"]["usedBytes"], 11_960_320_000.0);
    assert_eq!(first["swapRaw"]["usedBytes"], 536_870_912.0);
    assert_eq!(first["swapPercent"], 25.0);
    let filesystems = first["fileSystemRows"].as_array().unwrap();
    assert_eq!(filesystems[0]["size"], "494.4 GB");
    assert_eq!(filesystems[0]["used"], "481.4 GB");
    assert_eq!(filesystems[0]["usagePercent"], "97.4%");
    assert_eq!(filesystems[0]["available"], "12.9 GB");
    assert_eq!(
        filesystems[1]["usagePercent"],
        filesystems[0]["usagePercent"]
    );
    assert_eq!(filesystems[2]["mountPoint"], "/Volumes/APFS External");
    assert_eq!(filesystems[2]["usagePercent"], "25.0%");
    assert_eq!(filesystems[3]["mountPoint"], "/Volumes/Media | Backup");
    assert_eq!(filesystems[3]["used"], "536.9 MB");
    assert_eq!(filesystems[3]["usagePercent"], "67%");
    assert_eq!(first["diskRows"][0]["usage"], "12.9 GB/494.4 GB");
    assert_eq!(
        first["networkInterfaces"],
        serde_json::json!(["all", "en0", "utun0"])
    );
    assert_eq!(first["networkRawByInterface"]["all"]["rxBytes"], 1099.0);
    assert_eq!(
        first["networkRawByInterface"]["all"]["rxBytesPerSecond"],
        0.0
    );
    assert_eq!(
        second["networkRawByInterface"]["en0"]["rxBytesPerSecond"],
        100.0
    );
    assert_eq!(
        second["networkRawByInterface"]["en0"]["txBytesPerSecond"],
        0.0
    );
    assert_eq!(
        second["networkRawByInterface"]["all"]["rxBytesPerSecond"],
        100.0
    );
}
