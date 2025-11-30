use std::{fs, path::PathBuf};

use anyhow::{Context, Result};
use bip39::{Language, Mnemonic};
use clap::{Parser, Subcommand};
use dirs::home_dir;
use hvn_core::address::Address;
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Where we store wallet JSON files: ~/.hvn-wallet
fn wallet_dir() -> Result<PathBuf> {
    let home = home_dir().context("could not find home directory")?;
    Ok(home.join(".hvn-wallet"))
}

#[derive(Serialize, Deserialize, Debug)]
struct StoredWallet {
    name: String,
    mnemonic: String,
    address: Address,
}

fn load_wallet(name: &str) -> Result<StoredWallet> {
    let path = wallet_dir()?.join(format!("{name}.json"));
    let data =
        fs::read_to_string(&path).with_context(|| format!("failed to read wallet {path:?}"))?;
    let w: StoredWallet =
        serde_json::from_str(&data).with_context(|| format!("failed to parse {path:?}"))?;
    Ok(w)
}

fn save_wallet(w: &StoredWallet) -> Result<()> {
    let dir = wallet_dir()?;
    fs::create_dir_all(&dir).with_context(|| format!("failed to create {dir:?}"))?;
    let path = dir.join(format!("{}.json", w.name));
    let data = serde_json::to_string_pretty(w)?;
    fs::write(&path, data).with_context(|| format!("failed to write wallet {path:?}"))?;
    Ok(())
}

/// Derive a 32-byte HVN address from a mnemonic by hashing it.
/// (Simple v0.1.0 scheme; can be upgraded later.)
fn address_from_mnemonic(mnemonic: &Mnemonic) -> Address {
    let mut hasher = Sha256::new();
    hasher.update(mnemonic.to_string().as_bytes());
    let hash = hasher.finalize(); // 32 bytes
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&hash);
    Address::from_bytes(bytes)
}

/// CLI

#[derive(Parser)]
#[command(
    name = "hvn-wallet",
    version,
    about = "Haven (HVN) simple CLI wallet"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new wallet with a BIP39 mnemonic
    New {
        /// Wallet name (used as ~/.hvn-wallet/<name>.json)
        name: String,
    },

    /// List all wallets stored in ~/.hvn-wallet
    List,

    /// Show address (and optionally seed phrase) for a wallet
    Show {
        /// Wallet name
        name: String,

        /// Also print the 12-word seed phrase
        #[arg(long)]
        show_seed: bool,
    },

    /// Query balance from an HVN node RPC
    Balance {
        /// Wallet name
        name: String,

        /// RPC base URL (where hvn-node is exposing HTTP)
        #[arg(
            long,
            default_value = "http://127.0.0.1:5001",
            help = "Base RPC URL, e.g. http://127.0.0.1:5001"
        )]
        rpc: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::New { name } => cmd_new(name)?,
        Command::List => cmd_list()?,
        Command::Show { name, show_seed } => cmd_show(&name, show_seed)?,
        Command::Balance { name, rpc } => cmd_balance(&name, &rpc)?,
    }

    Ok(())
}

/// hvn-wallet new <name>
fn cmd_new(name: String) -> Result<()> {
    // 128 bits entropy -> 12 words
    let mut entropy = [0u8; 16];
    OsRng.fill_bytes(&mut entropy);

    let mnemonic = Mnemonic::from_entropy_in(Language::English, &entropy)?;
    let address = address_from_mnemonic(&mnemonic);

    let wallet = StoredWallet {
        name: name.clone(),
        mnemonic: mnemonic.to_string(),
        address,
    };

    save_wallet(&wallet)?;

    println!("Created wallet: {}", wallet.name);
    println!("Address: {}", wallet.address);
    println!();
    println!("IMPORTANT: write down this 12-word seed phrase and keep it offline:");
    println!("{}", wallet.mnemonic);

    Ok(())
}

/// hvn-wallet list
fn cmd_list() -> Result<()> {
    let dir = wallet_dir()?;
    match fs::read_dir(&dir) {
        Ok(entries) => {
            println!("Wallets in {:?}:", dir);
            for entry in entries {
                let entry = entry?;
                if entry.path().extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Some(stem) = entry.path().file_stem().and_then(|s| s.to_str()) {
                        println!("- {}", stem);
                    }
                }
            }
        }
        Err(_) => {
            println!("No wallets found (directory {:?} does not exist yet).", dir);
        }
    }
    Ok(())
}

/// hvn-wallet show <name> [--show-seed]
fn cmd_show(name: &str, show_seed: bool) -> Result<()> {
    let wallet = load_wallet(name)?;
    println!("Wallet: {}", wallet.name);
    println!("Address: {}", wallet.address);

    if show_seed {
        println!();
        println!("Seed phrase (KEEP THIS SECRET):");
        println!("{}", wallet.mnemonic);
    }

    Ok(())
}

/// hvn-wallet balance <name> --rpc http://127.0.0.1:5001
fn cmd_balance(name: &str, rpc: &str) -> Result<()> {
    let wallet = load_wallet(name)?;
    let base = rpc.trim_end_matches('/');

    let url = format!("{}/balance/{}", base, wallet.address);
    println!("Querying balance from: {}", url);

    let resp = ureq::get(&url).call()?;
    let json: serde_json::Value = resp.into_json()?;

    println!("Node response:");
    println!("{}", serde_json::to_string_pretty(&json)?);

    Ok(())
}
