use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Serialize, Deserialize};

use crate::address::Address;
use crate::consensus::INITIAL_DIFFICULTY_BITS;
use crate::emission::block_reward;
use crate::pow::verify_pow;
use crate::types::{
    Block,
    BlockHeader,
    Hash,
    Transaction,
    TxOutput,
    compute_merkle_root,
    hash_block,
};

#[derive(Serialize, Deserialize)]
pub struct Chain {
    pub blocks: Vec<Block>,
}

impl Chain {
    /// Create a new chain with a single genesis block.
    pub fn new() -> Self {
        let genesis = create_genesis_block();
        Chain {
            blocks: vec![genesis],
        }
    }

    /// Current chain height (height of the tip block).
    pub fn height(&self) -> u64 {
        self.blocks
            .last()
            .map(|b| b.header.height)
            .unwrap_or(0)
    }

    /// Reference to the tip (last) block.
    pub fn tip(&self) -> &Block {
        self.blocks
            .last()
            .expect("chain always has at least the genesis block")
    }

    /// Total mined reward (sum of all coinbase outputs for height > 0).
    pub fn total_mined_reward(&self) -> u64 {
        self.blocks
            .iter()
            .filter(|b| b.header.height > 0)
            .map(|b| {
                b.transactions
                    .iter()
                    .flat_map(|tx| tx.outputs.iter())
                    .map(|o| o.value)
                    .sum::<u64>()
            })
            .sum()
    }

    /// Mine the next block using RandomX PoW (via verify_pow),
    /// paying the block reward to `coinbase_address` (hvn1... string).
    pub fn mine_next_block(&mut self, coinbase_address: &str) -> &Block {
        // Parse the bech32 address once here; panic if invalid so we fail fast.
        let addr = Address::from_str(coinbase_address)
            .expect("invalid coinbase address (expected hvn1...)");

        let last_block = self.tip();
        let next_height = last_block.header.height + 1;

        // Block reward according to emission rules.
        let reward = block_reward(next_height);

        // Simple coinbase transaction: all reward to one address.
        let coinbase_tx = Transaction {
            version: 1,
            inputs: Vec::new(),
            outputs: vec![TxOutput {
                value: reward,
                script_pubkey: Vec::new(), // placeholder; actual script system can come later
                address: Some(addr),
            }],
            lock_time: 0,
        };

        // Hash of the previous block.
        let prev_hash: Hash = hash_block(last_block);

        // Fixed difficulty for now.
        let difficulty_bits = INITIAL_DIFFICULTY_BITS;

        let mut header = BlockHeader {
            version: 1,
            height: next_height,
            prev_block_hash: prev_hash,
            merkle_root: compute_merkle_root(&[coinbase_tx.clone()]),
            timestamp: current_time_secs(),
            difficulty: difficulty_bits as u64,
            nonce: 0,
        };

        // Real PoW loop: bump nonce until RandomX output has enough leading zeros.
        while !verify_pow(&header, difficulty_bits) {
            header.nonce = header.nonce.wrapping_add(1);
        }

        let block = Block {
            header,
            transactions: vec![coinbase_tx],
        };

        self.blocks.push(block);
        self.blocks.last().unwrap()
    }

    /// Get a block by height, if it exists.
    pub fn get_block_by_height(&self, height: u64) -> Option<&Block> {
        self.blocks.iter().find(|b| b.header.height == height)
    }

    /// Compute the total balance for a given address string by scanning all outputs.
    /// (For now there are no spends, so this is just sum of all outputs to that address.)
    pub fn balance_of_address(&self, address: &str) -> u64 {
        // If the string can't be parsed, just treat it as 0 balance.
        let parsed = match Address::from_str(address) {
            Ok(a) => a,
            Err(_) => return 0,
        };

        self.blocks
            .iter()
            .flat_map(|b| b.transactions.iter())
            .flat_map(|tx| tx.outputs.iter())
            .filter(|out| out.address.as_ref() == Some(&parsed))
            .map(|out| out.value)
            .sum()
    }

    /// Validate and append a new block received from the network.
    pub fn push_block(&mut self, block: Block) -> Result<(), String> {
        let expected_height = self.tip().header.height + 1;

        if block.header.height != expected_height {
            return Err(format!(
                "unexpected height: got {}, expected {}",
                block.header.height, expected_height
            ));
        }

        let prev_hash = hash_block(self.tip());
        if block.header.prev_block_hash != prev_hash {
            return Err("prev_block_hash does not match local tip".to_string());
        }

        // Check merkle root
        let computed_merkle = compute_merkle_root(&block.transactions);
        if block.header.merkle_root != computed_merkle {
            return Err("invalid merkle root".to_string());
        }

        // Verify PoW
        if !verify_pow(&block.header, INITIAL_DIFFICULTY_BITS) {
            // later we can use dynamic difficulty from block.header.difficulty
            return Err("invalid PoW".to_string());
        }

        self.blocks.push(block);
        Ok(())
    }
}

/// Create the genesis block (height 0) with 0 HVN reward.
fn create_genesis_block() -> Block {
    let coinbase_tx = Transaction {
        version: 1,
        inputs: Vec::new(),
        outputs: Vec::new(), // no spendable outputs in genesis
        lock_time: 0,
    };

    let merkle_root = compute_merkle_root(&[coinbase_tx.clone()]);

    let header = BlockHeader {
        version: 1,
        height: 0,
        prev_block_hash: [0u8; 32],
        merkle_root,
        timestamp: current_time_secs(),
        difficulty: 0,
        nonce: 0,
    };

    Block {
        header,
        transactions: vec![coinbase_tx],
    }
}

fn current_time_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}
