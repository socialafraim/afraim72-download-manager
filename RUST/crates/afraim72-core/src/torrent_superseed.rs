//! BEP 16 super-seeding: one piece on the table per peer at a time.
//!
//! A normal seeder answers any request for any piece, so a peer that connects, takes one
//! piece and re-announces itself as a seed can serve a swarm while holding a single piece.
//! BEP 16 removes that: the seeder advertises nothing, hands out exactly one piece, and only
//! moves on once that piece has been delivered in full. A peer that asks for a piece that was
//! not offered is choked instead of served.
//!
//! Two decisions here are ours rather than BEP 16's wording:
//!
//! * The offer advances when the offered piece has been served **in full**, not when the peer
//!   announces it has the piece. Clients that never send HAVE exist — our own leecher is one
//!   of them — and a seeder that waits for a message the peer never sends stalls the swarm.
//!   The property BEP 16 exists for is kept: no peer ever holds more than one piece it could
//!   re-share, so re-announcing cannot outrun real transfer.
//! * "Which piece next" is decided by a ledger shared by every peer of the run, so the
//!   scarcest piece in the swarm goes out first. Choosing per peer would hand piece 0 to
//!   every peer that connects, which is the duplication super-seeding is meant to remove.
//!
//! The state machine is pure: it takes what the peer said and returns what the seeder should
//! do. The socket work stays in `torrent_manager::serve_seed_stream`.

use std::sync::{Arc, Mutex};

/// What the seeder should do with one request from a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The requested piece is the one currently on the table for this peer.
    Serve,
    /// The peer asked for something that was not offered: BEP 16 says choke it.
    Refuse,
}

/// How many times each piece has left this machine, shared by every peer of one seed run.
#[derive(Debug)]
pub struct CopyLedger {
    copies: Mutex<Vec<u32>>,
}

impl CopyLedger {
    /// A ledger for a torrent with `pieces` pieces, every piece starting at zero copies.
    pub fn new(pieces: usize) -> Arc<CopyLedger> {
        Arc::new(CopyLedger {
            copies: Mutex::new(vec![0; pieces]),
        })
    }

    /// Records that `index` was handed to a peer in full.
    pub fn record(&self, index: u32) {
        if let Ok(mut copies) = self.copies.lock() {
            if let Some(slot) = copies.get_mut(index as usize) {
                *slot = slot.saturating_add(1);
            }
        }
    }

    /// How many times `index` has been handed out so far.
    pub fn count(&self, index: u32) -> u32 {
        self.copies
            .lock()
            .ok()
            .and_then(|c| c.get(index as usize).copied())
            .unwrap_or(0)
    }

    /// A copy of the whole ledger, for reports and tests.
    pub fn snapshot(&self) -> Vec<u32> {
        self.copies
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|_| Vec::new())
    }
}

/// One peer's super-seeding state: what it has told us it holds, what we have handed it, and
/// the single piece currently on the table.
#[derive(Debug)]
pub struct SuperSeeder {
    pieces: usize,
    piece_len: usize,
    total_size: usize,
    ledger: Arc<CopyLedger>,
    peer_has: Vec<bool>,
    handed: Vec<bool>,
    offered: Option<u32>,
    /// Byte-level coverage of the offered piece: a client may ask for blocks in any order,
    /// and a request that repeats bytes already sent must not finish the piece early.
    covered: Vec<bool>,
    offers: u64,
    refusals: u64,
}

impl SuperSeeder {
    /// `piece_len` is the torrent's nominal piece length; the last piece is measured by
    /// `total_size` instead, exactly as the file layout is.
    pub fn new(
        pieces: usize,
        piece_len: usize,
        total_size: usize,
        ledger: Arc<CopyLedger>,
    ) -> SuperSeeder {
        SuperSeeder {
            pieces,
            piece_len,
            total_size,
            ledger,
            peer_has: vec![false; pieces],
            handed: vec![false; pieces],
            offered: None,
            covered: Vec::new(),
            offers: 0,
            refusals: 0,
        }
    }

    /// The real length of one piece: the last one is whatever is left of the torrent.
    pub fn len_of(&self, index: u32) -> usize {
        let start = index as usize * self.piece_len;
        if start >= self.total_size {
            return 0;
        }
        (self.total_size - start).min(self.piece_len)
    }

    /// The peer's BEP 3 bitfield: pieces it already holds are never offered to it.
    pub fn on_peer_bitfield(&mut self, bits: &[u8]) {
        for index in 0..self.pieces {
            let byte = match bits.get(index / 8) {
                Some(b) => *b,
                None => break,
            };
            if byte & (1 << (7 - (index % 8))) != 0 {
                self.peer_has[index] = true;
            }
        }
    }

