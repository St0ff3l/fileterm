//! Serial controls share platform checks with the save path. Tests also
//! exercise them against each desktop target without opening a device.
use super::number;
use crate::tr;
use serde_json::Value;
use std::env::consts::OS;

pub(super) fn extended_parity_on(form: &Value, platform: &str) -> bool {
    matches!(platform, "windows" | "linux")
        || (platform == "macos" && number(&form["dataBits"]) == Some(7))
}

pub(in crate::editor) fn supports_extended_parity(form: &Value) -> bool {
    extended_parity_on(form, OS)
}

pub(super) fn half_duplex_on(form: &Value, platform: &str) -> bool {
    matches!(platform, "linux" | "macos") && form["flowControl"] != "hardware"
}

pub(in crate::editor) fn supports_rs485(form: &Value) -> bool {
    half_duplex_on(form, OS)
}

fn mac_parity(zh: bool) -> &'static str {
    tr(
        zh,
        "macOS 的标记/空格校验模拟仅支持 7 数据位，请将数据位设为 7。",
        "macOS mark/space parity emulation only supports 7 data bits; set data bits to 7.",
    )
}

fn flow_conflict(zh: bool) -> &'static str {
    tr(
        zh,
        "RS-485 半双工不能与硬件流控同时启用。",
        "RS-485 half duplex cannot be combined with hardware flow control.",
    )
}

fn unsupported_half_duplex(zh: bool) -> &'static str {
    tr(
        zh,
        "当前平台暂不支持内置 RS-485 半双工控制，请使用驱动或外部转换器。",
        "Built-in RS-485 half-duplex control is not supported on this platform; use the driver or an external converter.",
    )
}

pub(in crate::editor) fn parity_error(form: &Value, zh: bool) -> Option<&'static str> {
    if supports_extended_parity(form) || !matches!(form["parity"].as_str(), Some("mark" | "space"))
    {
        return None;
    }
    Some(if cfg!(target_os = "macos") {
        mac_parity(zh)
    } else {
        tr(
            zh,
            "当前平台或串口驱动不支持标记/空格校验，请选择无、奇或偶校验",
            "This platform or serial driver does not support mark/space parity; choose none, odd, or even",
        )
    })
}

pub(in crate::editor) fn rs485_error(form: &Value, zh: bool) -> Option<&'static str> {
    if form["rs485Mode"] != "half-duplex" || supports_rs485(form) {
        return None;
    }
    Some(if form["flowControl"] == "hardware" {
        flow_conflict(zh)
    } else {
        unsupported_half_duplex(zh)
    })
}

pub(super) fn error(form: &Value, zh: bool) -> Option<&'static str> {
    parity_error(form, zh).or_else(|| rs485_error(form, zh))
}

// The baud rate uses a text input in Tauri. Other numeric controls are
// integer type=number inputs with step=1 and live bounds.
pub(super) const LIMITS: &[(&str, u64, u64)] = &[
    ("serialCharDelayMs", 0, 60_000),
    ("serialLineDelayMs", 0, 60_000),
    ("rs485DelayRtsBeforeSendMs", 0, 60_000),
    ("rs485DelayRtsAfterSendMs", 0, 60_000),
    ("serialReceiveIdleTimeoutMs", 250, 600_000),
    ("serialWriteTimeoutMs", 250, 600_000),
    ("serialTransferMaxFileBytes", 1 << 20, 64 << 30),
    ("serialTransferMaxBatchBytes", 1 << 20, 256 << 30),
    ("serialTransferMaxFiles", 1, 4096),
    ("reconnectMaxAttempts", 0, u32::MAX as u64),
];

pub(in crate::editor) fn range(key: &str) -> Option<(u64, u64)> {
    LIMITS
        .iter()
        .find(|(field, _, _)| *field == key)
        .map(|(_, min, max)| (*min, *max))
}

pub(super) fn range_error(key: &str, min: u64, max: u64, zh: bool) -> String {
    let label = match key {
        "dataBits" => {
            return tr(
                zh,
                "串口数据位必须是 5、6、7 或 8",
                "Serial data bits must be 5, 6, 7, or 8",
            )
            .into();
        }
        "stopBits" => {
            return tr(
                zh,
                "串口停止位必须是 1 或 2",
                "Serial stop bits must be 1 or 2",
            )
            .into();
        }
        "rs485DelayRtsBeforeSendMs" | "rs485DelayRtsAfterSendMs" => {
            return tr(
                zh,
                "串口 RS-485 RTS 延迟必须在 0 到 60000 毫秒之间。",
                "Serial RS-485 RTS delays must be between 0 and 60000 milliseconds.",
            )
            .into();
        }
        "serialReceiveIdleTimeoutMs" => {
            return tr(
                zh,
                "串口接收空闲超时必须在 250 到 600000 毫秒之间。",
                "Serial receive idle timeout must be between 250 and 600000 milliseconds.",
            )
            .into();
        }
        "serialWriteTimeoutMs" => {
            return tr(
                zh,
                "串口写入超时必须在 250 到 600000 毫秒之间。",
                "Serial write timeout must be between 250 and 600000 milliseconds.",
            )
            .into();
        }
        "serialCharDelayMs" => tr(zh, "逐字符延迟（毫秒）", "Per-character delay (ms)"),
        "serialLineDelayMs" => tr(zh, "逐行延迟（毫秒）", "Per-line delay (ms)"),
        "serialTransferMaxFileBytes" => tr(
            zh,
            "单文件接收上限（字节）",
            "Max received file size (bytes)",
        ),
        "serialTransferMaxBatchBytes" => tr(
            zh,
            "批量接收总上限（字节）",
            "Max received batch size (bytes)",
        ),
        "serialTransferMaxFiles" => tr(zh, "批量接收文件数上限", "Max files per received batch"),
        "reconnectMaxAttempts" => tr(zh, "最大重连次数", "Maximum reconnect attempts"),
        _ => key,
    };
    format!("{label} · {min}–{max}")
}

