#![forbid(unsafe_code)]

use anyhow::{Context, Result, bail};
use libp2p::identity::Keypair;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};

const IDENTITY_FILE: &str = "peer_identity.pb";

/// Load the node's durable libp2p identity, creating it atomically on first start.
/// The private protobuf key is never logged or returned as text.
pub fn load_or_create(data_dir: &Path) -> Result<Keypair> {
    fs::create_dir_all(data_dir)
        .with_context(|| format!("cannot create data directory {}", data_dir.display()))?;
    let directory_metadata = fs::symlink_metadata(data_dir)
        .with_context(|| format!("cannot inspect data directory {}", data_dir.display()))?;
    if !directory_metadata.file_type().is_dir() {
        bail!("node data path must be a real directory; symlinks and special files are refused");
    }

    #[cfg(unix)]
    fs::set_permissions(data_dir, fs::Permissions::from_mode(0o700))
        .with_context(|| format!("cannot restrict permissions on {}", data_dir.display()))?;

    let path = data_dir.join(IDENTITY_FILE);
    match fs::symlink_metadata(&path) {
        Ok(_) => return load_existing(&path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("cannot inspect peer identity path"),
    }

    let generated = Keypair::generate_ed25519();
    let encoded = generated
        .to_protobuf_encoding()
        .context("cannot encode generated libp2p identity")?;
    let temporary = temporary_path(&path);

    let result = (|| -> Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options
            .open(&temporary)
            .with_context(|| format!("cannot create temporary identity file {}", temporary.display()))?;
        file.write_all(&encoded)?;
        file.sync_all()?;
        drop(file);

        match fs::hard_link(&temporary, &path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error).context("cannot atomically install node identity"),
        }
        fs::remove_file(&temporary).ok();
        if let Ok(directory) = OpenOptions::new().read(true).open(data_dir) {
            let _ = directory.sync_all();
        }
        Ok(())
    })();

    if let Err(error) = result {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }

    // Another process may have won the create race. Always reload the installed
    // file so every process uses exactly the same identity.
    load_existing(&path)
}

fn load_existing(path: &Path) -> Result<Keypair> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("cannot inspect identity file {}", path.display()))?;
    if !metadata.file_type().is_file() {
        bail!("identity path is not a regular file; refusing symlinks and special files");
    }
    if metadata.len() > 4096 {
        bail!("peer identity file exceeds the 4096-byte safety limit");
    }

    #[cfg(unix)]
    if metadata.mode() & 0o077 != 0 {
        bail!("peer identity permissions are too broad; expected owner-only access (0600)");
    }

    let bytes = fs::read(path)
        .with_context(|| format!("cannot read identity file {}", path.display()))?;
    Keypair::from_protobuf_encoding(&bytes)
        .context("stored peer identity is corrupt or unsupported; refusing to replace it")
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn identity_is_stable_across_loads() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "horen-identity-{}-{unique}",
            std::process::id()
        ));
        let first = load_or_create(&dir).unwrap();
        let second = load_or_create(&dir).unwrap();
        assert_eq!(first.public().to_peer_id(), second.public().to_peer_id());
        fs::remove_dir_all(dir).unwrap();
    }
}
