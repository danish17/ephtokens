use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use sha2::{Digest, Sha256};

pub struct GeneratedToken {
    pub id: String,
    pub raw_token: String,
    pub token_hash: String,
}

pub fn generate_token() -> GeneratedToken {
    let mut id_bytes = [0u8; 4];
    rand::rng().fill_bytes(&mut id_bytes);
    let id = format!("tok_{}", hex::encode(id_bytes));

    let mut secret_bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut secret_bytes);
    let raw_token = format!("eph_{}", URL_SAFE_NO_PAD.encode(secret_bytes));
    let token_hash = hash_token(&raw_token);

    GeneratedToken {
        id,
        raw_token,
        token_hash,
    }
}

pub fn hash_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}
