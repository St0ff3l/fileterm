pub(super) fn validate_appimage(bytes: &[u8], architecture: &str) -> Result<(), String> {
    let machine = match architecture {
        "x86_64" => 62_u16,
        "aarch64" => 183_u16,
        _ => return Err("当前架构不支持 AppImage 更新".to_string()),
    };
    if bytes.len() < 64
        || &bytes[..6] != b"\x7fELF\x02\x01"
        || &bytes[8..11] != b"AI\x02"
        || bytes[18..20] != machine.to_le_bytes()
    {
        return Err("更新包不是与当前架构匹配的 Type 2 AppImage，拒绝替换".to_string());
    }
    Ok(())
}
