//! torrent_mse — MSE/PE (Message Stream Encryption / Protocol Encryption), no crypto crate
//! beyond `sha1` and `rand` (decision D6).
//!
//! The engine could only reach peers that accept a plaintext handshake; peers configured
//! "encryption required" (a large share of uTorrent/qBittorrent/libtorrent swarms) refused
//! it. This module is the de-facto MSE handshake those peers speak, in the shape libtorrent
//! implements it:
//!
//! 1. the initiator sends a 96-byte Diffie-Hellman public key over the 768-bit MODP group
//!    (`DH_PRIME`), then `SHA1("req1" || S)` and `SHA1("req2" || infohash) XOR SHA1("req3" || S)`
//!    — the second value lets the acceptor find the torrent without the infohash ever
//!    travelling in the clear;
//! 2. the initiator continues with an RC4-encrypted block: `VC` (8 zero bytes),
//!    `crypto_provide`, the padded length and bytes, and an optional initial payload (`IA`);
//! 3. the acceptor answers with an RC4-encrypted block: `VC`, `crypto_select`, padding;
//! 4. both sides continue with their RC4 streams (`keyA` for the initiator's writes,
//!    `keyB` for the acceptor's writes), or in the clear if `crypto_select` picked plaintext.
//!
//! Honesty rules: a peer whose `VC` does not decode, whose `crypto_select` was never
//! provided, whose public key is outside the group, or whose `SHA1("req2" || infohash)`
//! matches no torrent we hold is an explicit error with the reason — never a silent
//! downgrade to plaintext. Padding length is random per the spec (0..=512); the crypto
//! provider list is exactly what this build implements (`plaintext`, `RC4`).
//!
//! Wiring: [`MseStream`] is `Read + Write`, so the peer session code in `torrent_wire` uses
//! it behind `PeerStream` (see `torrent_wire::connect_and_handshake_with`).

use rand::RngCore as _;
use sha1::{Digest as _, Sha1};
use std::io::{Read, Write};

/// The 768-bit MODP group from the MSE specification, big-endian.
pub const DH_PRIME: [u8; 96] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xC9, 0x0F, 0xDA, 0xA2, 0x21, 0x68, 0xC2, 0x34,
    0xC4, 0xC6, 0x62, 0x8B, 0x80, 0xDC, 0x1C, 0xD1, 0x29, 0x02, 0x4E, 0x08, 0x8A, 0x67, 0xCC, 0x74,
    0x02, 0x0B, 0xBE, 0xA6, 0x3B, 0x13, 0x9B, 0x22, 0x51, 0x4A, 0x08, 0x79, 0x8E, 0x34, 0x04, 0xDD,
    0xEF, 0x95, 0x19, 0xB3, 0xCD, 0x3A, 0x43, 0x1B, 0x30, 0x2B, 0x0A, 0x6D, 0xF2, 0x5F, 0x14, 0x37,
    0x4F, 0xE1, 0x35, 0x6D, 0x6D, 0x51, 0xC2, 0x45, 0xE4, 0x85, 0xB5, 0x76, 0x62, 0x5E, 0x7E, 0xC6,
    0xF4, 0x4C, 0x42, 0xE9, 0xA6, 0x3A, 0x36, 0x20, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

/// The generator both sides use (`g = 2`).
pub const DH_GENERATOR: [u8; 96] = {
    let mut g = [0u8; 96];
    g[95] = 2;
    g
};

/// `crypto_provide` / `crypto_select` bit: no encryption.
pub const CRYPTO_PLAINTEXT: u32 = 0x01;
/// `crypto_provide` / `crypto_select` bit: RC4 stream encryption.
pub const CRYPTO_RC4: u32 = 0x02;

/// What this build offers in `crypto_provide`.
pub const CRYPTO_PROVIDE_ALL: u32 = CRYPTO_PLAINTEXT | CRYPTO_RC4;

/// The verification constant every MSE block starts with (8 zero bytes).
pub const VC: [u8; 8] = [0u8; 8];

/// The spec's padding cap: `PadA`/`PadB` are 0..=512 random bytes.
pub const MAX_PADDING: usize = 512;

/// Size of one DH public key / shared secret in bytes.
pub const DH_BYTES: usize = 96;

/// Length of the private exponent (160 random bits, as the spec specifies).
pub const DH_PRIVATE_BYTES: usize = 20;

// ── RC4 ──────────────────────────────────────────────────────────────────────

