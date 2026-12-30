use super::*;
use ironrdp_connector::Sequence;
use ironrdp_core::{decode, WriteBuf};
use ironrdp_pdu::{
    gcc::{EncryptionLevel, EncryptionMethod},
    mcs::ConnectResponse,
    rdp::server_license::{cert::CertificateType, ServerCertificate},
    x224::{X224Data, X224},
};

// IronRDP can also negotiate plaintext. Check the server's choice before joining channels.
fn validate_response(bytes: &[u8]) -> Result<(), String> {
    let payload = decode::<X224<X224Data<'_>>>(bytes).map_err(|e| e.to_string())?;
    let response = decode::<ConnectResponse>(&payload.0.data).map_err(|e| e.to_string())?;
    let security = response
        .conference_create_response
        .into_gcc_blocks()
        .security;
    if !matches!(
        security.encryption_level,
        EncryptionLevel::ClientCompatible | EncryptionLevel::High
    ) || security.encryption_method != EncryptionMethod::BIT_128
    {
        return Err("RDP standard security requires bidirectional 128-bit encryption".into());
    }
    if !matches!(decode::<ServerCertificate>(&security.server_cert),
        Ok(cert) if matches!(cert.certificate, CertificateType::Proprietary(_)))
    {
        return Err("RDP standard security requires a proprietary RDP certificate".into());
    }
    Ok(())
}

