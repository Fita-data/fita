//! A hash whose value is fixed by its definition, for ids that are kept in
//! files and scripts. The standard library's hash may change between Rust
//! versions, so it cannot be used for them.

/// Hashes `parts` in order. Each part is preceded by its length, so
/// `["a", "bc"]` and `["ab", "c"]` differ.
///
/// FNV-1a over the bytes, then the final step of MurmurHash3, which spreads
/// every input bit over the high bits that short ids keep.
pub(crate) fn stable_hash(parts: &[&str]) -> u64 {
    let mut hash = Fnv1a::new();
    for part in parts {
        hash.write(&(part.len() as u64).to_le_bytes());
        hash.write(part.as_bytes());
    }
    mix(hash.0)
}

/// FNV-1a, 64 bits.
struct Fnv1a(u64);

impl Fnv1a {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn new() -> Self {
        Self(Self::OFFSET)
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
    }
}

/// The 64-bit finalizer of MurmurHash3.
fn mix(mut value: u64) -> u64 {
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 33;
    value = value.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    value ^ (value >> 33)
}