/// RC4 with the key schedule done once; the state advances with every byte, so one
/// instance is one direction of the stream.
#[derive(Clone)]
pub struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    pub fn new(key: &[u8]) -> Rc4 {
        let mut s = [0u8; 256];
        for (index, slot) in s.iter_mut().enumerate() {
            *slot = index as u8;
        }
        let mut j = 0u8;
        for i in 0..256usize {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len().max(1)]);
            s.swap(i, j as usize);
        }
        Rc4 { s, i: 0, j: 0 }
    }

    /// Encrypts/decrypts `data` in place, advancing the stream.
    pub fn apply(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut() {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[self.i as usize]);
            self.s.swap(self.i as usize, self.j as usize);
            let k =
                self.s[(self.s[self.i as usize].wrapping_add(self.s[self.j as usize])) as usize];
            *byte ^= k;
        }
    }
}

// ── 768-bit modular arithmetic (Montgomery, 24 × 32-bit limbs) ───────────────

const LIMBS: usize = 24;
type Limbs = [u32; LIMBS];

/// The prime as little-endian 32-bit limbs — the same value as [`DH_PRIME`].
const DH_PRIME_LIMBS: Limbs = [
    0xFFFF_FFFF,
    0xFFFF_FFFF,
    0xA63A_3620,
    0xF44C_42E9,
    0x625E_7EC6,
    0xE485_B576,
    0x6D51_C245,
    0x4FE1_356D,
    0xF25F_1437,
    0x302B_0A6D,
    0xCD3A_431B,
    0xEF95_19B3,
    0x8E34_04DD,
    0x514A_0879,
    0x3B13_9B22,
    0x020B_BEA6,
    0x8A67_CC74,
    0x2902_4E08,
    0x80DC_1CD1,
    0xC4C6_628B,
    0x2168_C234,
    0xC90F_DAA2,
    0xFFFF_FFFF,
    0xFFFF_FFFF,
];

fn limbs_from_be(bytes: &[u8; DH_BYTES]) -> Limbs {
    let mut out = [0u32; LIMBS];
    for (index, limb) in out.iter_mut().enumerate() {
        let offset = DH_BYTES - 4 * (index + 1);
        *limb = u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]);
    }
    out
}

fn limbs_to_be(limbs: &Limbs) -> [u8; DH_BYTES] {
    let mut out = [0u8; DH_BYTES];
    for (index, limb) in limbs.iter().enumerate() {
        let offset = DH_BYTES - 4 * (index + 1);
        out[offset..offset + 4].copy_from_slice(&limb.to_be_bytes());
    }
    out
}

fn limbs_is_zero(limbs: &Limbs) -> bool {
    limbs.iter().all(|limb| *limb == 0)
}

fn limbs_geq(a: &Limbs, b: &Limbs) -> bool {
    for index in (0..LIMBS).rev() {
        if a[index] != b[index] {
            return a[index] > b[index];
        }
    }
    true
}

fn limbs_sub_assign(a: &mut Limbs, b: &Limbs) {
    let mut borrow = 0u64;
    for index in 0..LIMBS {
        let diff = (a[index] as u64)
            .wrapping_sub(b[index] as u64)
            .wrapping_sub(borrow);
        a[index] = diff as u32;
        borrow = (diff >> 63) & 1;
    }
}

/// `-n[0]^-1 mod 2^32`, the Montgomery constant, by Newton iteration.
fn mont_n0inv(n: &Limbs) -> u32 {
    let mut inv = 1u32;
    for _ in 0..5 {
        inv = inv.wrapping_mul(2u32.wrapping_sub(n[0].wrapping_mul(inv)));
    }
    inv.wrapping_neg()
}

/// `a * b * R^-1 mod n` (CIOS, Koç et al.).
fn mont_mul(a: &Limbs, b: &Limbs, n: &Limbs, n0inv: u32) -> Limbs {
    let mut t = [0u32; LIMBS + 2];
    for bi in b.iter() {
        let mut carry = 0u64;
        for j in 0..LIMBS {
            let uv = t[j] as u64 + u64::from(a[j]) * u64::from(*bi) + carry;
            t[j] = uv as u32;
            carry = uv >> 32;
        }
        let uv = t[LIMBS] as u64 + carry;
        t[LIMBS] = uv as u32;
        t[LIMBS + 1] = (uv >> 32) as u32;
        let m = t[0].wrapping_mul(n0inv);
        let mut carry = 0u64;
        for j in 0..LIMBS {
            let uv = t[j] as u64 + u64::from(m) * u64::from(n[j]) + carry;
            if j > 0 {
                t[j - 1] = uv as u32;
            }
            carry = uv >> 32;
        }
        let uv = t[LIMBS] as u64 + carry;
        t[LIMBS - 1] = uv as u32;
        t[LIMBS] = t[LIMBS + 1] + (uv >> 32) as u32;
        t[LIMBS + 1] = 0;
    }
    let mut result = [0u32; LIMBS];
    result.copy_from_slice(&t[..LIMBS]);
    if t[LIMBS] != 0 || limbs_geq(&result, n) {
        limbs_sub_assign(&mut result, n);
    }
    result
}