pub(in crate::editor) fn accepts(key: &str, text: &str) -> bool {
    if key == "baudRate" {
        text.len() <= 10 && text.bytes().all(|c| c.is_ascii_digit())
    } else {
        text.strip_prefix('-')
            .unwrap_or(text)
            .bytes()
            .all(|c| c.is_ascii_digit())
    }
}

impl super::Editor {
    pub(in crate::editor) fn serial_input(&mut self, key: &'static str, text: &str) {
        if self.busy() || self.form["type"] != "serial" || !accepts(key, text) {
            return;
        }
        let raw = if text.is_empty() || text.starts_with('-') {
            0
        } else {
            text.parse::<u64>().unwrap_or(u64::MAX)
        };
        if key == "baudRate" {
            self.change(key, raw.into());
            return;
        }
        let Some((mut min, max)) = range(key) else {
            return;
        };
        if key == "serialTransferMaxBatchBytes" {
            min = number(&self.form["serialTransferMaxFileBytes"])
                .unwrap_or(min)
                .clamp(min, max);
        }
        let n = raw.clamp(min, max);
        self.change(key, n.into());
        if key == "serialTransferMaxFileBytes"
            && number(&self.form["serialTransferMaxBatchBytes"]).unwrap_or_default() < n
        {
            self.change("serialTransferMaxBatchBytes", n.into());
        }
    }
}

// Match localizeSerialTerminalText for connection tests. Device identity errors
// may include paths other than the configured one (including multiple matches).
pub(in crate::editor) fn test_failure(raw: &str, zh: bool, masked: bool) -> String {
    let raw = raw.trim();
    let raw = raw.strip_prefix("command error: ").unwrap_or(raw);
    let prefix = tr(zh, "测试连接失败：", "Test connection failed: ");
    for (start, end, english) in [
        (
            "串口设备 ",
            " 已被其他程序占用。",
            "Serial device {} is already in use by another program.",
        ),
        (
            "串口设备 ",
            " 不存在、不可用或已断开。",
            "Serial device {} does not exist, is unavailable, or has been disconnected.",
        ),
        (
            "无法访问串口 ",
            "：权限不足。Linux 请将当前用户加入 dialout 组；Windows/macOS 请确认驱动和设备访问权限。",
            "Unable to access serial port {}: check the device driver and system permissions.",
        ),
        (
            "串口设备身份未找到匹配端口（当前配置：",
            "）",
            "No serial device matches the saved identity (configured path: {}).",
        ),
        (
            "串口设备身份匹配到多个端口，请在连接设置中重新选择（",
            "）",
            "The saved identity matches multiple serial devices; choose one again: {}",
        ),
        (
            "串口设备身份扫描失败：",
            "",
            "Serial device identity scan failed: {}",
        ),
        (
            "应用 Linux RS-485 配置失败：",
            "",
            "Unable to apply Linux RS-485 settings: {}",
        ),
        (
            "读取 Linux RS-485 生效配置失败：",
            "",
            "Unable to read back effective Linux RS-485 settings: {}",
        ),
        (
            "配置 macOS RS-485 软件 RTS 失败：",
            "",
            "Unable to configure macOS software RTS for RS-485: {}",
        ),
    ] {
        if let Some(detail) = raw.strip_prefix(start).and_then(|s| s.strip_suffix(end)) {
            let detail = if masked { "••••" } else { detail };
            return if zh {
                format!("{prefix}{start}{detail}{end}")
            } else {
                format!("{prefix}{}", english.replace("{}", detail))
            };
        }
    }
    let english = match raw {
        "当前平台暂不支持内置 RS-485 半双工控制，请使用驱动或外部转换器" =>
        {
            return format!("{prefix}{}", unsupported_half_duplex(zh));
        }
        "串口 RS-485 半双工不能与硬件流控同时启用" => {
            return format!("{prefix}{}", flow_conflict(zh));
        }
        "macOS 的标记/空格校验模拟仅支持 7 数据位，请将数据位设为 7" => {
            return format!("{prefix}{}", mac_parity(zh));
        }
        "串口设备身份扫描超时" => "Serial device identity scan timed out.",
        "串口设备没有序列号，端口变化后请重新选择" => {
            "This adapter has no serial number. Select the port again if its name changes."
        }
        "串口校验位必须是无、奇、偶、标记或空格校验" => {
            "Serial parity must be none, odd, even, mark, or space"
        }
        "串口流控必须是无、软件或硬件流控" => {
            "Serial flow control must be none, software, or hardware"
        }
        "串口 RS-485 模式无效" => "The serial RS-485 mode is invalid.",
        "当前平台或串口驱动不支持标记/空格校验，请选择无、奇或偶校验" => {
            "This platform or serial driver does not support mark/space parity; choose none, odd, or even"
        }
        _ if masked
            && !matches!(
                raw,
                "Connection test already in progress"
                    | "Connection test cooldown active; please wait before retrying"
            ) =>
        {
            return format!(
                "{prefix}{}",
                tr(
                    zh,
                    "串口错误（详情已隐藏）",
                    "Serial error (details hidden)"
                )
            );
        }
        _ => {
            if !zh
                && let Some((path, reason)) =
                    raw.strip_prefix("串口 ").and_then(|s| s.split_once('：'))
            {
                return format!("{prefix}Serial {path}: {reason}");
            }
            return super::super::diagnostics::test_failure(raw, zh, false);
        }
    };
    format!("{prefix}{}", if zh { raw } else { english })
}