    /// The peer's HAVE: it now holds `index`, so that piece is not offered again.
    pub fn on_peer_have(&mut self, index: u32) {
        if let Some(slot) = self.peer_has.get_mut(index as usize) {
            *slot = true;
        }
    }

    /// Whether the peer told us it holds `index`.
    pub fn peer_has(&self, index: u32) -> bool {
        self.peer_has.get(index as usize).copied().unwrap_or(false)
    }

    /// The piece currently on the table, if any.
    pub fn offered(&self) -> Option<u32> {
        self.offered
    }

    /// Puts the next piece on the table: the one with the fewest copies out there that this
    /// peer does not hold and was not handed already. Returns `None` when there is nothing
    /// left to give this peer, or when a piece is already on the table.
    pub fn next_offer(&mut self) -> Option<u32> {
        if self.offered.is_some() {
            return None;
        }
        let mut best: Option<(u32, u32)> = None;
        for index in 0..self.pieces {
            if self.peer_has[index] || self.handed[index] {
                continue;
            }
            let copies = self.ledger.count(index as u32);
            let better = match best {
                None => true,
                Some((_, best_copies)) => copies < best_copies,
            };
            if better {
                best = Some((index as u32, copies));
            }
        }
        let (index, _) = best?;
        self.offered = Some(index);
        self.covered = vec![false; self.len_of(index)];
        self.offers = self.offers.saturating_add(1);
        Some(index)
    }

    /// One request from the peer. Only the offered piece may be served; anything else is a
    /// refusal, which the caller answers with a choke.
    pub fn on_request(&mut self, index: u32) -> Verdict {
        if self.offered == Some(index) {
            return Verdict::Serve;
        }
        self.refusals = self.refusals.saturating_add(1);
        Verdict::Refuse
    }

    /// Bytes of the offered piece went out. Returns true when the piece is now complete,
    /// which is when the caller may put the next piece on the table.
    pub fn on_served(&mut self, index: u32, begin: usize, length: usize) -> bool {
        if self.offered != Some(index) {
            return false;
        }
        let end = begin.saturating_add(length).min(self.covered.len());
        for slot in self.covered.iter_mut().take(end).skip(begin) {
            *slot = true;
        }
        if self.covered.iter().all(|c| *c) {
            self.handed[index as usize] = true;
            self.ledger.record(index);
            self.offered = None;
            self.covered.clear();
            return true;
        }
        false
    }

    /// How many pieces this peer was offered.
    pub fn offers(&self) -> u64 {
        self.offers
    }

    /// How many requests this peer made for a piece that was not on the table.
    pub fn refusals(&self) -> u64 {
        self.refusals
    }

    /// Which pieces this peer has been handed in full.
    pub fn handed(&self) -> &[bool] {
        &self.handed
    }