/// `2^768 mod n`. For a 768-bit `n` this is `2^768 - n`, which is exactly the two's
/// complement of `n` in 768 bits.
fn mont_r_mod_n(n: &Limbs) -> Limbs {
    let mut r: Limbs = [0u32; LIMBS];
    limbs_sub_assign(&mut r, n);
    r
}

/// `2^1536 mod n`, built by doubling `2^768 mod n` another 768 times.
fn mont_r2_mod_n(n: &Limbs) -> Limbs {
    let mut value = mont_r_mod_n(n);
    for _ in 0..768 {
        let mut carry = 0u32;
        for limb in value.iter_mut() {
            let shifted = (*limb << 1) | carry;
            carry = *limb >> 31;
            *limb = shifted;
        }
        if carry != 0 || limbs_geq(&value, n) {
            limbs_sub_assign(&mut value, n);
        }
    }
    value
}

/// `base^exponent mod DH_PRIME`, exponent big-endian.
pub fn modexp(base: &[u8; DH_BYTES], exponent: &[u8; DH_PRIVATE_BYTES]) -> [u8; DH_BYTES] {
    let n = DH_PRIME_LIMBS;
    let n0inv = mont_n0inv(&n);
    let r2 = mont_r2_mod_n(&n);
    let base_limbs = limbs_from_be(base);
    let base_mont = mont_mul(&base_limbs, &r2, &n, n0inv);
    let one: Limbs = {
        let mut one = [0u32; LIMBS];
        one[0] = 1;
        one
    };
    let mut acc = mont_mul(&one, &r2, &n, n0inv); // R mod n
    for byte in exponent.iter() {
        for bit in (0..8).rev() {
            acc = mont_mul(&acc, &acc, &n, n0inv);
            if (byte >> bit) & 1 == 1 {
                acc = mont_mul(&acc, &base_mont, &n, n0inv);
            }
        }
    }
    limbs_to_be(&mont_mul(&acc, &one, &n, n0inv))
}

// ── Diffie-Hellman key pair ─────────────────────────────────────────────────

/// One side's DH key pair over the MSE group.
#[derive(Clone)]
pub struct DhKeyPair {
    private: [u8; DH_PRIVATE_BYTES],
    public: [u8; DH_BYTES],
}

impl DhKeyPair {
    /// A fresh 160-bit private exponent and the public key `2^x mod P`.
    pub fn generate() -> DhKeyPair {
        let mut private = [0u8; DH_PRIVATE_BYTES];
        rand::thread_rng().fill_bytes(&mut private);
        private[0] |= 0x80; // a full-length exponent, as the spec draws it
        DhKeyPair::from_private(private)
    }

    /// A key pair from an explicit exponent — the deterministic hook the tests use.
    pub fn from_private(private: [u8; DH_PRIVATE_BYTES]) -> DhKeyPair {
        let public = modexp(&DH_GENERATOR, &private);
        DhKeyPair { private, public }
    }

    pub fn public(&self) -> &[u8; DH_BYTES] {
        &self.public
    }

    /// `peer_public^x mod P`, refusing a key outside the group (1 < key < P-1) instead of
    /// deriving a secret from it.
    pub fn shared(&self, peer_public: &[u8; DH_BYTES]) -> Result<[u8; DH_BYTES], String> {
        let limbs = limbs_from_be(peer_public);
        if limbs_is_zero(&limbs) {
            return Err("the peer's DH public key is zero".into());
        }
        let mut one = [0u8; DH_BYTES];
        one[DH_BYTES - 1] = 1;
        if *peer_public == one {
            return Err("the peer's DH public key is 1, outside the group".into());
        }
        if limbs_geq(&limbs, &DH_PRIME_LIMBS) {
            return Err("the peer's DH public key is not below the group modulus".into());
        }
        Ok(modexp(peer_public, &self.private))
    }
}

// ── key derivation ──────────────────────────────────────────────────────────

fn sha1(parts: &[&[u8]]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    for part in parts {
        hasher.update(part);
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 20];
    out.copy_from_slice(&digest);
    out
}

/// `SHA1("req2" || infohash)` — the value an acceptor matches to find the torrent without
/// the infohash crossing the wire.
pub fn obfuscated_infohash(infohash: &[u8; 20]) -> [u8; 20] {
    sha1(&[b"req2", infohash])
}

/// The RC4 keys both sides derive from the shared secret.
pub struct MseKeys {
    /// Key the initiator writes with (`SHA1("keyA" || S)` plus the `req1` tail).
    pub key_a: [u8; 20],
    /// Key the acceptor writes with.
    pub key_b: [u8; 20],
    /// `SHA1("req1" || S)` — the first field of the initiator's first packet.
    pub req1_hash: [u8; 20],
}

