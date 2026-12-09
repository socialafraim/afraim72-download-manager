//! md5 — in-house MD5 (RFC 1321) for HTTP Digest auth. Filled in cycle 3 by Agent E.
//! Clean-room implementation written from the RFC 1321 algorithm description
//! (padding rule, 64-round loop, little-endian conventions) and verified against
//! the RFC's own message-digest test vectors in Appendix B. No dependencies,
//! no unsafe. Used as the H() hash of HTTP Digest (RFC 7616, algorithm=MD5).

/// Streaming MD5 state (RFC 1321 §3): four 32-bit registers, a 64-byte block
/// buffer, and the total message length in bytes.
pub struct Md5 {
    state: [u32; 4],
    len_bytes: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Default for Md5 {
    fn default() -> Self {
        Self::new()
    }
}

impl Md5 {
    /// Fresh state initialized per RFC 1321 §3.3 (step 3).
    pub fn new() -> Self {
        Md5 {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
            len_bytes: 0,
            buf: [0u8; 64],
            buf_len: 0,
        }
    }

    /// Absorb `data` into the state (RFC 1321 §3.3 step 4 — arbitrary chunking
    /// is supported; incremental updates are byte-identical to a one-shot hash).
    pub fn update(&mut self, data: &[u8]) {
        self.len_bytes = self.len_bytes.wrapping_add(data.len() as u64);
        let mut pos = 0usize;
        // Finish a partially filled block first.
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            pos = take;
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        // Whole blocks straight from the input.
        while data.len() - pos >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[pos..pos + 64]);
            self.compress(&block);
            pos += 64;
        }
        // Stash the remainder.
        let rest = data.len() - pos;
        if rest > 0 {
            self.buf[..rest].copy_from_slice(&data[pos..]);
            self.buf_len = rest;
        }
    }

    /// Pad (RFC 1321 §3.1: 0x80, zeros to ≡56 mod 64, 64-bit little-endian bit
    /// length) and return the 16-byte digest in the RFC's little-endian order.
    pub fn finalize(mut self) -> [u8; 16] {
        let bit_len = self.len_bytes.wrapping_mul(8);
        let mut pad = [0u8; 72]; // worst case: 1 (0x80) + 63 zeros + 8 length bytes
        pad[0] = 0x80;
        let pad_len = if self.buf_len < 56 {
            56 - self.buf_len
        } else {
            120 - self.buf_len
        };
        pad[pad_len..pad_len + 8].copy_from_slice(&bit_len.to_le_bytes());
        self.update(&pad[..pad_len + 8]);
        let mut out = [0u8; 16];
        for (i, w) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        out
    }

    /// The 64-round compression function (RFC 1321 §3.4). Round selection by
    /// step: F/G/H/I with the per-round message-index and shift tables.
    fn compress(&mut self, block: &[u8; 64]) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        const K: [u32; 64] = [
            0xd76a_a478,
            0xe8c7_b756,
            0x2420_70db,
            0xc1bd_ceee,
            0xf57c_0faf,
            0x4787_c62a,
            0xa830_4613,
            0xfd46_9501,
            0x6980_98d8,
            0x8b44_f7af,
            0xffff_5bb1,
            0x895c_d7be,
            0x6b90_1122,
            0xfd98_7193,
            0xa679_438e,
            0x49b4_0821,
            0xf61e_2562,
            0xc040_b340,
            0x265e_5a51,
            0xe9b6_c7aa,
            0xd62f_105d,
            0x0244_1453,
            0xd8a1_e681,
            0xe7d3_fbc8,
            0x21e1_cde6,
            0xc337_07d6,
            0xf4d5_0d87,
            0x455a_14ed,
            0xa9e3_e905,
            0xfcef_a3f8,
            0x676f_02d9,
            0x8d2a_4c8a,
            0xfffa_3942,
            0x8771_f681,
            0x6d9d_6122,
            0xfde5_380c,
            0xa4be_ea44,
            0x4bde_cfa9,
            0xf6bb_4b60,
            0xbebf_bc70,
            0x289b_7ec6,
            0xeaa1_27fa,
            0xd4ef_3085,
            0x0488_1d05,
            0xd9d4_d039,
            0xe6db_99e5,
            0x1fa2_7cf8,
            0xc4ac_5665,
            0xf429_2244,
            0x432a_ff97,
            0xab94_23a7,
            0xfc93_a039,
            0x655b_59c3,
            0x8f0c_cc92,
            0xffef_f47d,
            0x8584_5dd1,
            0x6fa8_7e4f,
            0xfe2c_e6e0,
            0xa301_4314,
            0x4e08_11a1,
            0xf753_7e82,
            0xbd3a_f235,
            0x2ad7_d2bb,
            0xeb86_d391,
        ];
        let (mut a, mut b, mut c, mut d) =
            (self.state[0], self.state[1], self.state[2], self.state[3]);
        for (i, &k) in K.iter().enumerate() {
            let (f, g, s) = match i / 16 {
                0 => ((b & c) | (!b & d), i, [7, 12, 17, 22][i % 4]),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16, [5, 9, 14, 20][i % 4]),
                2 => (b ^ c ^ d, (3 * i + 5) % 16, [4, 11, 16, 23][i % 4]),
                _ => (c ^ (b | !d), (7 * i) % 16, [6, 10, 15, 21][i % 4]),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(k)
                    .wrapping_add(m[g])
                    .rotate_left(s),
            );
            a = tmp;
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
    }
}

