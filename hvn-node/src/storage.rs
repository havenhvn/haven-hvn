use std::fs;
use std::io;
use std::path::Path;

use hvn_core::chain::Chain;

/// Load the chain from a JSON file.
/// If the file does not exist, return a fresh chain with only genesis.
pub fn load_chain<P: AsRef<Path>>(path: P) -> io::Result<Chain> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(Chain::new());
    }

    let data = fs::read(path)?;
    let chain: Chain = serde_json::from_slice(&data)?;
    Ok(chain)
}

/// Save the chain to a JSON file.
pub fn save_chain<P: AsRef<Path>>(path: P, chain: &Chain) -> io::Result<()> {
    let data = serde_json::to_vec_pretty(chain)?;
    fs::write(path, data)?;
    Ok(())
}
