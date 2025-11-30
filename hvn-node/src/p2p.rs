use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use hvn_core::chain::Chain;
use hvn_core::types::Block;
use crate::storage::save_chain;
use serde_json;

/// Start a simple line-based P2P server. Protocol:
///   STATUS?                     -> ask for status
///   STATUS height=H total_mined=T
///   GET_BLOCK height=H         -> ask for a specific block
///   BLOCK height=H {json...}   -> block response
///   BLOCK_NOT_FOUND height=H   -> missing block
pub fn start_p2p_server(bind_addr: String, chain: Arc<Mutex<Chain>>) {
    thread::spawn(move || {
        let listener = TcpListener::bind(&bind_addr)
            .unwrap_or_else(|e| panic!("failed to bind P2P address {bind_addr}: {e}"));
        println!("P2P server listening on {}", bind_addr);

        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let chain = Arc::clone(&chain);
                    thread::spawn(move || {
                        if let Err(e) = handle_inbound_peer(stream, chain) {
                            eprintln!("P2P inbound error: {e}");
                        }
                    });
                }
                Err(e) => {
                    eprintln!("P2P accept error: {e}");
                }
            }
        }
    });
}

fn handle_inbound_peer(mut stream: TcpStream, chain: Arc<Mutex<Chain>>) -> std::io::Result<()> {
    let peer_addr = stream.peer_addr().ok();
    let mut reader = BufReader::new(stream.try_clone()?);

    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if line == "STATUS?" {
            let chain_guard = chain.lock().unwrap();
            let reply = format!(
                "STATUS height={} total_mined={}\n",
                chain_guard.height(),
                chain_guard.total_mined_reward()
            );
            stream.write_all(reply.as_bytes())?;
        } else if let Some(rest) = line.strip_prefix("GET_BLOCK height=") {
            if let Ok(h) = rest.parse::<u64>() {
                let chain_guard = chain.lock().unwrap();
                if let Some(block) = chain_guard.get_block_by_height(h) {
                    let json = serde_json::to_string(block).unwrap_or_else(|_| "{}".to_string());
                    let reply = format!("BLOCK height={} {}\n", h, json);
                    stream.write_all(reply.as_bytes())?;
                } else {
                    let reply = format!("BLOCK_NOT_FOUND height={}\n", h);
                    stream.write_all(reply.as_bytes())?;
                }
            }
        } else {
            if let Some(addr) = &peer_addr {
                eprintln!("P2P: unknown message from {}: {}", addr, line);
            } else {
                eprintln!("P2P: unknown message: {}", line);
            }
        }
    }

    Ok(())
}

/// For each peer, periodically connect and sync missing blocks.
pub fn start_outbound_peers(peers: Vec<String>, chain: Arc<Mutex<Chain>>, chain_path: PathBuf) {
    for addr in peers {
        let chain = Arc::clone(&chain);
        let chain_path = chain_path.clone();
        thread::spawn(move || loop {
            if let Err(e) = sync_with_peer(&addr, &chain, &chain_path) {
                eprintln!("P2P outbound error to {}: {}", addr, e);
            }
            thread::sleep(Duration::from_secs(15));
        });
    }
}

