//! Read-only training observations, SSBU 13.0.5 main build ID
//! 21450c647b8c5940ed5b68218ea128fd3c5d597d. RVAs are relative to main.
//! Each entry covers a specific sequence (RVA, AArch64 words, FNV-1a over
//! little-endian bytes). Check at startup, never interpret arbitrary instructions.
pub(super) type Guard = (usize, usize, u64);
pub(super) const DEFENSE: &[Guard] = &[
    (0x4c6a80, 17, 0x3de6d7a25de0d813), // group row -> collision object -> virtual center
    (0x4c5de0, 16, 0xed930182818e1b1d), // sleep and part status
    (0x4c6190, 5, 0x31049c561411a9cf),  // signed group part count
    (0x4c6af0, 2, 0xe1e31c9f2ec1cc42),  // allocated groups
    (0x4c38c4, 30, 0xdf4e5433561afb9c), // transform inputs, active byte
    (0x4c6ce4, 19, 0xdb006ccd36f14867), // rows, slot range
    (0x3e8e34, 9, 0x79e5c38d9580b1a4),  // scaled radius, start and delta
    (0x3e8ef8, 35, 0xab05ff521e127e6b), // axis basis and lengths
    (0x51e480, 9, 0xdec83ecf3e360267),  // center = origin + half delta
];
pub(super) const SCALARS: &[Guard] = &[
    (0x4c6120, 7, 0xada3f13b49aaf812), // limit includes module multiplier
    (0x4c5fa0, 5, 0x46d7ee4b75a04a03),
    (0x4c6ad0, 5, 0x7d8f4347ccfe63c7),
    (0x4c6b00, 5, 0x6f3bcf1fc4188faf),
    (0x4c6060, 5, 0xe15a68c76d09847f),
    (0x4c60a0, 5, 0x552b62737e861e1b),
    (0x4c60e0, 5, 0xb76bbec86abd9413),
];
pub(super) const SEARCH: &[Guard] = &[
    (0x4c0310, 5, 0xf94553533437460e), // selected radius
    (0x51d6a0, 2, 0xd0302fc95c1b41b2), // sphere center
    (0x4c02d0, 2, 0xd22b7ba6b66eae39),
    (0x4c02e0, 11, 0x3386a812c3110893), // sleep and slot status
    (0x4c0614, 3, 0x6d7f178a515680b7),  // capacity, distinct from active count
    (0x4c0680, 1, 0xd24831198edc6f46),
    (0x4c06b8, 12, 0xa25a5969cc9f6c67), // entry -> collision row and slot
    (0x4c081c, 18, 0xe59d7b8a348cd8db), // bone, local offsets and radius
    (0x4c0774, 12, 0x75f9eee8a9a96b55), // world override path
    (0x4c0aa4, 5, 0x89a2e12ffdd38bc4),  // slot stride
    (0x4c044c, 23, 0x3f79228c7f11b0ae),
    (0x4c0898, 3, 0x58cee1a1d9e9245c),
];
pub(super) fn checksum(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

pub(super) fn dispatch(bytes: &[u8; 16], field: usize, slot: usize, reg: u32) -> bool {
    // The vtable is in X8. The branch target uses the first free argument register.
    let words = [
        0xf9400000 | (field as u32 / 8) << 10,
        0xf9400008,
        0xf9400100 | (slot as u32 / 8) << 10 | reg,
        0xd61f0000 | reg << 5,
    ];
    words
        .iter()
        .zip(bytes.as_chunks::<4>().0)
        .all(|(w, b)| w.to_le_bytes() == *b)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_shield_wrapper_does_not_branch_via_the_vtable_register() {
        let mut bytes = [0; 16];
        for (chunk, word) in
            bytes
                .as_chunks_mut::<4>().0.iter_mut()
                .zip([0xf9408000u32, 0xf9400008, 0xf940cd03, 0xd61f0060])
        {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        assert!(dispatch(&bytes, 0x100, 0x198, 3));
        assert!(!dispatch(&bytes, 0x108, 0x198, 3));
        assert!(!dispatch(&bytes, 0x100, 0x198, 8));
        bytes[8] ^= 1;
        assert!(!dispatch(&bytes, 0x100, 0x198, 3));
    }
}
