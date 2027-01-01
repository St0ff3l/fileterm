use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration};

async fn write(stream: &mut TcpStream, bytes: &[u8]) -> Result<(), String> {
    timeout(Duration::from_secs(3), stream.write_all(bytes))
        .await
        .map_err(|_| "SOCKS5 握手写入超时".to_string())?
        .map_err(|error| format!("SOCKS5 握手写入失败: {error}"))
}

async fn read(stream: &mut TcpStream, bytes: &mut [u8]) -> Result<(), String> {
    timeout(Duration::from_secs(3), stream.read_exact(bytes))
        .await
        .map_err(|_| "SOCKS5 握手读取超时".to_string())?
        .map(|_| ())
        .map_err(|error| format!("SOCKS5 握手读取失败: {error}"))
}

pub(super) async fn socks5(
    stream: &mut TcpStream,
    username: &str,
    password: &str,
) -> Result<(), String> {
    crate::sessions::ssh::validate_proxy_credentials(username, password)?;
    if username.is_empty() {
        write(stream, &[5, 1, 0]).await?;
    } else {
        write(stream, &[5, 2, 0, 2]).await?;
    }
    let mut response = [0; 2];
    read(stream, &mut response).await?;
    if response[0] != 5 {
        return Err("目标端口响应但不是 SOCKS5 代理".into());
    }
    match response[1] {
        0 => Ok(()),
        2 if !username.is_empty() => {
            let mut auth = Vec::with_capacity(username.len() + password.len() + 3);
            auth.extend_from_slice(&[1, username.len() as u8]);
            auth.extend_from_slice(username.as_bytes());
            auth.push(password.len() as u8);
            auth.extend_from_slice(password.as_bytes());
            write(stream, &auth).await?;
            read(stream, &mut response).await?;
            if response == [1, 0] {
                Ok(())
            } else {
                Err("SOCKS5 代理认证失败".into())
            }
        }
        _ => Err("代理拒绝可用的认证方式".into()),
    }
}