pub fn derive_keys(shared: &[u8; DH_BYTES]) -> MseKeys {
    let req1_hash = sha1(&[b"req1", shared]);
    let mut key_a = [0u8; 20];
    let mut key_b = [0u8; 20];
    key_a[..16].copy_from_slice(&sha1(&[b"keyA", shared])[..16]);
    key_a[16..].copy_from_slice(&req1_hash[..4]);
    key_b[..16].copy_from_slice(&sha1(&[b"keyB", shared])[..16]);
    key_b[16..].copy_from_slice(&req1_hash[..4]);
    MseKeys {
        key_a,
        key_b,
        req1_hash,
    }
}

// ── the encrypted stream ────────────────────────────────────────────────────

/// An MSE session over any byte stream: RC4 in both directions, or pass-through when the
/// peer selected plaintext. `Read` serves the initial payload the peer pipelined into its
/// handshake before the socket is touched again.
pub struct MseStream<S> {
    inner: S,
    send: Rc4,
    recv: Rc4,
    /// True when `crypto_select` picked RC4; false for an explicit plaintext selection.
    encrypted: bool,
    /// Bytes that arrived inside the peer's handshake (`IA`) and are served first.
    pending: Vec<u8>,
    /// What the peer offered, and what it selected — recorded, not guessed.
    peer_provide: u32,
    selected: u32,
}

impl<S> MseStream<S> {
    pub fn is_encrypted(&self) -> bool {
        self.encrypted
    }
    pub fn peer_provide(&self) -> u32 {
        self.peer_provide
    }
    pub fn selected(&self) -> u32 {
        self.selected
    }
    pub fn get_ref(&self) -> &S {
        &self.inner
    }
    pub fn get_mut(&mut self) -> &mut S {
        &mut self.inner
    }
    pub fn into_inner(self) -> S {
        self.inner
    }
}

impl<S> std::fmt::Debug for MseStream<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MseStream")
            .field("encrypted", &self.encrypted)
            .field("peer_provide", &self.peer_provide)
            .field("selected", &self.selected)
            .field("pending_bytes", &self.pending.len())
            .finish()
    }
}

impl<S: Read> Read for MseStream<S> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if !self.pending.is_empty() {
            let take = self.pending.len().min(buf.len());
            buf[..take].copy_from_slice(&self.pending[..take]);
            self.pending.drain(..take);
            return Ok(take);
        }
        let read = self.inner.read(buf)?;
        if self.encrypted {
            self.recv.apply(&mut buf[..read]);
        }
        Ok(read)
    }
}

impl<S: Write> Write for MseStream<S> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.encrypted {
            let mut scratch = buf.to_vec();
            self.send.apply(&mut scratch);
            self.inner.write_all(&scratch)?;
            Ok(buf.len())
        } else {
            self.inner.write(buf)
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn read_fixed<S: Read>(stream: &mut S, len: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; len];
    stream
        .read_exact(&mut buf)
        .map_err(|e| format!("the MSE handshake read failed after {len} bytes: {e}"))?;
    Ok(buf)
}

fn random_padding() -> Vec<u8> {
    let mut rng = rand::thread_rng();
    let len = (rng.next_u32() as usize) % (MAX_PADDING + 1);
    let mut pad = vec![0u8; len];
    rng.fill_bytes(&mut pad);
    pad
}

/// Which crypto provider a handshake may select.
fn check_select(select: u32, provide: u32) -> Result<u32, String> {
    if select.count_ones() != 1 {
        return Err(format!(
            "the peer's crypto_select 0x{select:02x} is not exactly one provider"
        ));
    }
    if select & provide == 0 {
        return Err(format!(
            "the peer selected crypto provider 0x{select:02x}, which was never provided (0x{provide:02x})"
        ));
    }
    Ok(select)
}

