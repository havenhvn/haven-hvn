# Haven (HVN) – Minimal PoW Chain

Haven (HVN) is a minimal proof-of-work blockchain with:

- Fixed block reward (currently 7,200 HVN per block)
- Target block time: 10 seconds
- JSON RPC + simple P2P protocol
- CPU mining (RandomX-based) for fair distribution

## Seed node

Official seed / reference node:

- Host: `hvngim.org`
- P2P: `hvngim.org:4000`
- RPC: `hvngim.org:4001`
- Website: https://hvngim.org

## Build (Linux)

```bash
git clone https://github.com/havenhvn/haven-hvn.git
cd haven-hvn

# build release
cargo build --release -p hvn-node

target/release/hvn-node
./hvn-node \
  --data-dir ./data \
  --rpc-bind 0.0.0.0:5001 \
  --p2p-bind 0.0.0.0:4000 \
  --peer seed.hvngim.org:4000 \
  --coinbase-address hvn1YOURADDRESS

chmod +x mine-haven.sh
./mine-haven.sh

⚠️ Always set --coinbase-address or you will mine to the default dev address.

One-click miner (Linux)

Prebuilt bundle + script:

https://hvngim.org
 (Downloads section)

Unpack and run:
Windows build

Windows x86_64 binary is provided in the releases / downloads on:

https://hvngim.org

To run:

hvn-node.exe --help
License

TBD – MIT / Apache-2.0 or similar.