fn sync_with_peer(addr: &str, chain: &Arc<Mutex<Chain>>, chain_path: &PathBuf) -> std::io::Result<()> {
    let mut stream = match TcpStream::connect(addr) {
        Ok(s) => s,
        Err(e) => {
            // peer offline, not fatal
            eprintln!("P2P: failed to connect to {}: {}", addr, e);
            return Ok(());
        }
    };

    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();

    let mut reader = BufReader::new(stream.try_clone()?);

    // Ask for status
    stream.write_all(b"STATUS?\n")?;
    let mut line = String::new();
    let n = reader.read_line(&mut line)?;
    if n == 0 {
        return Ok(());
    }
    let line = line.trim().to_string();

    let mut remote_height: u64 = 0;
    if let Some(rest) = line.strip_prefix("STATUS ") {
        for token in rest.split_whitespace() {
            if let Some(v) = token.strip_prefix("height=") {
                if let Ok(h) = v.parse::<u64>() {
                    remote_height = h;
                }
            }
        }
    }

    let mut local_height = {
        let chain_guard = chain.lock().unwrap();
        chain_guard.height()
    };

    if remote_height == 0 || remote_height <= local_height {
        // nothing to do
        return Ok(());
    }

    println!(
        "P2P: peer {} height {} > local {} → syncing",
        addr, remote_height, local_height
    );

    // If we are at height 0, we need to adopt the peer's genesis block (height 0)
    // so that our genesis hash matches theirs. Otherwise block #1 will be rejected.
    if local_height == 0 {
        let cmd = "GET_BLOCK height=0\n";
        stream.write_all(cmd.as_bytes())?;

        let mut resp = String::new();
        let n = reader.read_line(&mut resp)?;
        if n == 0 {
            eprintln!("P2P: connection closed by peer {} while fetching genesis", addr);
            return Ok(());
        }
        let resp_trim = resp.trim().to_string();

        if let Some(rest) = resp_trim.strip_prefix("BLOCK height=") {
            let mut parts = rest.splitn(2, ' ');
            let h_str = parts.next().unwrap_or("");
            let json_str = parts.next().unwrap_or("");

            let got_h: u64 = match h_str.parse() {
                Ok(v) => v,
                Err(_) => {
                    eprintln!("P2P: invalid genesis BLOCK height from {}: {}", addr, h_str);
                    return Ok(());
                }
            };

            if got_h != 0 {
                eprintln!(
                    "P2P: peer {} sent BLOCK height {} when we expected 0 for genesis",
                    addr, got_h
                );
                return Ok(());
            }

            let genesis: Block = match serde_json::from_str(json_str) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!(
                        "P2P: failed to parse genesis block JSON from {}: {}",
                        addr, e
                    );
                    return Ok(());
                }
            };

            {
                let mut chain_guard = chain.lock().unwrap();
                chain_guard.blocks.clear();
                chain_guard.blocks.push(genesis);
                if let Err(e) = save_chain(chain_path, &chain_guard) {
                    eprintln!(
                        "P2P: failed to save chain after importing genesis from {}: {}",
                        addr, e
                    );
                } else {
                    println!(
                        "P2P: adopted genesis block from {}, local height now {}",
                        addr,
                        chain_guard.height()
                    );
                }
            }

            // Recompute local_height (still 0, but now genesis matches peer)
            local_height = {
                let chain_guard = chain.lock().unwrap();
                chain_guard.height()
            };
        } else if resp_trim.starts_with("BLOCK_NOT_FOUND") {
            eprintln!("P2P: peer {} does not have genesis block 0", addr);
            return Ok(());
        } else {
            eprintln!("P2P: unexpected response for genesis from {}: {}", addr, resp_trim);
            return Ok(());
        }
    }

    // Now sync blocks local_height+1 .. remote_height
    for h in (local_height + 1)..=remote_height {
        let cmd = format!("GET_BLOCK height={}\n", h);
        stream.write_all(cmd.as_bytes())?;

        let mut resp = String::new();
        let n = reader.read_line(&mut resp)?;
        if n == 0 {
            eprintln!("P2P: connection closed by peer {} while fetching block {}", addr, h);
            break;
        }
        let resp_trim = resp.trim();

        if let Some(rest) = resp_trim.strip_prefix("BLOCK height=") {
            let mut parts = rest.splitn(2, ' ');
            let h_str = parts.next().unwrap_or("");
            let json_str = parts.next().unwrap_or("");

            let got_h: u64 = match h_str.parse() {
                Ok(v) => v,
                Err(_) => {
                    eprintln!("P2P: invalid BLOCK height from {}: {}", addr, h_str);
                    break;
                }
            };

            if got_h != h {
                eprintln!("P2P: peer {} sent block height {} when we expected {}", addr, got_h, h);
                break;
            }

            let block: Block = match serde_json::from_str(json_str) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("P2P: failed to parse block JSON from {} for height {}: {}", addr, h, e);
                    break;
                }
            };

            let mut chain_guard = chain.lock().unwrap();
            match chain_guard.push_block(block) {
                Ok(_) => {
                    if let Err(e) = save_chain(chain_path, &chain_guard) {
                        eprintln!(
                            "P2P: failed to save chain after importing block {} from {}: {}",
                            h, addr, e
                        );
                    } else {
                        println!(
                            "P2P: imported block #{} from {}, new height {}",
                            h,
                            addr,
                            chain_guard.height()
                        );
                    }
                }
                Err(reason) => {
                    eprintln!("P2P: rejected block #{} from {}: {}", h, addr, reason);
                    break;
                }
            }
        } else if resp_trim.starts_with("BLOCK_NOT_FOUND") {
            eprintln!("P2P: peer {} reported BLOCK_NOT_FOUND for height {}", addr, h);
            break;
        } else {
            eprintln!("P2P: unexpected response from {}: {}", addr, resp_trim);
            break;
        }
    }

    Ok(())
}
