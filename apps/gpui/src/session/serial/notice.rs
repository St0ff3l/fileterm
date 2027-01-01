use crate::tr;

// Only command errors and transfer notices pass through here, never device output.
// Keep the aliases aligned with localizeSerialTerminalText in renderer/i18n.ts.
pub(super) fn notice(zh: bool, raw: &str) -> String {
    let value = raw.trim();
    let value = value
        .strip_prefix("command error: ")
        .or_else(|| value.strip_prefix("storage error: "))
        .unwrap_or(value);
    for (prefix, english) in [
        (
            "串口文件传输失败，连接已重置：",
            "Serial transfer failed and the connection was reset: ",
        ),
        (
            "保存串口接收文件失败：",
            "Could not save the received file: ",
        ),
        (
            "读取串口发送文件失败：",
            "Could not read the file to send: ",
        ),
        ("串口接收失败：", "Serial receive failed: "),
    ] {
        if let Some(detail) = value.strip_prefix(prefix) {
            return format!("{}{detail}", tr(zh, prefix, english));
        }
    }
    if !zh {
        for (prefix, suffix, description) in [
            (
                "串口单个文件超过接收上限（",
                " 字节）",
                "File exceeds the receive limit of",
            ),
            (
                "串口批量传输超过总大小上限（",
                " 字节）",
                "Batch exceeds the transfer limit of",
            ),
            (
                "串口接收目录可用空间不足，需要至少 ",
                " 字节",
                "Not enough free space. Minimum space required:",
            ),
        ] {
            if let Some(n) = value
                .strip_prefix(prefix)
                .and_then(|s| s.strip_suffix(suffix))
                .and_then(|s| s.parse::<u64>().ok())
            {
                return format!("{description} {n} bytes.");
            }
        }
    }
    let message = match value {
        "串口启用硬件流控时不能手动控制 RTS" => tr(
            zh,
            "串口启用硬件流控时不能手动控制 RTS",
            "Hardware flow control manages RTS automatically.",
        ),
        "串口启用 RS-485 半双工时不能手动控制 RTS" => tr(
            zh,
            "串口启用 RS-485 半双工时不能手动控制 RTS",
            "RS-485 half-duplex mode manages RTS automatically.",
        ),
        "串口设备已断开" => tr(zh, "串口设备已断开", "The serial device was disconnected."),
        "串口写入超时，可能已发送部分数据，连接已重置" => tr(
            zh,
            "串口写入超时，可能已发送部分数据，连接已重置。",
            "Serial write timed out. Some data may have been sent. The connection was reset.",
        ),
        "串口写入等待硬件流控超时" | "串口刷新等待硬件流控超时" => tr(
            zh,
            "串口写入等待硬件流控超时。",
            "Timed out waiting for hardware flow control while writing to the serial port.",
        ),
        "串口有未完成的输入，请先提交或清空缓冲区" => tr(
            zh,
            "串口有未完成的输入，请先提交或清空缓冲区。",
            "Finish the current line or clear the serial buffers before sending.",
        ),
        "串口接收目标文件已存在，请更换文件名" => tr(
            zh,
            "接收目标文件已存在，请更换文件名。",
            "The receive target already exists; choose another file name.",
        ),
        "串口传输路径不能为空" => tr(
            zh,
            "串口传输路径不能为空。",
            "A serial transfer path is required.",
        ),
        "串口接收目录不存在"
        | "串口 YMODEM 接收目录不存在"
        | "串口文件传输接收目录不存在"
        | "ZMODEM 接收目录不存在"
        | "Kermit 接收目录不存在" => tr(
            zh,
            "串口文件传输接收目录不存在。",
            "The serial transfer receive folder does not exist.",
        ),
        "串口接收文件名不能为空" => tr(
            zh,
            "串口接收文件名不能为空。",
            "A serial receive file name is required.",
        ),
        "串口接收文件名无效" => tr(
            zh,
            "串口接收文件名无效。",
            "The serial receive file name is invalid.",
        ),
        "串口 YMODEM 文件名无效" | "YMODEM 文件名无效，不允许包含路径或控制字符" => {
            tr(
                zh,
                "YMODEM 文件名无效。",
                "The YMODEM file name is invalid.",
            )
        }
        "串口 YMODEM 文件名重复，无法安全接收" => tr(
            zh,
            "YMODEM 文件名重复，无法安全接收。",
            "YMODEM contains duplicate file names and cannot be received safely.",
        ),
        "当前串口会话已有文件传输正在进行" => tr(
            zh,
            "当前串口会话已有文件传输正在进行。",
            "A serial file transfer is already in progress.",
        ),
        "串口会话已更改，请重试" => tr(
            zh,
            "串口会话已更改，请重试。",
            "The serial session has changed. Please try again.",
        ),
        "当前没有进行中的串口文件传输" => tr(
            zh,
            "当前没有进行中的串口文件传输。",
            "No serial file transfer is currently running.",
        ),
        "串口接收已取消" | "串口文件传输已取消" => {
            tr(zh, "串口文件传输已取消。", "Serial file transfer canceled.")
        }
        "对端取消了 XMODEM 传输" | "对端取消了 YMODEM 传输" | "对端取消了串口文件传输" => {
            tr(
                zh,
                "对端取消了串口文件传输。",
                "The peer canceled the serial file transfer.",
            )
        }
        "等待串口文件传输启动超时" => tr(
            zh,
            "等待串口文件传输启动超时。",
            "Timed out waiting for the serial file transfer to start.",
        ),
        "等待串口文件传输数据超时" | "等待 YMODEM 数据超时" => tr(
            zh,
            "等待串口文件传输数据超时。",
            "Timed out waiting for serial file transfer data.",
        ),
        "等待串口文件接收端启动超时" => tr(
            zh,
            "等待串口文件接收端启动超时。",
            "Timed out waiting for the serial receiver to start.",
        ),
        "串口文件传输结束确认超时" => tr(
            zh,
            "串口文件传输结束确认超时。",
            "Timed out waiting for the serial file transfer to finish.",
        ),
        "YMODEM 文件头格式无效" | "YMODEM 文件头缺少文件名" => tr(
            zh,
            "YMODEM 文件头格式无效。",
            "The YMODEM header format is invalid.",
        ),
        "YMODEM 文件头校验失败" => tr(
            zh,
            "YMODEM 文件头校验失败。",
            "The YMODEM header checksum is invalid.",
        ),
        "YMODEM 文件头序号无效" => tr(
            zh,
            "YMODEM 文件头序号无效。",
            "The YMODEM header sequence is invalid.",
        ),
        "YMODEM 下一个文件头格式无效" => tr(
            zh,
            "YMODEM 下一个文件头格式无效。",
            "The next YMODEM header format is invalid.",
        ),
        "YMODEM 文件名无效，不允许写出接收目录"
        | "ZMODEM 文件名无效，不允许写出接收目录"
        | "Kermit 文件名无效，不允许写出接收目录" => tr(
            zh,
            "YMODEM 文件名无效，不允许写出接收目录。",
            "The YMODEM file name cannot escape the receive folder.",
        ),
        "YMODEM 文件头缺少文件大小" => tr(
            zh,
            "YMODEM 文件头缺少文件大小。",
            "The YMODEM header does not contain a file size.",
        ),
        "YMODEM 文件大小不是有效文本" => tr(
            zh,
            "YMODEM 文件大小不是有效文本。",
            "The YMODEM file size is not valid text.",
        ),
        "YMODEM 文件大小无效" => tr(
            zh,
            "YMODEM 文件大小无效。",
            "The YMODEM file size is invalid.",
        ),
        "YMODEM 文件大小与接收数据不一致" => tr(
            zh,
            "串口接收文件大小与协议声明不一致。",
            "The received serial file size does not match the protocol declaration.",
        ),
        "Kermit 对端未协商 8 位数据转义，无法安全传输二进制文件" => tr(
            zh,
            "Kermit 对端未协商 8 位数据转义，无法安全传输二进制文件。",
            "The Kermit peer did not negotiate 8-bit quoting; the binary file cannot be transferred safely.",
        ),
        "Kermit 等待确认超时，重试次数过多" => tr(
            zh,
            "Kermit 等待确认超时，重试次数过多。",
            "Kermit acknowledgements timed out after too many retries.",
        ),
        "Kermit 数据包校验失败" => tr(
            zh,
            "Kermit 数据包校验失败。",
            "The Kermit packet checksum is invalid.",
        ),
        "ZMODEM 单个文件不能超过 4 GiB" => tr(
            zh,
            "ZMODEM 单个文件不能超过 4 GiB。",
            "A ZMODEM file cannot exceed 4 GiB.",
        ),
        "串口文件传输数据块序号校验无效，无法安全重试" => tr(
            zh,
            "串口文件传输数据块序号校验无效，无法安全重试。",
            "The serial file-transfer block sequence check is invalid; it cannot be retried safely.",
        ),
        "串口文件传输数据块序号读取超时，数据帧不完整"
        | "串口文件传输数据块序号校验读取超时，数据帧不完整"
        | "串口文件传输数据块内容读取超时，数据帧不完整"
        | "串口文件传输 CRC 校验读取超时，数据帧不完整"
        | "串口文件传输校验和读取超时，数据帧不完整" => tr(
            zh,
            "串口文件传输数据帧不完整。",
            "The serial file-transfer frame is incomplete.",
        ),
        s if s.starts_with("读取串口文件传输数据失败：") => {
            return format!(
                "{}{}",
                tr(
                    zh,
                    "读取串口文件传输数据失败：",
                    "Unable to read serial file-transfer data: "
                ),
                s.trim_start_matches("读取串口文件传输数据失败：")
            );
        }
        "XMODEM 数据块序号不连续" | "YMODEM 数据块序号不连续" => tr(
            zh,
            "串口文件传输数据块序号不连续。",
            "Serial file-transfer block sequence is invalid.",
        ),
        "YMODEM 接收数据超过文件头声明的大小" | "ZMODEM 接收数据超过文件头声明的大小" => {
            tr(
                zh,
                "串口接收数据超过文件头声明的大小。",
                "The serial transfer received more data than declared in the file header.",
            )
        }
        "串口文件传输写入等待硬件流控超时" | "串口文件传输刷新等待硬件流控超时" => {
            tr(
                zh,
                "串口文件传输等待硬件流控超时。",
                "Timed out waiting for hardware flow control during the serial file transfer.",
            )
        }
        "serial transfer active" => tr(
            zh,
            "串口文件传输正在进行，请等待传输结束。",
            "A serial file transfer is in progress; wait for it to finish.",
        ),
        "软件流控可能吞掉串口文件传输的二进制控制字节，请改用无流控或硬件流控" => {
            tr(
                zh,
                "软件流控不能用于串口文件传输的二进制字节，请改用无流控或硬件流控。",
                "Software flow control cannot safely carry binary serial file transfers; use no flow control or hardware flow control.",
            )
        }
        "串口控制已取消" => tr(zh, "串口控制已取消。", "Serial control was canceled."),
        "串口 YMODEM 文件头过长，请缩短文件名" => tr(
            zh,
            "YMODEM 文件头过长，请缩短文件名。",
            "The YMODEM header is too long; shorten the file name.",
        ),
        "串口发送文件不存在或不是文件" => tr(
            zh,
            "串口发送文件不存在或不是文件",
            "The selected path is missing or is not a file.",
        ),
        "当前会话不是串口会话" => {
            tr(zh, "当前会话不是串口会话", "This is not a serial session.")
        }
        "串口会话未运行" => tr(zh, "串口会话未运行", "The serial session is not running."),
        _ => return raw.to_owned(),
    };
    message.to_owned()
}

#[test]
fn serial_notice_aliases_preserve_details() {
    assert_eq!(
        notice(false, "command error: 串口会话已更改，请重试"),
        "The serial session has changed. Please try again."
    );
    assert_eq!(
        notice(false, "串口接收目标文件已存在，请更换文件名"),
        "The receive target already exists; choose another file name."
    );
    assert_eq!(
        notice(false, "读取串口文件传输数据失败：COM4"),
        "Unable to read serial file-transfer data: COM4"
    );
    assert_eq!(
        notice(true, "serial transfer active"),
        "串口文件传输正在进行，请等待传输结束。"
    );
    assert_eq!(
        notice(false, "command error: 串口控制已取消"),
        "Serial control was canceled."
    );
    assert_eq!(
        notice(
            false,
            "storage error: 串口单个文件超过接收上限（2048 字节）"
        ),
        "File exceeds the receive limit of 2048 bytes."
    );
    assert_eq!(notice(false, "诊断: COM4"), "诊断: COM4");
}
