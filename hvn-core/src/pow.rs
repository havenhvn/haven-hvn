// hvn-core/src/pow.rs
//
// RandomX-based proof-of-work for Haven (HVN).
// We feed the SHA-256 block header hash into RandomX and then
// apply the same "leading zero bits" difficulty rule as before.

use std::ffi::c_void;
use std::sync::Mutex;

use once_cell::sync::Lazy;

use crate::types::{BlockHeader, Hash, hash_block_header};

type RandomXFlags = u32;

#[allow(non_camel_case_types)]
enum randomx_cache {}
#[allow(non_camel_case_types)]
enum randomx_dataset {}
#[allow(non_camel_case_types)]
enum randomx_vm {}

#[link(name = "randomx")]
extern "C" {
    fn randomx_get_flags() -> RandomXFlags;

    fn randomx_alloc_cache(flags: RandomXFlags) -> *mut randomx_cache;
    fn randomx_init_cache(cache: *mut randomx_cache, key: *const c_void, key_size: usize);
    fn randomx_release_cache(cache: *mut randomx_cache);

    fn randomx_create_vm(
        flags: RandomXFlags,
        cache: *mut randomx_cache,
        dataset: *mut randomx_dataset,
    ) -> *mut randomx_vm;
    fn randomx_destroy_vm(machine: *mut randomx_vm);

    fn randomx_calculate_hash(
        machine: *mut randomx_vm,
        input: *const c_void,
        input_size: usize,
        output: *mut c_void,
    );
}

struct RandomXState {
    cache: *mut randomx_cache,
    vm: *mut randomx_vm,
}

// Safe because we only ever access it behind a Mutex
unsafe impl Send for RandomXState {}
unsafe impl Sync for RandomXState {}

static RANDOMX: Lazy<Mutex<RandomXState>> = Lazy::new(|| {
    unsafe {
        let flags = randomx_get_flags();

        // 1) Allocate and initialize the cache with a fixed key (Haven mainnet)
        let cache = randomx_alloc_cache(flags);
        if cache.is_null() {
            panic!("RandomX: randomx_alloc_cache returned null");
        }

        let key: &[u8] = b"Haven HVN mainnet RandomX key v1";
        randomx_init_cache(cache, key.as_ptr() as *const c_void, key.len());

        // 2) Create a VM in "light" mode (no dataset, just cache)
        let vm = randomx_create_vm(flags, cache, std::ptr::null_mut());
        if vm.is_null() {
            panic!("RandomX: randomx_create_vm returned null");
        }

        // NOTE: we do not call randomx_destroy_vm / randomx_release_cache here.
        // The OS will clean up at process exit. That's acceptable for a long-running daemon.

        Mutex::new(RandomXState { cache, vm })
    }
});

fn randomx_hash(input: &[u8]) -> Hash {
    let mut out = [0u8; 32];
    let state = RANDOMX.lock().expect("RandomX mutex poisoned");

    unsafe {
        randomx_calculate_hash(
            state.vm,
            input.as_ptr() as *const c_void,
            input.len(),
            out.as_mut_ptr() as *mut c_void,
        );
    }

    out
}

/// Compute the PoW hash for a header using RandomX.
///
/// For simplicity and stability, we:
///   1. Compute the SHA-256 header hash (consensus-level representation)
///   2. Feed that 32-byte hash as input to RandomX
pub fn pow_hash(header: &BlockHeader) -> Hash {
    let header_hash = hash_block_header(header);
    randomx_hash(&header_hash)
}

/// Verify that the RandomX PoW hash satisfies the difficulty target.
///
/// `difficulty_bits` = how many leading zero bits are required
/// in the first 64 bits of the RandomX output.
pub fn verify_pow(header: &BlockHeader, difficulty_bits: u32) -> bool {
    let h = pow_hash(header);

    let mut first8 = [0u8; 8];
    first8.copy_from_slice(&h[0..8]);
    let value = u64::from_be_bytes(first8);

    let leading = value.leading_zeros();
    leading >= difficulty_bits
}
