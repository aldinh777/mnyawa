use super::{BAD, Hash, Result};
use monero_epee::{Epee, EpeeEntry, EpeeError};
use monero_wallet::{
    block::Block,
    interface::ScannableBlock,
    transaction::{Pruned, Transaction},
};
pub(super) const GENESIS: &str = "418015bb9ae982a1975da7d79277c2705727a56894ba0fb246adaabb1f4632e3";
pub(super) const MAX_BATCH: u64 = 1_000;
pub(super) fn mainnet_tip(bytes: &[u8]) -> Result<(u64, Hash)> {
    let info: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| BAD)?;
    if info["status"] != "OK" || info["mainnet"] != true || info["synchronized"] != true {
        return Err("Cake Wallet node is not synced to Monero mainnet.");
    }
    let height = info["height"]
        .as_u64()
        .filter(|n| (1..=500_000_000).contains(n))
        .ok_or(BAD)?;
    let mut tip = [0; 32];
    hex::decode_to_slice(info["top_block_hash"].as_str().ok_or(BAD)?, &mut tip).map_err(|_| BAD)?;
    Ok((height, tip))
}
pub(super) fn request(start: u64, count: u64) -> Vec<u8> {
    let mut bytes = monero_epee::HEADER.to_vec();
    // Four fields. Epee packs short lengths in the high six bits.
    bytes.extend([monero_epee::VERSION, 4 << 2]);
    bytes.extend(b"\x09block_ids\x0a\x80");
    bytes.extend(hex::decode(GENESIS).expect("mainnet genesis"));
    bytes.extend(b"\x0cstart_height\x05");
    bytes.extend(start.to_le_bytes());
    // Cake returns zero prunable hashes. Request full transactions to verify every hash.
    bytes.extend(b"\x05prune\x0b");
    bytes.push(0);
    bytes.extend(b"\x0fmax_block_count\x05");
    bytes.extend(count.to_le_bytes());
    bytes
}

type Entry<'a, 'b> = EpeeEntry<'a, 'b, &'a [u8]>;
type Decode<T> = std::result::Result<T, EpeeError>;
const INVALID: EpeeError = EpeeError::TypeError;

pub(super) fn parse(bytes: &[u8], start: u64) -> Decode<(u64, Vec<ScannableBlock>)> {
    let mut decoder = Epee::new(bytes)?;
    let mut fields = decoder.entry()?.fields()?;
    let mut tip: Option<Hash> = None;
    let (mut height, mut first, mut ok, mut blocks) = (None, None, false, None);
    while let Some(field) = fields.next() {
        let (name, value) = field?;
        match name.consume() {
            b"status" if !ok => {
                if value.to_str()?.consume() != b"OK" {
                    return Err(INVALID);
                }
                ok = true
            }
            b"top_block_hash" => {
                if tip.is_some() {
                    return Err(INVALID);
                }
                tip = Some(
                    value
                        .to_fixed_len_str(32)?
                        .consume()
                        .try_into()
                        .map_err(|_| INVALID)?,
                );
            }
            b"current_height" if height.is_none() => height = Some(value.to_u64()?),
            b"start_height" if first.is_none() => first = Some(value.to_u64()?),
            b"blocks" if blocks.is_none() => {
                let mut result = vec![];
                let mut entries = value.iterate()?;
                while let Some(entry) = entries.next() {
                    if result.len() as u64 >= MAX_BATCH {
                        return Err(INVALID);
                    }
                    let block = decode_block(entry?)?;
                    let number = start.checked_add(result.len() as u64).ok_or(INVALID)?;
                    if block.block.number() as u64 != number
                        || (number == 0 && hex::encode(block.block.hash()) != GENESIS)
                    {
                        return Err(INVALID);
                    }
                    result.push(block);
                }
                blocks = Some(result);
            }
            b"status" | b"current_height" | b"start_height" | b"blocks" => return Err(INVALID),
            _ => {}
        }
    }
    if !ok || first != Some(start) {
        return Err(INVALID);
    }
    let height = height.ok_or(INVALID)?;
    let blocks = blocks.ok_or(INVALID)?;
    if let Some(last) = blocks.last()
        && last.block.number() as u64 + 1 == height
        && tip.is_some_and(|hash| hash != last.block.hash())
    {
        return Err(INVALID);
    }
    Ok((height, blocks))
}

fn decode_block(entry: Entry<'_, '_>) -> Decode<ScannableBlock> {
    let mut fields = entry.fields()?;
    let mut block = None;
    let mut txs = None;
    while let Some(field) = fields.next() {
        let (name, value) = field?;
        match name.consume() {
            b"block" if block.is_none() => {
                let mut bytes = value.to_str()?.consume();
                block = Some(Block::read(&mut bytes).map_err(|_| INVALID)?);
                if !bytes.is_empty() {
                    return Err(INVALID);
                }
            }
            b"txs" if txs.is_none() => {
                let mut entries = value.iterate()?;
                let mut decoded = vec![];
                while let Some(tx) = entries.next() {
                    decoded.push(transaction(tx?)?)
                }
                txs = Some(decoded);
            }
            b"block" | b"txs" => return Err(INVALID),
            _ => {}
        }
    }
    let block = block.ok_or(INVALID)?;
    let txs = txs.unwrap_or_default();
    if !block
        .transactions
        .iter()
        .copied()
        .eq(txs.iter().map(|(hash, _)| *hash))
    {
        return Err(INVALID);
    }
    let transactions = txs.into_iter().map(|(_, tx)| tx).collect();
    // Balance-only scanning discards global output indices. Never use these for spending.
    Ok(ScannableBlock {
        block,
        transactions,
        output_index_for_first_ringct_output: Some(0),
    })
}

fn transaction(entry: Entry<'_, '_>) -> Decode<(Hash, Transaction<Pruned>)> {
    let mut bytes = entry.to_str()?.consume();
    // The scanner needs the RingCT base and the hash of the remaining proof bytes.
    // Hash that exact suffix without expanding every proof into curve points.
    if bytes.first() == Some(&2) {
        let tx = Transaction::<Pruned>::read(&mut bytes).map_err(|_| INVALID)?;
        if bytes.is_empty()
            || !matches!(
                tx,
                Transaction::V2 {
                    proofs: Some(_),
                    ..
                }
            )
        {
            return Err(INVALID);
        }
        let hash = tx
            .hash_with_prunable_hash(monero_wallet::primitives::keccak256(bytes))
            .ok_or(INVALID)?;
        return Ok((hash, tx));
    }
    let tx = Transaction::read(&mut bytes).map_err(|_| INVALID)?;
    if !bytes.is_empty() {
        return Err(INVALID);
    }
    Ok((tx.hash(), tx.into()))
}
