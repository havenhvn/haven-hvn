use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use hvn_core::chain::Chain;
use serde_json;

/// Start a simple HTTP RPC server on the given address, e.g. "0.0.0.0:4001".
/// Endpoints:
///   GET /status          -> {"height":..., "total_mined":...}
///   GET /block/latest    -> latest block as JSON
///   GET /block/<height>  -> specific block as JSON
///   GET /balance/<addr>  -> {"address":"...","balance":...}
pub fn start_rpc_server(addr: String, chain: Arc<Mutex<Chain>>) {
    thread::spawn(move || {
        let listener = TcpListener::bind(&addr)
            .unwrap_or_else(|e| panic!("failed to bind RPC address {addr}: {e}"));
        println!("RPC server listening on http://{addr}/status");

        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    let chain = Arc::clone(&chain);
                    thread::spawn(move || {
                        if let Err(e) = handle_client(&mut stream, chain) {
                            eprintln!("RPC client error: {e}");
                        }
                    });
                }
                Err(e) => {
                    eprintln!("RPC accept error: {e}");
                }
            }
        }
    });
}

fn write_json(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let status_line = match status {
        200 => "HTTP/1.1 200 OK",
        400 => "HTTP/1.1 400 Bad Request",
        404 => "HTTP/1.1 404 Not Found",
        _ => "HTTP/1.1 500 Internal Server Error",
    };

    let response = format!(
        "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())
}

fn handle_client(stream: &mut TcpStream, chain: Arc<Mutex<Chain>>) -> std::io::Result<()> {
    let mut buffer = [0u8; 1024];
    let n = stream.read(&mut buffer)?;
    if n == 0 {
        return Ok(());
    }

    let request = String::from_utf8_lossy(&buffer[..n]);

    // Very simple HTTP parsing: GET <path> HTTP/1.1
    let mut path = "/";
    if let Some(line) = request.lines().next() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            path = parts[1];
        }
    }

    match path {
        "/status" => {
            let chain_guard = chain.lock().unwrap();
            let body = format!(
                "{{\"height\":{},\"total_mined\":{}}}",
                chain_guard.height(),
                chain_guard.total_mined_reward()
            );
            write_json(stream, 200, &body)?;
        }

        "/block/latest" | "/blocks/latest" => {
            let chain_guard = chain.lock().unwrap();
            let tip = chain_guard.tip();
            let body = serde_json::to_string(tip)
                .unwrap_or_else(|_| "{\"error\":\"serialize\"}".to_string());
            write_json(stream, 200, &body)?;
        }

        _ if path.starts_with("/block/") => {
            let height_str = &path["/block/".len()..];
            match height_str.parse::<u64>() {
                Ok(h) => {
                    let chain_guard = chain.lock().unwrap();
                    if let Some(block) = chain_guard.get_block_by_height(h) {
                        let body = serde_json::to_string(block)
                            .unwrap_or_else(|_| "{\"error\":\"serialize\"}".to_string());
                        write_json(stream, 200, &body)?;
                    } else {
                        write_json(stream, 404, "{\"error\":\"block not found\"}")?;
                    }
                }
                Err(_) => {
                    write_json(stream, 400, "{\"error\":\"invalid height\"}")?;
                }
            }
        }

        _ if path.starts_with("/balance/") => {
            let addr = &path["/balance/".len()..];
            let chain_guard = chain.lock().unwrap();
            let balance = chain_guard.balance_of_address(addr);
            let body = format!(
                "{{\"address\":\"{}\",\"balance\":{}}}",
                addr, balance
            );
            write_json(stream, 200, &body)?;
        }

        _ => {
            write_json(stream, 404, "{\"error\":\"Not found\"}")?;
        }
    }

    Ok(())
}
