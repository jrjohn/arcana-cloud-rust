//! Ed25519 signatures on plugin files.
//!
//! `<name>.wasm.sig` holds the hex-encoded detached signature of the bytes of
//! `<name>.wasm`. The trusted public keys come from configuration, not from
//! the plugin directory, so being able to write to the directory is not enough
//! to get code loaded.

use arcana_config::PluginConfig;
use arcana_core::{ArcanaError, ArcanaResult};
use ed25519_dalek::{Signature, VerifyingKey};
use tracing::warn;

/// Decides whether a module's bytes may be loaded.
pub enum SignatureVerifier {
    /// Verification is off: whoever can write the directory is trusted.
    Disabled,
    /// A valid signature by one of these keys is required.
    Required(Vec<VerifyingKey>),
}

impl SignatureVerifier {
    /// Follows `plugins.verify_signatures` and `plugins.trusted_keys`.
    ///
    /// # Errors
    ///
    /// See [`Self::required`].
    pub fn from_config(config: &PluginConfig) -> ArcanaResult<Self> {
        if config.verify_signatures {
            return Self::required(&config.trusted_keys);
        }
        warn!(
            "plugins.verify_signatures is off: every module in {} is trusted",
            config.directory
        );
        Ok(Self::Disabled)
    }

    /// Requires signatures by one of `keys` (hex-encoded raw public keys).
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if there are no keys, or one is
    /// not a usable Ed25519 public key.
    pub fn required(keys: &[String]) -> ArcanaResult<Self> {
        if keys.is_empty() {
            return Err(ArcanaError::Configuration(
                "plugins.verify_signatures is on but plugins.trusted_keys is empty".to_string(),
            ));
        }
        keys.iter()
            .map(|key| {
                decode::<32>(key)
                    .and_then(|bytes| VerifyingKey::from_bytes(&bytes).ok())
                    .filter(|key| !key.is_weak())
                    .ok_or_else(|| {
                        ArcanaError::Configuration(format!(
                            "plugins.trusted_keys: `{key}` is not a hex-encoded Ed25519 public key"
                        ))
                    })
            })
            .collect::<ArcanaResult<Vec<_>>>()
            .map(Self::Required)
    }

    /// Checks the detached signature of `module`.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginLoading`] if a signature is required and it
    /// is missing, malformed, or not made by a trusted key over these bytes.
    pub fn verify(&self, module: &[u8], signature: Option<&str>) -> ArcanaResult<()> {
        let Self::Required(keys) = self else { return Ok(()) };
        let refuse = |why: &str| Err(ArcanaError::PluginLoading(why.to_string()));
        let Some(signature) = signature else {
            return refuse("module is not signed (no .sig file)");
        };
        let Some(bytes) = decode::<64>(signature) else {
            return refuse("signature file is not a hex-encoded Ed25519 signature");
        };
        let signature = Signature::from_bytes(&bytes);
        if keys.iter().any(|key| key.verify_strict(module, &signature).is_ok()) {
            Ok(())
        } else {
            refuse("signature does not match the module and any trusted key")
        }
    }
}

fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    hex::decode_to_slice(text.trim(), &mut bytes).ok()?;
    Some(bytes)
}