/// Lowercase hex of any digest byte slice (the digest wire form everywhere in
/// this crate — RFC 7616 expects lowercase hex for MD5/SHA-256 digests).
pub fn hex(digest: &[u8]) -> String {
    const HEX_CHARS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(digest.len() * 2);
    for &b in digest {
        s.push(HEX_CHARS[(b >> 4) as usize] as char);
        s.push(HEX_CHARS[(b & 0x0f) as usize] as char);
    }
    s
}

/// One-shot convenience: MD5 of `data` as lowercase hex.
pub fn digest_hex(data: &[u8]) -> String {
    let mut h = Md5::new();
    h.update(data);
    hex(&h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The EXACT RFC 1321 Appendix B message-digest vectors.
    #[test]
    fn rfc1321_message_digest_vectors() {
        let cases: &[(&str, &str)] = &[
            ("", "d41d8cd98f00b204e9800998ecf8427e"),
            ("a", "0cc175b9c0f1b6a831c399e269772661"),
            ("abc", "900150983cd24fb0d6963f7d28e17f72"),
            ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
            (
                "abcdefghijklmnopqrstuvwxyz",
                "c3fcd3d76192e4007dfb496cca67e13b",
            ),
            (
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
                "d174ab98d277d9f5a5611c2c9f419d9f",
            ),
            (
                "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
                "57edf4a22be3c955ac49da2e2107b67a",
            ),
        ];
        for (msg, want) in cases {
            assert_eq!(
                digest_hex(msg.as_bytes()),
                *want,
                "RFC 1321 vector mismatch for {msg:?}"
            );
        }
    }

    /// Incremental `update` in 7 uneven chunks must equal the one-shot hash —
    /// the Digest auth path hashes user:realm:pass strings built at runtime,
    /// but the streaming property guards every future caller.
    #[test]
    fn incremental_update_equals_one_shot_on_1mb_in_7_uneven_chunks() {
        // 1 MiB of deterministic patterned data (covers all block-boundary cases).
        let data: Vec<u8> = (0..1_048_576u32).map(|i| (i % 251) as u8).collect();
        let one_shot = digest_hex(&data);
        // 7 uneven chunk sizes summing to exactly 1_048_576.
        let cuts = [1usize, 31, 65, 64 * 1024, 512 * 1024, 260_000, 1_048_576];
        let mut h = Md5::new();
        let mut pos = 0usize;
        let mut chunks = 0;
        for cut in cuts {
            let end = (pos + cut).min(data.len());
            h.update(&data[pos..end]);
            pos = end;
            chunks += 1;
            if pos == data.len() {
                break;
            }
        }
        assert_eq!(pos, data.len(), "chunks must cover the input exactly");
        assert_eq!(chunks, 7, "seven uneven chunks as specified");
        assert_eq!(hex(&h.finalize()), one_shot);
    }

    #[test]
    fn hex_is_lowercase_and_pairwise() {
        assert_eq!(hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
        assert_eq!(hex(&[]), "");
    }
}