    /// The ledger this seeder chooses from.
    pub fn ledger(&self) -> &Arc<CopyLedger> {
        &self.ledger
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4 pieces of 16 bytes, 64 bytes total: every piece the same size.
    fn even() -> SuperSeeder {
        SuperSeeder::new(4, 16, 64, CopyLedger::new(4))
    }

    /// 3 pieces of 4 bytes, 10 bytes total: the last piece is 2 bytes.
    fn ragged() -> SuperSeeder {
        SuperSeeder::new(3, 4, 10, CopyLedger::new(3))
    }

    #[test]
    fn the_first_offer_names_one_piece_and_hands_nothing_else_out() {
        let mut s = even();
        assert_eq!(
            s.offered(),
            None,
            "nothing is on the table before the first offer"
        );
        assert_eq!(s.next_offer(), Some(0));
        assert_eq!(s.offered(), Some(0));
        assert_eq!(s.offers(), 1);
        assert_eq!(
            s.next_offer(),
            None,
            "a second offer while one is on the table would hand out two pieces"
        );
        assert_eq!(s.offers(), 1, "the refused second offer is not an offer");
    }

    #[test]
    fn a_peer_that_already_holds_a_piece_is_never_offered_it() {
        let mut s = even();
        // bitfield with pieces 0 and 2 set: 0b1010_0000
        s.on_peer_bitfield(&[0b1010_0000]);
        assert!(s.peer_has(0) && !s.peer_has(1) && s.peer_has(2));
        assert_eq!(
            s.next_offer(),
            Some(1),
            "piece 0 is not ours to give this peer"
        );
        let mut s = even();
        s.on_peer_have(0);
        s.on_peer_have(1);
        assert_eq!(
            s.next_offer(),
            Some(2),
            "HAVE marks a piece as the peer's own"
        );
    }

    #[test]
    fn a_request_for_a_piece_that_was_not_offered_is_refused_and_counted() {
        let mut s = even();
        assert_eq!(s.next_offer(), Some(0));
        assert_eq!(s.on_request(0), Verdict::Serve);
        assert_eq!(s.on_request(3), Verdict::Refuse);
        assert_eq!(s.refusals(), 1);
        assert_eq!(s.on_request(3), Verdict::Refuse);
        assert_eq!(s.refusals(), 2);
        assert_eq!(s.offered(), Some(0), "a refusal does not move the offer");
    }

    #[test]
    fn the_offer_advances_only_when_the_piece_is_complete() {
        let mut s = even();
        s.next_offer();
        assert!(!s.on_served(0, 0, 8), "half a piece is not a piece");
        assert_eq!(s.offered(), Some(0));
        assert!(!s.handed()[0]);
        assert!(s.on_served(0, 8, 8), "the second half completes it");
        assert_eq!(s.offered(), None);
        assert!(s.handed()[0]);
        assert_eq!(s.ledger().count(0), 1);
        assert_eq!(s.next_offer(), Some(1));
    }

    #[test]
    fn a_repeated_block_does_not_complete_the_piece_early() {
        let mut s = even();
        s.next_offer();
        for _ in 0..4 {
            assert!(
                !s.on_served(0, 0, 8),
                "the same eight bytes four times is still eight bytes"
            );
        }
        assert!(s.on_served(0, 8, 8));
    }

    #[test]
    fn blocks_may_arrive_out_of_order() {
        let mut s = even();
        s.next_offer();
        assert!(!s.on_served(0, 12, 4));
        assert!(!s.on_served(0, 0, 4));
        assert!(!s.on_served(0, 8, 4));
        assert!(
            s.on_served(0, 4, 4),
            "every byte covered, in whatever order"
        );
    }

    #[test]
    fn the_last_piece_is_measured_by_what_is_left_of_the_torrent() {
        let mut s = ragged();
        assert_eq!(s.len_of(0), 4);
        assert_eq!(s.len_of(2), 2, "10 bytes over 4-byte pieces leaves 2");
        assert_eq!(s.next_offer(), Some(0));
        assert!(s.on_served(0, 0, 4));
        assert_eq!(s.next_offer(), Some(1));
        assert!(s.on_served(1, 0, 4));
        assert_eq!(s.next_offer(), Some(2));
        assert!(
            !s.on_served(2, 0, 1),
            "one byte of a two-byte piece is not the piece"
        );
        assert!(s.on_served(2, 1, 1));
        assert_eq!(s.next_offer(), None, "nothing left to give");
    }

    #[test]
    fn the_scarcest_piece_goes_first_across_peers_of_one_run() {
        let ledger = CopyLedger::new(4);
        let mut a = SuperSeeder::new(4, 16, 64, Arc::clone(&ledger));
        let mut b = SuperSeeder::new(4, 16, 64, Arc::clone(&ledger));
        assert_eq!(a.next_offer(), Some(0));
        assert!(a.on_served(0, 0, 16));
        assert_eq!(ledger.snapshot(), vec![1, 0, 0, 0]);
        assert_eq!(
            b.next_offer(),
            Some(1),
            "the second peer must not be given the piece the first one already took"
        );
        // and the first peer's next piece is still the scarcest one
        assert_eq!(a.next_offer(), Some(1));
        assert!(a.on_served(1, 0, 16));
        assert_eq!(
            b.next_offer(),
            None,
            "piece 1 is on the table for b, so a is not offered a second one"
        );
        assert_eq!(ledger.snapshot(), vec![1, 1, 0, 0]);
    }

    #[test]
    fn a_piece_handed_out_once_is_never_handed_out_again_to_the_same_peer() {
        let mut s = even();
        s.next_offer();
        assert!(s.on_served(0, 0, 16));
        s.next_offer();
        assert!(s.on_served(1, 0, 16));
        s.next_offer();
        assert!(s.on_served(2, 0, 16));
        assert_eq!(s.next_offer(), Some(3));
        assert!(s.on_served(3, 0, 16));
        assert_eq!(s.next_offer(), None);
        assert_eq!(s.handed(), &[true, true, true, true]);
        assert_eq!(s.ledger().snapshot(), vec![1, 1, 1, 1]);
    }

    #[test]
    fn serving_a_piece_that_is_not_on_the_table_completes_nothing() {
        let mut s = even();
        s.next_offer();
        assert!(
            !s.on_served(2, 0, 16),
            "only the offered piece can complete"
        );
        assert_eq!(s.offered(), Some(0));
        assert!(!s.handed()[2]);
        assert_eq!(s.ledger().count(2), 0);
    }
}
