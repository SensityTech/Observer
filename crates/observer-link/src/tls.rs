//! TLS on the hub's own port: a certificate the hub draws itself the first time, whose SHA-256 the
//! pairing string carries and each node pins. It is the only TLS Observer serves; the panel stays
//! behind the owner's own HTTPS proxy. Either way the Ed25519 handshake that follows proves who
//! answers, so a certificate that changes never lets another hub through.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms, aws_lc_rs};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, ServerConfig, SignatureScheme};
use rustls_platform_verifier::BuilderVerifierExt;

use crate::{LinkError, same, sha256};

const CERTIFICATE_FILE: &str = "certificate.der";
const KEY_FILE: &str = "certificate-key.der";
/// The name in the certificate. Nodes pin the certificate itself, never a name.
const NAME: &str = "observer-hub";

/// The hub's certificate and its key.
pub struct HubCertificate {
    certificate: CertificateDer<'static>,
    key: Vec<u8>,
}

impl HubCertificate {
    /// The certificate kept in `folder`, or a new one drawn and written there.
    pub fn load_or_create(folder: &Path) -> Result<Self, LinkError> {
        let certificate_file = folder.join(CERTIFICATE_FILE);
        let key_file = folder.join(KEY_FILE);
        match (read(&certificate_file)?, read(&key_file)?) {
            (Some(certificate), Some(key)) => Ok(Self {
                certificate: CertificateDer::from(certificate),
                key,
            }),
            (None, None) => {
                let drawn = Self::draw()?;
                fs::create_dir_all(folder)?;
                write_new(&key_file, &drawn.key)?;
                write_new(&certificate_file, &drawn.certificate)?;
                Ok(drawn)
            }
            _ => Err(LinkError::Certificate(format!(
                "{} holds half a certificate: remove both files to draw another",
                folder.display()
            ))),
        }
    }

    pub fn draw() -> Result<Self, LinkError> {
        let drawn = rcgen::generate_simple_self_signed(vec![NAME.to_owned()])
            .map_err(|error| LinkError::Certificate(error.to_string()))?;
        Ok(Self {
            certificate: drawn.cert.der().clone(),
            key: drawn.signing_key.serialize_der(),
        })
    }

    /// What nodes pin.
    pub fn fingerprint(&self) -> [u8; 32] {
        sha256(&self.certificate)
    }

    pub fn server_config(&self) -> Result<Arc<ServerConfig>, LinkError> {
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone()));
        let config = ServerConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .with_no_client_auth()
            .with_single_cert(vec![self.certificate.clone()], key)?;
        Ok(Arc::new(config))
    }
}

/// How a node checks the hub's certificate: against the hash it pinned, or the system's
/// authorities when the hub sits behind a proxy with a public certificate.
pub fn client_config(pinned: Option<[u8; 32]>) -> Result<Arc<ClientConfig>, LinkError> {
    let provider = provider();
    let config = match pinned {
        Some(hash) => {
            let algorithms = provider.signature_verification_algorithms;
            ClientConfig::builder_with_provider(provider)
                .with_protocol_versions(&[&rustls::version::TLS13])?
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(Pinned { hash, algorithms }))
                .with_no_client_auth()
        }
        None => ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_platform_verifier()?
            .with_no_client_auth(),
    };
    Ok(Arc::new(config))
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(aws_lc_rs::default_provider())
}

/// Accepts the one certificate whose hash was pinned, whatever its names and dates: the hub drew
/// it for itself, and the pairing string carried its hash.
#[derive(Debug)]
struct Pinned {
    hash: [u8; 32],
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if same(&sha256(end_entity), &self.hash) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

fn read(file: &Path) -> Result<Option<Vec<u8>>, LinkError> {
    match fs::read(file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn write_new(file: &Path, bytes: &[u8]) -> Result<(), LinkError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut written = options.open(file)?;
    written.write_all(bytes)?;
    written.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_certificate_is_drawn_once_and_kept() {
        let folder = tempfile::tempdir().unwrap();

        let drawn = HubCertificate::load_or_create(folder.path()).unwrap();
        let kept = HubCertificate::load_or_create(folder.path()).unwrap();

        assert_eq!(drawn.fingerprint(), kept.fingerprint());
        drawn.server_config().unwrap();
    }

    #[test]
    fn half_a_certificate_is_an_error_rather_than_a_new_one() {
        let folder = tempfile::tempdir().unwrap();
        HubCertificate::load_or_create(folder.path()).unwrap();
        fs::remove_file(folder.path().join(KEY_FILE)).unwrap();

        assert!(matches!(
            HubCertificate::load_or_create(folder.path()),
            Err(LinkError::Certificate(_))
        ));
    }
}
