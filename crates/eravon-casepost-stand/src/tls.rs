use std::sync::Arc;

pub fn on() -> Result<crate::stand::Tls, String> {
    let cert = rustls::pki_types::CertificateDer::from(include_bytes!("../../eravon-net/tests/fixtures/tls/localhost.crt.der").to_vec());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(include_bytes!("../../eravon-net/tests/fixtures/tls/localhost.key.der").to_vec().into());
    let config = Arc::new(
        rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(vec![cert], key)
            .map_err(|e| e.to_string())?,
    );
    Ok(crate::stand::Tls(Some(Arc::new(move |s: std::net::TcpStream| -> Option<Box<dyn crate::stand::Duplex>> {
        let conn = rustls::ServerConnection::new(config.clone()).ok()?;
        Some(Box::new(rustls::StreamOwned::new(conn, s)))
    }))))
}
