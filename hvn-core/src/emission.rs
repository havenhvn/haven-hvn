use crate::consensus::{INITIAL_BLOCK_REWARD, MAX_SUPPLY};

/// Return block reward (in HVN units for now) for a given block height.
/// height = 0 => genesis, burned / 0 subsidy.
/// height >= 1 => normal emission.
///
/// Later we can implement a smooth geometric curve. For now:
/// - constant 7_200 HVN until we refine the math.
pub fn block_reward(height: u64) -> u64 {
    if height == 0 {
        0
    } else {
        // TODO: replace with geometric emission toward MAX_SUPPLY
        INITIAL_BLOCK_REWARD.min(MAX_SUPPLY)
    }
}
