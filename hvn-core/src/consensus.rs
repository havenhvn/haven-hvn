// Consensus / chain constants for Haven (HVN)

/// Ticker symbol for the chain.
pub const TICKER: &str = "HVN";

/// Hard cap on total supply: 21,000,000,000 HVN (in HVN units for now).
pub const MAX_SUPPLY: u64 = 21_000_000_000;

/// Target block time in seconds.
pub const TARGET_BLOCK_TIME_SECS: u64 = 10;

/// Initial block reward at height 1 (in HVN units for now).
pub const INITIAL_BLOCK_REWARD: u64 = 7_200;

/// Initial difficulty for PoW, expressed in "leading zero bits"
/// of the first 64 bits of the block hash.
/// 20 is still easy on a modern CPU; if mining feels too slow,
/// try lowering to 16 or 12.
pub const INITIAL_DIFFICULTY_BITS: u32 = 8;
