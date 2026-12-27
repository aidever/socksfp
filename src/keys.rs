//! Data keys are local files, never part of the API, event log, or database.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::{
    aead, digest,
    rand::{SecureRandom, SystemRandom},
};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
};

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).expect("OS RNG");
    bytes
}
pub fn token<const N: usize>() -> String {
    B64.encode(random::<N>())
}
pub fn hash(v: impl AsRef<[u8]>) -> Vec<u8> {
    digest::digest(&digest::SHA256, v.as_ref())
        .as_ref()
        .to_vec()
}

pub fn key_file(path: &Path, create: bool) -> Result<String> {
    if create && !path.try_exists()? {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        writeln!(f, "{}", token::<32>())?;
        f.sync_all()?;
    }
    let meta = path
        .symlink_metadata()
        .with_context(|| format!("缺少密钥文件 {}", path.display()))?;
    ensure!(
        meta.is_file() && meta.permissions().mode() & 0o077 == 0,
        "请检查 {} 文件权限，应为 0600",
        path.display()
    );
    let text = fs::read_to_string(path)?.trim().to_string();
    ensure!(B64.decode(&text)?.len() == 32, "密钥长度错误");
    Ok(text)
}

pub struct Vault(aead::LessSafeKey);
impl Vault {
    pub fn new(key: &str) -> Result<Self> {
        let key = aead::UnboundKey::new(&aead::AES_256_GCM, &B64.decode(key)?)
            .map_err(|_| anyhow::anyhow!("密钥无效"))?;
        Ok(Self(aead::LessSafeKey::new(key)))
    }
    pub fn seal(&self, name: &str, password: &str) -> Result<Vec<u8>> {
        let nonce = random::<12>();
        let mut bytes = password.as_bytes().to_vec();
        self.0
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(name.as_bytes()),
                &mut bytes,
            )
            .map_err(|_| anyhow::anyhow!("保存凭据失败"))?;
        Ok([nonce.as_slice(), &bytes].concat())
    }
    pub fn open(&self, name: &str, encrypted: Vec<u8>) -> Result<String> {
        ensure!(encrypted.len() >= 28, "凭据损坏");
        let mut bytes = encrypted;
        let (nonce, data) = bytes.split_at_mut(12);
        let plain = self
            .0
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce.try_into()?),
                aead::Aad::from(name.as_bytes()),
                data,
            )
            .map_err(|_| anyhow::anyhow!("无法解密，请检查数据密钥"))?;
        Ok(String::from_utf8(plain.to_vec())?)
    }
}