pub(super) async fn negotiate(
    stream: DesktopStream,
    profile: &Value,
) -> Result<NegotiatedRdp, String> {
    // No device, clipboard or drive redirection to an unauthenticated server.
    let mut connector = ClientConnector::new(
        config(profile, false),
        SocketAddr::from(([127, 0, 0, 1], 0)),
    )
    .with_rc4_encryption();
    let mut framed = Wire::new(Either::Right(stream));
    let failed = |error: ConnectorError| format!("RDP negotiation failed: {error}");
    let upgrade = ironrdp_tokio::connect_begin(&mut framed, &mut connector)
        .await
        .map_err(failed)?;
    let upgraded = ironrdp_tokio::mark_as_upgraded(upgrade, &mut connector);
    let mut buf = WriteBuf::new();
    ironrdp_tokio::single_sequence_step(&mut framed, &mut connector, &mut buf)
        .await
        .map_err(failed)?;
    let (_, response) = framed
        .read_pdu()
        .await
        .map_err(|e| format!("RDP negotiation failed: {e}"))?;
    validate_response(&response)?;
    buf.clear();
    let written = connector
        .step(&response, framed.last_read_at(), &mut buf)
        .map_err(failed)?;
    if written.size().is_some() {
        return Err("Unexpected output during RDP security negotiation".into());
    }
    Ok(NegotiatedRdp {
        framed,
        connector,
        upgraded,
        key: Vec::new(),
        seen_codecs: Arc::new(AtomicU16::new(0)),
        hw_accelerated: Arc::new(AtomicU8::new(HW_UNKNOWN)),
        rdpdr: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::StandaloneRuntime;
    use ironrdp_core::encode_vec;
    use ironrdp_pdu::{
        gcc::{
            ConferenceCreateResponse, RdpVersion, ServerCoreData, ServerGccBlocks,
            ServerNetworkData, ServerSecurityData,
        },
        mcs::{
            AttachUserConfirm, AttachUserRequest, ChannelJoinConfirm, ChannelJoinRequest,
            ConnectInitial, DomainParameters, ErectDomainPdu, SendDataRequest,
        },
        nego::{ConnectionConfirm, ConnectionRequest, ResponseFlags, SecurityProtocol},
        rdp::headers::{BasicSecurityHeader, BasicSecurityHeaderFlags as Flags},
        rdp::server_license::cert::{ProprietaryCertificate, RsaPublicKey},
    };
    use ironrdp_tokio::FramedWrite;
    use serde_json::json;
    use tokio::net::TcpListener;

    fn response(security: ServerSecurityData) -> Vec<u8> {
        let blocks = ServerGccBlocks {
            core: ServerCoreData {
                version: RdpVersion::V5_PLUS,
                optional_data: Default::default(),
            },
            network: ServerNetworkData {
                channel_ids: Vec::new(),
                io_channel: 1003,
            },
            security,
            message_channel: None,
            multi_transport_channel: None,
        };
        let response = ConnectResponse {
            conference_create_response: ConferenceCreateResponse::new(1002, blocks).unwrap(),
            called_connect_id: 0,
            domain_parameters: DomainParameters::target(),
        };
        let mut buf = WriteBuf::new();
        ironrdp_connector::encode_x224_packet(&response, &mut buf).unwrap();
        buf.into_inner()
    }

    async fn check_client_info(server: &mut TokioFramed<tokio::net::TcpStream>) {
        let (_, pdu) = server.read_pdu().await.unwrap();
        decode::<X224<ErectDomainPdu>>(&pdu).unwrap();
        let (_, pdu) = server.read_pdu().await.unwrap();
        decode::<X224<AttachUserRequest>>(&pdu).unwrap();
        let attach = X224(AttachUserConfirm {
            result: 0,
            initiator_id: 1002,
        });
        server
            .write_all(&encode_vec(&attach).unwrap())
            .await
            .unwrap();
        for _ in 0..2 {
            let (_, pdu) = server.read_pdu().await.unwrap();
            let join = decode::<X224<ChannelJoinRequest>>(&pdu).unwrap().0;
            let confirm = X224(ChannelJoinConfirm {
                result: 0,
                initiator_id: join.initiator_id,
                requested_channel_id: join.channel_id,
                channel_id: join.channel_id,
            });
            server
                .write_all(&encode_vec(&confirm).unwrap())
                .await
                .unwrap();
        }
        for expected in [Flags::EXCHANGE_PKT, Flags::INFO_PKT | Flags::ENCRYPT] {
            let (_, pdu) = server.read_pdu().await.unwrap();
            let data = decode::<X224<SendDataRequest<'_>>>(&pdu).unwrap().0;
            assert_eq!(data.channel_id, 1003);
            let header = decode::<BasicSecurityHeader>(&data.user_data).unwrap();
            assert!(header.flags.contains(expected));
        }
    }

    #[tokio::test]
    async fn standard_is_explicit_encrypted_and_never_offers_credentials_or_redirection() {
        let root = std::env::temp_dir();
        let app = AppHandle::from_web(StandaloneRuntime::new(root.clone(), root.clone(), root));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut profile = json!({
            "type": "rdp", "host": "127.0.0.1", "port": listener.local_addr().unwrap().port(),
            "username": "user", "password": "saved", "rdpDomain": "domain",
            "rdpStandardSecurity": true, "rdpFingerprint": "aa".repeat(32)
        });
        assert!(
            super::super::probe(&app, &profile, "fixture", "main".into())
                .await
                .unwrap_err()
                .contains("pinned certificate")
        );
        profile["rdpFingerprint"] = json!("");
        let cfg = config(&profile, false);
        assert!(cfg.enable_standard_rdp_security);
        assert!(!cfg.enable_tls && !cfg.enable_credssp && !cfg.autologon);
        assert!(cfg.domain.is_none());
        assert!(
            matches!(cfg.credentials, Credentials::UsernamePassword { username, password } if username.is_empty() && password.is_empty())
        );

        for encrypted in [false, true] {
            let fixture = async {
                let (stream, _) = listener.accept().await.unwrap();
                let mut server = TokioFramed::new(stream);
                let (_, pdu) = server.read_pdu().await.unwrap();
                let request = decode::<X224<ConnectionRequest>>(&pdu).unwrap();
                assert_eq!(request.0.protocol, SecurityProtocol::empty());
                let confirm = X224(ConnectionConfirm::Response {
                    flags: ResponseFlags::empty(),
                    protocol: SecurityProtocol::empty(),
                });
                server
                    .write_all(&encode_vec(&confirm).unwrap())
                    .await
                    .unwrap();
                let (_, pdu) = server.read_pdu().await.unwrap();
                let payload = decode::<X224<X224Data<'_>>>(&pdu).unwrap();
                let initial = decode::<ConnectInitial>(&payload.0.data).unwrap();
                assert!(initial.channel_names().unwrap_or_default().is_empty());
                assert!(initial
                    .conference_create_request
                    .gcc_blocks()
                    .security
                    .encryption_methods
                    .contains(EncryptionMethod::BIT_128));
                let mut security = ServerSecurityData::no_security();
                if encrypted {
                    let certificate = ServerCertificate {
                        issued_permanently: true,
                        certificate: CertificateType::Proprietary(ProprietaryCertificate {
                            public_key: RsaPublicKey {
                                public_exponent: 65537,
                                modulus: [vec![0xab; 64], vec![0; 8]].concat(),
                            },
                            signature: vec![0; 72],
                        }),
                    };
                    security = ServerSecurityData {
                        encryption_method: EncryptionMethod::BIT_128,
                        encryption_level: EncryptionLevel::High,
                        server_random: Some([1; 32]),
                        server_cert: encode_vec(&certificate).unwrap(),
                    };
                }
                server.write_all(&response(security)).await.unwrap();
                if encrypted {
                    check_client_info(&mut server).await;
                }
            };
            let check = async {
                let mut session = super::super::negotiate(
                    &app,
                    &profile,
                    "fixture",
                    "main".into(),
                    false,
                    None,
                    None,
                    None,
                    vec![],
                    None,
                )
                .await?;
                // The fixture closes after the encrypted Client Info, before licensing.
                assert!(activate(
                    session.upgraded,
                    session.connector,
                    &mut session.framed,
                    "127.0.0.1",
                    session.key
                )
                .await
                .is_err());
                Ok::<_, String>(())
            };
            let ((), result) = timeout(Duration::from_secs(5), async {
                tokio::join!(fixture, check)
            })
            .await
            .unwrap();
            if encrypted {
                result.unwrap();
            } else {
                assert!(result.unwrap_err().contains("bidirectional"));
            }
        }
    }
}
