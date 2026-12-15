use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use anyhow::{Context, Result};
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose, SanType,
};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

pub struct LocalCa {
    ca_cert_path: PathBuf,
    ca_cert: Certificate,
    ca_key: KeyPair,
    ca_der: CertificateDer<'static>,
    leaf_cache: RwLock<HashMap<String, Arc<ServerConfig>>>,
}

impl LocalCa {
    pub fn load_or_create(ca_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(ca_dir)
            .with_context(|| format!("failed to create CA directory {}", ca_dir.display()))?;

        let cert_path = ca_dir.join("ca-cert.pem");
        let key_path = ca_dir.join("ca-key.pem");

        if cert_path.exists() && key_path.exists() {
            let cert_pem = std::fs::read_to_string(&cert_path)?;
            let key_pem = std::fs::read_to_string(&key_path)?;
            let ca_key = KeyPair::from_pem(&key_pem).context("invalid CA private key PEM")?;
            let params = CertificateParams::from_ca_cert_pem(&cert_pem)
                .context("invalid CA certificate PEM")?;
            let ca_cert = params.self_signed(&ca_key)?;
            let ca_der = ca_cert.der().clone();
            return Ok(Self {
                ca_cert_path: cert_path,
                ca_cert,
                ca_key,
                ca_der,
                leaf_cache: RwLock::new(HashMap::new()),
            });
        }

        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::CrlSign,
            KeyUsagePurpose::DigitalSignature,
        ];
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, "ephtokens Local Proxy CA");
        dn.push(DnType::OrganizationName, "ephtokens");
        params.distinguished_name = dn;

        let ca_key = KeyPair::generate()?;
        let ca_cert = params.self_signed(&ca_key)?;
        let ca_der = ca_cert.der().clone();

        std::fs::write(&cert_path, ca_cert.pem())?;
        std::fs::write(&key_path, ca_key.serialize_pem())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600));
        }

        Ok(Self {
            ca_cert_path: cert_path,
            ca_cert,
            ca_key,
            ca_der,
            leaf_cache: RwLock::new(HashMap::new()),
        })
    }

    pub fn cert_path(&self) -> &Path {
        &self.ca_cert_path
    }

    pub fn server_config_for_host(&self, host: &str) -> Result<Arc<ServerConfig>> {
        if let Some(cfg) = self
            .leaf_cache
            .read()
            .expect("ca cache lock poisoned")
            .get(host)
            .cloned()
        {
            return Ok(cfg);
        }

        let mut params = CertificateParams::new(vec![host.to_string()])?;
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        if let Ok(ip) = host.parse::<std::net::IpAddr>() {
            params.subject_alt_names = vec![SanType::IpAddress(ip)];
        }

        let leaf_key = KeyPair::generate()?;
        let leaf_cert = params.signed_by(&leaf_key, &self.ca_cert, &self.ca_key)?;

        let certs = vec![leaf_cert.der().clone(), self.ca_der.clone()];
        let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));

        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(certs, key_der)?;
        config.alpn_protocols = vec![b"http/1.1".to_vec()];

        let arc = Arc::new(config);
        self.leaf_cache
            .write()
            .expect("ca cache lock poisoned")
            .insert(host.to_string(), Arc::clone(&arc));
        Ok(arc)
    }
}
