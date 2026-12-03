use super::*;

fn request(
    client: &mut RdpdrClient,
    device: u32,
    file: u32,
    major: u32,
    minor: u32,
    body: &[u8],
) -> (u32, Vec<u8>) {
    let mut pdu = header(PAKID_CORE_DEVICE_IOREQUEST, 20 + body.len());
    for field in [device, file, 42, major, minor] {
        pdu.extend_from_slice(&field.to_le_bytes());
    }
    pdu.extend_from_slice(body);
    let reply = client.process(&pdu).unwrap()[0]
        .encode_unframed_pdu()
        .unwrap();
    assert_eq!(&reply[4..8], &device.to_le_bytes());
    assert_eq!(&reply[8..12], &42_u32.to_le_bytes());
    (
        u32::from_le_bytes(reply[12..16].try_into().unwrap()),
        reply[16..].to_vec(),
    )
}

fn unicode_z(text: &str) -> Vec<u8> {
    let mut result = fs::encode_utf16le(text);
    result.extend_from_slice(&[0, 0]);
    result
}

#[test]
fn windows_drive_open_queries_device_volume_and_enumerates_windows_wildcard() {
    let root =
        std::env::temp_dir().join(format!("fileterm-rdpdr-explorer-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root).unwrap();
    let canonical = std::fs::canonicalize(&root).unwrap();
    std::fs::write(canonical.join("示例.txt"), b"example").unwrap();
    let (mut client, _) = RdpdrClient::new(vec![RdpSharedFolder {
        id: "shared-folder".into(),
        name: "D".into(),
        path: canonical.to_str().unwrap().into(),
        read_only: true,
        short_name: "D".into(),
    }]);
    let announce = client
        .process(&header(PAKID_CORE_USER_LOGGEDON, 0))
        .unwrap();
    let announce = announce[0].encode_unframed_pdu().unwrap();
    let device = u32::from_le_bytes(announce[12..16].try_into().unwrap());

    // Open the root directory using a Windows-style path.
    let mut open = vec![0; 32];
    open[..4].copy_from_slice(&0x8000_0000_u32.to_le_bytes()); // GENERIC_READ
    open[20..24].copy_from_slice(&1_u32.to_le_bytes()); // FILE_OPEN
    open[24..28].copy_from_slice(&1_u32.to_le_bytes()); // FILE_DIRECTORY_FILE
    let path = unicode_z("\\");
    open[28..32].copy_from_slice(&(path.len() as u32).to_le_bytes());
    open.extend_from_slice(&path);
    let (status, opened) = request(&mut client, device, 0, 0, 0, &open);
    assert_eq!(status, fs::STATUS_SUCCESS);
    assert_eq!(opened[4], 0);
    let file = u32::from_le_bytes(opened[..4].try_into().unwrap());

    let mut volume = [0; 32];
    volume[..4].copy_from_slice(&4_u32.to_le_bytes()); // FileFsDeviceInformation
    let (status, info) = request(&mut client, device, file, 10, 0, &volume);
    assert_eq!(status, fs::STATUS_SUCCESS);
    assert_eq!(info, [8, 0, 0, 0, 7, 0, 0, 0, 0x12, 0, 0, 0]);

    volume[..4].copy_from_slice(&1_u32.to_le_bytes()); // FileFsVolumeInformation
    let (status, label) = request(&mut client, device, file, 10, 0, &volume);
    assert_eq!(status, fs::STATUS_SUCCESS);
    assert_eq!(&label[..4], &21_u32.to_le_bytes());
    assert_eq!(&label[16..20], &4_u32.to_le_bytes());
    assert_eq!(&label[20..], &[0, b'D', 0, 0, 0]);

    let mut query = [0; 32].to_vec();
    query[..4].copy_from_slice(&3_u32.to_le_bytes()); // FileBothDirectoryInformation
    query[4] = 1;
    let pattern = unicode_z("\\*");
    query[5..9].copy_from_slice(&(pattern.len() as u32).to_le_bytes());
    query.extend_from_slice(&pattern);
    let (status, directory) = request(&mut client, device, file, 12, 1, &query);
    assert_eq!(status, fs::STATUS_SUCCESS);
    let name = fs::encode_utf16le("示例.txt");
    assert_eq!(directory.len(), 4 + 93 + name.len());
    assert_eq!(&directory[4 + 93..], &name);

    query[4] = 0;
    let (status, end) = request(&mut client, device, file, 12, 1, &query);
    assert_eq!(status, fs::STATUS_NO_MORE_FILES);
    assert_eq!(end, [0; 5]);

    let (status, payload) = request(&mut client, device, file, 14, 0, &[0; 32]);
    assert_eq!(status, fs::STATUS_NOT_SUPPORTED);
    assert_eq!(payload, [0; 4]);
    assert_eq!(
        request(&mut client, device, file, 2, 0, &[0; 32]),
        (0, vec![0; 4])
    );
    std::fs::remove_dir_all(&root).unwrap();
}