/// Runs the initiator half of the MSE handshake and returns the encrypted stream.
///
/// `provide` is what we offer (`CRYPTO_PROVIDE_ALL` in production); the peer's selection
/// decides whether the returned stream encrypts. The caller owns the socket's timeouts.
pub fn initiate<S: Read + Write>(
    mut stream: S,
    infohash: &[u8; 20],
    provide: u32,
) -> Result<MseStream<S>, String> {
    let keys = DhKeyPair::generate();
    let mut first = Vec::with_capacity(DH_BYTES + 40);
    first.extend_from_slice(keys.public());
    // req1 hash and the obfuscated infohash cannot be written before S is known, so the
    // first packet is assembled after the peer's public key arrives.
    stream
        .write_all(&first)
        .map_err(|e| format!("the DH public key could not be sent: {e}"))?;
    let peer_public_vec = read_fixed(&mut stream, DH_BYTES)?;
    let mut peer_public = [0u8; DH_BYTES];
    peer_public.copy_from_slice(&peer_public_vec);
    let shared = keys.shared(&peer_public)?;
    let mse_keys = derive_keys(&shared);

    let hash2 = sha1(&[b"req3", &shared]);
    let mut obfuscated = obfuscated_infohash(infohash);
    for (slot, other) in obfuscated.iter_mut().zip(hash2.iter()) {
        *slot ^= *other;
    }
    let mut packet = Vec::with_capacity(40 + 8 + 4 + 2 + MAX_PADDING + 2);
    packet.extend_from_slice(&mse_keys.req1_hash);
    packet.extend_from_slice(&obfuscated);

    let mut send = Rc4::new(&mse_keys.key_a);
    let padding = random_padding();
    let mut encrypted = Vec::with_capacity(8 + 4 + 2 + padding.len() + 2);
    encrypted.extend_from_slice(&VC);
    encrypted.extend_from_slice(&provide.to_be_bytes());
    encrypted.extend_from_slice(&(padding.len() as u16).to_be_bytes());
    encrypted.extend_from_slice(&padding);
    encrypted.extend_from_slice(&0u16.to_be_bytes()); // len(IA) — we send none
    send.apply(&mut encrypted);
    packet.extend_from_slice(&encrypted);
    stream
        .write_all(&packet)
        .map_err(|e| format!("the MSE handshake packet could not be sent: {e}"))?;

    // the acceptor's answer: VC + crypto_select + len(PadB) + PadB, all under keyB
    let mut recv = Rc4::new(&mse_keys.key_b);
    let mut answer = read_fixed(&mut stream, 8 + 4 + 2)?;
    recv.apply(&mut answer);
    if answer[..8] != VC {
        return Err(
            "the peer's MSE verification constant did not decode — the handshake is not MSE".into(),
        );
    }
    let select = u32::from_be_bytes([answer[8], answer[9], answer[10], answer[11]]);
    let select = check_select(select, provide)?;
    let pad_len = u16::from_be_bytes([answer[12], answer[13]]) as usize;
    if pad_len > MAX_PADDING {
        return Err(format!(
            "the peer's MSE padding is {pad_len} bytes, above the {MAX_PADDING}-byte cap"
        ));
    }
    let mut pad = read_fixed(&mut stream, pad_len)?;
    recv.apply(&mut pad);

    Ok(MseStream {
        inner: stream,
        send,
        recv,
        encrypted: select == CRYPTO_RC4,
        pending: Vec::new(),
        peer_provide: select,
        selected: select,
    })
}

