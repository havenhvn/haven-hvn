mod storage;
mod rpc;
mod p2p;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use clap::{Parser, Subcommand};
use hvn_core::chain::Chain;
use hvn_core::consensus::{TICKER, TARGET_BLOCK_TIME_SECS};
use hvn_core::emission::block_reward;
use hvn_core::types::hash_block;

use crate::storage::{load_chain, save_chain};
use crate::p2p::{start_p2p_server, start_outbound_peers};

/// Haven (HVN) full node CLI.
#[derive(Parser, Debug)]
#[command(name = "havend", version, about = "Haven (HVN) full node")]
struct Cli {
    /// Data directory for the chain state
    #[arg(long, default_value = "./data")]
    data_dir: String,

    /// Bind address for P2P
    #[arg(long, default_value = "0.0.0.0:4000")]
    p2p_bind: String,

    /// Bind address for RPC
    #[arg(long, default_value = "0.0.0.0:4001")]
    rpc_bind: String,

    /// Address to receive block rewards (coinbase).
    /// This is just a free-form string for now (e.g. "hvn1socrates").
    #[arg(long, default_value = "hvn1devminer0000000000000000000000000000")]
    coinbase_address: String,

    /// Initial peer addresses to connect to (e.g. 203.0.113.10:4000).
    /// You can pass this multiple times:
    ///   --peer ip1:4000 --peer ip2:4000
    #[arg(long)]
    peer: Vec<String>,

    /// Run as a sync-only node (no local mining).
    #[arg(long, default_value_t = false)]
    no_mining: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Show basic node / chain info and exit
    Info,
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Info) => {
            let data_path = PathBuf::from(&cli.data_dir);
            let chain_path = data_path.join("chain.json");

            let chain = load_chain(&chain_path).unwrap_or_else(|_| Chain::new());

            println!("Haven (HVN) node");
            println!("Ticker: {}", TICKER);
            println!("Target block time: {} seconds", TARGET_BLOCK_TIME_SECS);
            println!("Data dir: {}", cli.data_dir);
            println!("P2P bind: {}", cli.p2p_bind);
            println!("RPC bind: {}", cli.rpc_bind);
            println!("Current height: {}", chain.height());
            println!("Total mined reward: {} HVN", chain.total_mined_reward());
        }
        None => {
            println!("Starting Haven (HVN) node...");
            println!("Ticker: {}", TICKER);
            println!("Target block time: {} seconds", TARGET_BLOCK_TIME_SECS);
            println!("Data dir: {}", cli.data_dir);
            println!("P2P bind: {}", cli.p2p_bind);
            println!("RPC bind: {}", cli.rpc_bind);
            println!("Coinbase address: {}", cli.coinbase_address);
            println!("Sync-only (no mining): {}", cli.no_mining);
            println!();

            let data_path = PathBuf::from(&cli.data_dir);
            std::fs::create_dir_all(&data_path).expect("failed to create data dir");
            let chain_path = data_path.join("chain.json");

            // Load existing chain or create new, then wrap in Arc<Mutex<...>>
            let chain = Arc::new(Mutex::new(
                load_chain(&chain_path).unwrap_or_else(|_| Chain::new()),
            ));

            // Just print initial height / total mined inside this scope
            {
                let chain_guard = chain.lock().unwrap();
                println!(
                    "Loaded chain at height {} (total_mined: {} HVN)",
                    chain_guard.height(),
                    chain_guard.total_mined_reward()
                );
            }

            // Cache coinbase address for the mining loop
            let coinbase_address = cli.coinbase_address.clone();

            // Start RPC server in a separate thread
            rpc::start_rpc_server(cli.rpc_bind.clone(), Arc::clone(&chain));

            // Start P2P server in a separate thread
            start_p2p_server(cli.p2p_bind.clone(), Arc::clone(&chain));

            // Start outbound peer connections (if any)
            if !cli.peer.is_empty() {
                println!("Configured peers: {:?}", cli.peer);
                start_outbound_peers(cli.peer.clone(), Arc::clone(&chain), chain_path.clone());
            }

            if cli.no_mining {
                println!("Running in sync-only mode (no mining loop).");
                loop {
                    thread::sleep(Duration::from_secs(60));
                }
            } else {
                // Simple mining loop with RandomX PoW.
                loop {
                    {
                        let mut chain_guard = chain.lock().unwrap();
                        let new_block = chain_guard.mine_next_block(&coinbase_address);
                        let h = new_block.header.height;
                        let reward = block_reward(h);
                         let block_hash = hash_block(new_block);
                        let total_mined = chain_guard.total_mined_reward();

                        println!(
                            "Mined block #{h} → reward: {reward} HVN | total_mined: {total_mined} HVN | hash: {:02x?}",
                            block_hash,
                        );

                        // Save chain after each new block
                        if let Err(e) = save_chain(&chain_path, &chain_guard) {
                            eprintln!("Error saving chain: {e}");
                        }
                    }

                    thread::sleep(Duration::from_secs(2));
                }
            }
        }
    }
}
