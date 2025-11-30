use serde::{Serialize, Deserialize};
use sha2::{Digest, Sha256};
use std::time::SystemTime;

pub type Hash = [u8; 32];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TxInput {
    pub prev_txid: Hash,
    pub output_index: u32,
}

use crate::Address;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TxOutput {
    pub value: u64,
    pub script_pubkey: Vec<u8>,
    pub address: Option<Address>, // coinbase uses this
}




#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transaction {
    pub version: u32,
    pub inputs: Vec<TxInput>,
    pub outputs: Vec<TxOutput>,
    pub lock_time: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlockHeader {
    pub version: u32,
    pub height: u64,
    pub prev_block_hash: Hash,
    pub merkle_root: Hash,
    pub timestamp: u64,
    pub difficulty: u64,
    pub nonce: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Block {
    pub header: BlockHeader,
    pub transactions: Vec<Transaction>,
}

impl BlockHeader {
    pub fn new_genesis() -> Self {
        BlockHeader {
            version: 1,
            height: 0,
            prev_block_hash: [0u8; 32],
            merkle_root: [0u8; 32], // will set properly later
            timestamp: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            difficulty: 1,
            nonce: 0,
        }
    }
}
/// Hash a transaction in a simple deterministic way.
pub fn hash_transaction(tx: &Transaction) -> Hash {
    let mut hasher = Sha256::new();

    hasher.update(tx.version.to_le_bytes());
    hasher.update(tx.lock_time.to_le_bytes());

    for input in &tx.inputs {
        hasher.update(&input.prev_txid);
        hasher.update(input.output_index.to_le_bytes());
    }

    for output in &tx.outputs {
        hasher.update(output.value.to_le_bytes());
        hasher.update(&output.script_pubkey);
    }

    let result = hasher.finalize();
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result[..]);
    hash
}

/// Compute a simple merkle root by hashing all tx hashes together.
/// (Not a full merkle tree yet, just a basic aggregator.)
pub fn compute_merkle_root(txs: &[Transaction]) -> Hash {
    let mut hasher = Sha256::new();

    if txs.is_empty() {
        return [0u8; 32];
    }

    for tx in txs {
        let tx_hash = hash_transaction(tx);
        hasher.update(&tx_hash);
    }

    let result = hasher.finalize();
    let mut root = [0u8; 32];
    root.copy_from_slice(&result[..]);
    root
}

/// Hash a block header into a 32-byte block hash.
pub fn hash_block_header(header: &BlockHeader) -> Hash {
    let mut hasher = Sha256::new();

    hasher.update(header.version.to_le_bytes());
    hasher.update(header.height.to_le_bytes());
    hasher.update(&header.prev_block_hash);
    hasher.update(&header.merkle_root);
    hasher.update(header.timestamp.to_le_bytes());
    hasher.update(header.difficulty.to_le_bytes());
    hasher.update(header.nonce.to_le_bytes());

    let result = hasher.finalize();
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result[..]);
    hash
}

/// Convenience: hash the whole block via its header.
pub fn hash_block(block: &Block) -> Hash {
    hash_block_header(&block.header)
}