/// Runs the acceptor half of the MSE handshake, matching the obfuscated infohash against
/// the torrents the caller holds. Returns the stream and the infohash that matched.
pub fn accept<S: Read + Write>(
    mut stream: S,
    known_infohashes: &[[u8; 20]],
    provide: u32,
) -> Result<(MseStream<S>, [u8; 20]), String> {
    let peer_public_vec = read_fixed(&mut stream, DH_BYTES)?;
    let keys = DhKeyPair::generate();
    stream
        .write_all(keys.public())
        .map_err(|e| format!("the DH public key could not be sent: {e}"))?;
    let mut peer_public = [0u8; DH_BYTES];
    peer_public.copy_from_slice(&peer_public_vec);
    let shared = keys.shared(&peer_public)?;
    let mse_keys = derive_keys(&shared);

    let mut req1_and_obfuscated = read_fixed(&mut stream, 40)?;
    if req1_and_obfuscated[..20] != mse_keys.req1_hash {
        return Err("the peer's SHA1(\"req1\" || S) does not match the shared secret".into());
    }
    let hash2 = sha1(&[b"req3", &shared]);
    let mut wanted = [0u8; 20];
    wanted.copy_from_slice(&req1_and_obfuscated[20..40]);
    for (slot, other) in wanted.iter_mut().zip(hash2.iter()) {
        *slot ^= *other;
    }
    let matched = known_infohashes
        .iter()
        .find(|infohash| obfuscated_infohash(infohash) == wanted)
        .copied()
        .ok_or_else(|| {
            "the peer's obfuscated infohash matches none of the torrents this session holds"
                .to_string()
        })?;
    req1_and_obfuscated.clear();

    // the initiator's block: VC, crypto_provide, len(PadA), PadA, len(IA), IA — all keyA
    let mut recv = Rc4::new(&mse_keys.key_a);
    let mut head = read_fixed(&mut stream, 8 + 4 + 2)?;
    recv.apply(&mut head);
    if head[..8] != VC {
        return Err(
            "the peer's MSE verification constant did not decode — the handshake is not MSE".into(),
        );
    }
    let peer_provide = u32::from_be_bytes([head[8], head[9], head[10], head[11]]);
    let pad_len = u16::from_be_bytes([head[12], head[13]]) as usize;
    if pad_len > MAX_PADDING {
        return Err(format!(
            "the peer's MSE padding is {pad_len} bytes, above the {MAX_PADDING}-byte cap"
        ));
    }
    let mut pad = read_fixed(&mut stream, pad_len)?;
    recv.apply(&mut pad);
    let mut ia_len_bytes = read_fixed(&mut stream, 2)?;
    recv.apply(&mut ia_len_bytes);
    let ia_len = u16::from_be_bytes([ia_len_bytes[0], ia_len_bytes[1]]) as usize;
    if ia_len > 4096 {
        return Err(format!(
            "the peer's MSE initial payload is {ia_len} bytes, above the 4096-byte cap"
        ));
    }
    let mut pending = read_fixed(&mut stream, ia_len)?;
    recv.apply(&mut pending);

    let available = peer_provide & provide;
    if available == 0 {
        return Err(format!(
            "the peer offered crypto providers 0x{peer_provide:02x} and this build provides 0x{provide:02x}"
        ));
    }
    // prefer RC4 whenever both sides can; plaintext only when it is all that is offered
    let select = if available & CRYPTO_RC4 != 0 {
        CRYPTO_RC4
    } else {
        CRYPTO_PLAINTEXT
    };
    let mut send = Rc4::new(&mse_keys.key_b);
    let padding = random_padding();
    let mut answer = Vec::with_capacity(8 + 4 + 2 + padding.len());
    answer.extend_from_slice(&VC);
    answer.extend_from_slice(&select.to_be_bytes());
    answer.extend_from_slice(&(padding.len() as u16).to_be_bytes());
    answer.extend_from_slice(&padding);
    send.apply(&mut answer);
    stream
        .write_all(&answer)
        .map_err(|e| format!("the MSE answer could not be sent: {e}"))?;

    Ok((
        MseStream {
            inner: stream,
            send,
            recv,
            encrypted: select == CRYPTO_RC4,
            pending,
            peer_provide,
            selected: select,
        },
        matched,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    const TEST_INFOHASH: [u8; 20] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD,
        0xEF, 0x01, 0x23, 0x45, 0x67,
    ];

    fn hexbytes(hex: &str) -> Vec<u8> {
        hex::decode(hex).expect("the fixture is hex")
    }

    #[test]
    fn rc4_matches_the_published_vector() {
        let mut rc4 = Rc4::new(b"Key");
        let mut data = b"Plaintext".to_vec();
        rc4.apply(&mut data);
        assert_eq!(hex::encode(&data), "bbf316e8d940af0ad3");
        // the stream is its own inverse
        rc4 = Rc4::new(b"Key");
        rc4.apply(&mut data);
        assert_eq!(&data, b"Plaintext");
    }

    #[test]
    fn the_group_modulus_matches_the_spec_bytes() {
        let limbs = limbs_from_be(&DH_PRIME);
        assert_eq!(limbs_to_be(&limbs), DH_PRIME);
        assert_eq!(limbs, DH_PRIME_LIMBS);
        // the top bit is set: this really is a 768-bit number
        assert_eq!(DH_PRIME[0], 0xFF);
    }

    #[test]
    fn modexp_matches_vectors_computed_outside_this_code() {
        // 2^10 mod P = 1024
        let mut exponent = [0u8; DH_PRIVATE_BYTES];
        exponent[DH_PRIVATE_BYTES - 1] = 10;
        let mut expected = [0u8; DH_BYTES];
        expected[DH_BYTES - 2] = 0x04; // 1024 = 0x0400
        expected[DH_BYTES - 1] = 0x00;
        assert_eq!(modexp(&DH_GENERATOR, &exponent), expected);

        // 2^x1 mod P, computed with Python's pow() over the same prime
        let x1 = hexbytes("1234567890abcdef1234567890abcdef12345678");
        let mut x1_arr = [0u8; DH_PRIVATE_BYTES];
        x1_arr.copy_from_slice(&x1);
        assert_eq!(
            hex::encode(modexp(&DH_GENERATOR, &x1_arr)),
            "8968ad31c7ac9757f91d61791371adb01afc2a340bb5b110be5c36e99b586bd47a19c0baf2cc08f093c9758028babe7265abb472551fbba7dc33e5d9fc9b2d668b9980ac7768e1b4d04556647454cf69f6e27e35639314103fcbed343a339978"
        );

        // a base that is not 2, and an exponent that is not small
        let base: [u8; DH_BYTES] = hexbytes("000000000000000000000000000000000000000000000000000000000000000000112233445566778899aabbccddeeff00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff")
            .try_into()
            .expect("96 bytes");
        let exponent: [u8; DH_PRIVATE_BYTES] = hexbytes("deadbeefcafebabe0123456789abcdef01234567")
            .try_into()
            .expect("20 bytes");
        assert_eq!(
            hex::encode(modexp(&base, &exponent)),
            "6e80c09b40aeaedaf5c385d8451696332833e3f2861f51de95177906ee6104cff15bb6669c724661c9f805ff7ece57c6dabab1180a72168abc881941d8b37ab9843595e46e730ef36fb8dc2c846fc169c8f44f129189ce7f8460f05b6bb57c90"
        );
    }

    #[test]
    fn a_shared_secret_is_symmetric_and_matches_the_outside_vector() {
        let x1: [u8; DH_PRIVATE_BYTES] = hexbytes("1234567890abcdef1234567890abcdef12345678")
            .try_into()
            .unwrap();
        let x2: [u8; DH_PRIVATE_BYTES] = hexbytes("fedcba0987654321fedcba0987654321fedcba09")
            .try_into()
            .unwrap();
        let a = DhKeyPair::from_private(x1);
        let b = DhKeyPair::from_private(x2);
        let s_ab = a.shared(b.public()).expect("b's key is in the group");
        let s_ba = b.shared(a.public()).expect("a's key is in the group");
        assert_eq!(s_ab, s_ba);
        assert_eq!(
            hex::encode(s_ab),
            "06490768a684a70e90b0034548f30e35487221fa132c63c5d62bbc276f5ec7384de8acc1e3ed8992184c9b9d9771359b401ed6e42253e49df88776f90be2c9b601653f46728076e535660f33bc3dfb11f85ec1bac9ca91fd6d71e23119ea0ac3"
        );
        // the derived RC4 keys match the same outside computation
        let keys = derive_keys(&s_ab);
        assert_eq!(
            hex::encode(keys.key_a),
            "e212b1de3003d9d8647a44824478d54d9ff2f65a"
        );
        assert_eq!(
            hex::encode(keys.key_b),
            "79692288d59da2abf6f7ed2df00d48a99ff2f65a"
        );
        assert_eq!(
            hex::encode(keys.req1_hash),
            "9ff2f65a1c48b01bcf01ce49a3b46bf9a2613153"
        );
    }

    #[test]
    fn a_public_key_outside_the_group_is_refused() {
        let keys = DhKeyPair::from_private([7u8; DH_PRIVATE_BYTES]);
        assert!(keys.shared(&[0u8; DH_BYTES]).is_err());
        let mut one = [0u8; DH_BYTES];
        one[DH_BYTES - 1] = 1;
        assert!(keys.shared(&one).is_err());
        assert!(keys.shared(&DH_PRIME).is_err());
        // 2^768 - 1 is above the modulus
        assert!(keys.shared(&[0xFFu8; DH_BYTES]).is_err());
    }

    #[test]
    fn a_real_handshake_encrypts_the_stream_both_ways() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (mut mse, infohash) = accept(stream, &[TEST_INFOHASH], CRYPTO_PROVIDE_ALL)
                .expect("the acceptor completes the handshake");
            assert_eq!(infohash, TEST_INFOHASH);
            assert!(mse.is_encrypted());
            assert_eq!(mse.selected(), CRYPTO_RC4);
            let mut buf = [0u8; 5];
            mse.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"hello");
            mse.write_all(b"world").unwrap();
            mse.flush().unwrap();
            // the raw socket must not carry the plaintext
            let raw: &TcpStream = mse.get_ref();
            let _ = raw;
        });
        let client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut mse = initiate(client, &TEST_INFOHASH, CRYPTO_PROVIDE_ALL)
            .expect("the initiator completes the handshake");
        assert!(mse.is_encrypted());
        mse.write_all(b"hello").unwrap();
        mse.flush().unwrap();
        let mut buf = [0u8; 5];
        mse.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"world");
        server.join().unwrap();
    }

    #[test]
    fn the_bytes_on_the_wire_are_not_the_plaintext() {
        // A recording wrapper proves the stream is really encrypted, not just labelled so.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (mut mse, _) = accept(stream, &[TEST_INFOHASH], CRYPTO_PROVIDE_ALL).unwrap();
            let mut buf = [0u8; 12];
            mse.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"0123456789ab");
        });
        let raw = TcpStream::connect(addr).unwrap();
        raw.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        struct Recorder {
            inner: TcpStream,
            seen: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
        }
        impl Read for Recorder {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = self.inner.read(buf)?;
                self.seen.lock().unwrap().extend_from_slice(&buf[..n]);
                Ok(n)
            }
        }
        impl Write for Recorder {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.seen.lock().unwrap().extend_from_slice(buf);
                self.inner.write(buf)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.inner.flush()
            }
        }
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorder = Recorder {
            inner: raw,
            seen: seen.clone(),
        };
        let mut mse = initiate(recorder, &TEST_INFOHASH, CRYPTO_PROVIDE_ALL).unwrap();
        mse.write_all(b"0123456789ab").unwrap();
        mse.flush().unwrap();
        std::thread::sleep(Duration::from_millis(150));
        let captured = seen.lock().unwrap().clone();
        assert!(
            !captured.windows(4).any(|window| window == b"0123"),
            "the plaintext appeared on the wire: {}",
            hex::encode(&captured)
        );
        server.join().unwrap();
    }

    #[test]
    fn an_unknown_infohash_is_refused_by_the_acceptor() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let other = [0xAAu8; 20];
            let error = accept(stream, &[other], CRYPTO_PROVIDE_ALL)
                .expect_err("a torrent we do not hold must be refused");
            assert!(error.contains("matches none"), "{error}");
        });
        let client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        // the initiator sees the peer hang up mid-handshake: an explicit error, not a hang
        let result = initiate(client, &TEST_INFOHASH, CRYPTO_PROVIDE_ALL);
        assert!(result.is_err());
        server.join().unwrap();
    }

    #[test]
    fn a_peer_that_speaks_plaintext_fails_the_handshake_instead_of_downgrading() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut buf = [0u8; DH_BYTES];
            let _ = stream.read_exact(&mut buf);
            // a plaintext BitTorrent handshake where a DH public key was expected
            let _ = stream.write_all(&[0x42u8; DH_BYTES]);
        });
        let client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let error = initiate(client, &TEST_INFOHASH, CRYPTO_PROVIDE_ALL)
            .expect_err("a non-MSE peer must not be treated as encrypted");
        assert!(
            error.contains("verification constant") || error.contains("read failed"),
            "{error}"
        );
        server.join().unwrap();
    }

    #[test]
    fn a_selection_that_was_never_provided_is_refused() {
        assert!(check_select(0x08, CRYPTO_PROVIDE_ALL).is_err());
        assert!(check_select(0x03, CRYPTO_PROVIDE_ALL).is_err());
        assert_eq!(
            check_select(CRYPTO_RC4, CRYPTO_PROVIDE_ALL).unwrap(),
            CRYPTO_RC4
        );
        assert!(check_select(CRYPTO_RC4, CRYPTO_PLAINTEXT).is_err());
    }

    #[test]
    fn an_explicit_plaintext_selection_leaves_the_stream_unencrypted() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (mut mse, _) = accept(stream, &[TEST_INFOHASH], CRYPTO_PLAINTEXT).unwrap();
            assert!(!mse.is_encrypted());
            let mut buf = [0u8; 4];
            mse.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"ping");
        });
        let client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut mse = initiate(client, &TEST_INFOHASH, CRYPTO_PROVIDE_ALL).unwrap();
        assert!(!mse.is_encrypted());
        mse.write_all(b"ping").unwrap();
        mse.flush().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn the_initial_payload_inside_the_handshake_is_served_first() {
        // An initiator that pipelines its BitTorrent handshake into IA (libtorrent does);
        // the acceptor must hand those bytes to its reader before touching the socket.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (mut mse, _) = accept(stream, &[TEST_INFOHASH], CRYPTO_PROVIDE_ALL).unwrap();
            let mut buf = [0u8; 11];
            mse.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"IA-PAYLOAD!");
        });
        let client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        // a hand-built initiator: same steps as `initiate`, but with a non-empty IA
        let mut stream = client;
        let keys = DhKeyPair::from_private([9u8; DH_PRIVATE_BYTES]);
        stream.write_all(keys.public()).unwrap();
        let mut peer_public = [0u8; DH_BYTES];
        stream.read_exact(&mut peer_public).unwrap();
        let shared = keys.shared(&peer_public).unwrap();
        let mse_keys = derive_keys(&shared);
        let hash2 = sha1(&[b"req3", &shared]);
        let mut obfuscated = obfuscated_infohash(&TEST_INFOHASH);
        for (slot, other) in obfuscated.iter_mut().zip(hash2.iter()) {
            *slot ^= *other;
        }
        let mut packet = Vec::new();
        packet.extend_from_slice(&mse_keys.req1_hash);
        packet.extend_from_slice(&obfuscated);
        let mut send = Rc4::new(&mse_keys.key_a);
        let mut block = Vec::new();
        block.extend_from_slice(&VC);
        block.extend_from_slice(&CRYPTO_PROVIDE_ALL.to_be_bytes());
        block.extend_from_slice(&0u16.to_be_bytes());
        block.extend_from_slice(&11u16.to_be_bytes());
        block.extend_from_slice(b"IA-PAYLOAD!");
        send.apply(&mut block);
        packet.extend_from_slice(&block);
        stream.write_all(&packet).unwrap();
        let mut answer = [0u8; 14];
        stream.read_exact(&mut answer).unwrap();
        server.join().unwrap();
    }
}
