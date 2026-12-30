//! Fixed Cake endpoint. Epee wire fields follow monerod's COMMAND_RPC_GET_BLOCKS_FAST.
use super::{BAD, Hash, NODE, Result};
use monero_epee::{Epee, EpeeEntry, EpeeError};
use monero_wallet::{
    block::Block,
    interface::ScannableBlock,
    transaction::{Pruned, Transaction},
};
use reqwest::blocking::Client;
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const NETWORK: &str = "Cake Wallet node unavailable. Retry to resume.";
const GENESIS: &str = "418015bb9ae982a1975da7d79277c2705727a56894ba0fb246adaabb1f4632e3";
const LIMIT: u64 = 128 * 1024 * 1024;
pub(super) const TOO_LARGE: &str = "Monero response exceeds the size limit.";
const INITIAL_BATCH: u64 = 120;
const MAX_BATCH: u64 = 1_000;
const MIN_BATCH: u64 = 20;

struct BatchSize {
    blocks: u64,
    ceiling: u64,
}

impl BatchSize {
    fn new() -> Self {
        Self {
            blocks: INITIAL_BATCH,
            ceiling: MAX_BATCH,
        }
    }

    fn observe(&mut self, buffered: usize) {
        if buffered == 1 {
            self.blocks = (self.blocks / 2).max(MIN_BATCH);
        } else if buffered == super::QUEUE_SIZE {
            self.blocks = (self.blocks * 2).min(self.ceiling);
        }
    }
}
pub(super) type Batch = (u64, Vec<ScannableBlock>);

pub(super) struct Downloads {
    monitor: super::Monitor,
    height: u64,
    next: Option<u64>,
    size: BatchSize,
    cancel: Arc<AtomicBool>,
}
impl Downloads {
    pub(super) fn new(height: u64, monitor: super::Monitor, cancel: Arc<AtomicBool>) -> Self {
        Self {
            height,
            monitor,
            cancel,
            next: None,
            size: BatchSize::new(),
        }
    }

    pub(super) fn next(
        &mut self,
        start: u64,
        mut fetch: impl FnMut(u64, u64) -> Result<Batch>,
    ) -> Result<Batch> {
        if start >= self.height {
            return Err("Scan height exceeds the node tip. Check height or retry.");
        }
        if self.next.is_some_and(|next| next != start) {
            return Err(BAD);
        }
        let (batch, buffered) = loop {
            let count = self.size.blocks.min(self.height - start);
            let result = self.monitor.download(start, count, self.height, || {
                let (tip, blocks) = fetch(start, count)?;
                let len = blocks.len() as u64;
                if tip < self.height
                    || len == 0
                    || len > count
                    || start + len > tip
                    || blocks[0].block.number() as u64 != start
                {
                    return Err(BAD);
                }
                Ok((tip, blocks))
            });
            if !matches!(result, Err(TOO_LARGE))
                || count <= MIN_BATCH
                || self.cancel.load(Ordering::Acquire)
            {
                break result?;
            }
            // Retry in the same queue slot. Avoid repeating oversized requests on this stream.
            self.size.ceiling = (count / 2).max(MIN_BATCH);
            self.size.blocks = self.size.ceiling;
        };
        // The first download always has three idle slots.
        if self.next.is_some() {
            self.size.observe(buffered);
        }
        // Short responses advance only by the actual block count.
        self.next = Some(start + batch.1.len() as u64);
        self.height = batch.0;
        Ok(batch)
    }
}

#[derive(Clone)]
pub(super) struct Node {
    client: Client,
    pub(super) height: u64,
    pub(super) initial_tip: Hash,
}

fn mainnet_tip(bytes: &[u8]) -> Result<(u64, Hash)> {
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
fn node_info(client: &Client) -> Result<(u64, Hash)> {
    let info = client
        .post(format!("{NODE}/get_info"))
        .header("Content-Type", "application/json")
        .body("{}");
    mainnet_tip(&body(info, 65536, |_, _| {})?)
}
fn body(
    request: reqwest::blocking::RequestBuilder,
    limit: u64,
    progress: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>> {
    let response = request.send().map_err(crate::provider::transport_error)?;
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            429 => "Cake Wallet rate limit. Retry later.",
            500..=599 => "Cake Wallet server error. Retry later.",
            _ => "Cake Wallet rejected the request.",
        });
    }
    let total = response.content_length();
    read_body(response, limit, total, progress)
}

fn read_body(
    mut reader: impl Read,
    limit: u64,
    total: Option<u64>,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>> {
    if total.is_some_and(|n| n > limit) {
        return Err(TOO_LARGE);
    }
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    progress(0, total);
    loop {
        let n = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(NETWORK),
        };
        let received = bytes.len() as u64 + n as u64;
        if received > limit {
            return Err(TOO_LARGE);
        }
        if total.is_some_and(|size| received > size) {
            return Err(BAD);
        }
        bytes.extend_from_slice(&chunk[..n]);
        progress(received, total);
    }
    if total.is_some_and(|size| size != bytes.len() as u64) {
        return Err(NETWORK);
    }
    Ok(bytes)
}
impl Node {
    pub(super) fn new() -> Result<Self> {
        let client = Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|_| NETWORK)?;
        let (height, initial_tip) = node_info(&client)?;
        Ok(Self {
            client,
            height,
            initial_tip,
        })
    }
    pub(super) fn fetch(
        &mut self,
        start: u64,
        count: u64,
        monitor: &super::Monitor,
    ) -> Result<Batch> {
        let call = self
            .client
            .post(format!("{NODE}/getblocks.bin"))
            .header("Content-Type", "application/octet-stream")
            .body(request(start, count));
        let (height, blocks) = parse(
            &body(call, LIMIT, |received, total| {
                monitor.progress(start, received, total)
            })?,
            start,
        )
        .map_err(|_| BAD)?;
        if height < self.height || height > 500_000_000 {
            return Err(BAD);
        }
        // Cake may omit the binary tip hash. Verify the final block against get_info.
        if let Some(last) = blocks.last()
            && last.block.number() as u64 + 1 == height
        {
            let (latest, hash) = node_info(&self.client)?;
            if latest < height || (latest == height && last.block.hash() != hash) {
                return Err("Monero tip changed. Resume to recheck.");
            }
            self.height = latest;
        } else {
            self.height = height;
        }
        Ok((self.height, blocks))
    }
}

fn request(start: u64, count: u64) -> Vec<u8> {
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

#[test]
#[ignore = "contacts Cake Wallet using public block numbers only"]
fn live_monero_node() -> Result<()> {
    let mut node = Node::new()?;
    let tip = node.height - 1;
    println!("Cake Wallet mainnet tip #{tip}");
    for start in [tip.saturating_sub(2), 0, 1_600_000] {
        let (_, blocks) = node.fetch(start, MAX_BATCH, &super::Monitor::default())?;
        if blocks.is_empty() {
            return Err(BAD);
        }
        println!("Verified {} blocks from #{start}", blocks.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grows_to_node_limit_and_halves_to_minimum() {
        let mut size = BatchSize::new();
        assert_eq!(size.blocks, 120);
        for expected in [240, 480, 960, 1000, 1000] {
            size.observe(4);
            assert_eq!(size.blocks, expected);
        }
        for expected in [500, 250, 125, 62, 31, 20, 20] {
            size.observe(1);
            assert_eq!(size.blocks, expected);
        }
    }

    #[test]
    fn partial_queue_keeps_batch_size() {
        let mut size = BatchSize::new();
        for buffered in [2, 3, 2] {
            size.observe(buffered);
            assert_eq!(size.blocks, 120);
        }
    }

    #[test]
    fn batch_download_reports_partial_sizes_and_enforces_limits() {
        let data = vec![0; 20000];
        for total in [None, Some(20000)] {
            let mut updates = vec![];
            let result =
                read_body(data.as_slice(), 20000, total, |n, t| updates.push((n, t))).unwrap();
            assert_eq!(result.len(), 20000);
            assert_eq!(updates, [(0, total), (16384, total), (20000, total)]);
        }
        for total in [None, Some(20000)] {
            assert_eq!(
                read_body(data.as_slice(), 19999, total, |_, _| {}),
                Err(TOO_LARGE)
            );
        }
        assert_eq!(
            read_body(data.as_slice(), 20001, Some(20001), |_, _| {}),
            Err(NETWORK)
        );
    }

    #[test]
    fn oversized_batches_retry_in_place_and_stop_at_minimum() {
        let monitor = super::super::Monitor::default();
        let mut downloads = Downloads::new(1000, monitor.clone(), Arc::default());
        let mut attempts = [120, 60, 30, 20].into_iter();
        let result = downloads.next(0, move |start, count| {
            assert_eq!(start, 0);
            assert_eq!(Some(count), attempts.next());
            Err(TOO_LARGE)
        });
        assert!(matches!(result, Err(TOO_LARGE)));
        let activity = monitor.snapshot();
        assert_eq!(activity.batch_size, 20);
        assert_eq!(activity.downloads.iter().flatten().count(), 1);
    }

    #[test]
    fn requires_synced_mainnet() {
        for (mainnet, synchronized) in [(true, true), (true, false), (false, true)] {
            let info = serde_json::json!({"status":"OK","top_block_hash":GENESIS,"height":12,"mainnet":mainnet,"synchronized":synchronized});
            assert_eq!(
                mainnet_tip(info.to_string().as_bytes()).is_ok(),
                mainnet && synchronized
            );
        }
    }
    #[test]
    fn request_has_only_public_chain_fields() {
        let bytes = request(3_000_000, MAX_BATCH);
        let mut epee = Epee::new(bytes.as_slice()).unwrap();
        let mut fields = epee.entry().unwrap().fields().unwrap();
        let mut count = 0;
        while let Some(field) = fields.next() {
            let (name, value) = field.unwrap();
            match name.consume() {
                b"block_ids" => assert_eq!(hex::encode(value.to_str().unwrap().consume()), GENESIS),
                b"start_height" => assert_eq!(value.to_u64().unwrap(), 3_000_000),
                b"prune" => assert!(!value.to_bool().unwrap()),
                b"max_block_count" => assert_eq!(value.to_u64().unwrap(), MAX_BATCH),
                _ => panic!(),
            }
            count += 1;
        }
        assert_eq!(count, 4);
    }
    #[test]
    fn mainnet_genesis_and_truncated_responses() {
        // Public Monero mainnet genesis miner transaction and header.
        let mut block = vec![1, 0, 0];
        block.extend([0; 32]);
        block.extend(10_000u32.to_le_bytes());
        block.extend(hex::decode("013c01ff0001ffffffffffff03029b2e4c0281c0b02e7c53291a94d1d0cbff8883f8024f5142ee494ffbbd08807121017767aafcde9be00dcfd098715ebcf7f410daebc582fda69d24a28e9d0bc890d1").unwrap());
        block.push(0);
        let mut bytes = monero_epee::HEADER.to_vec();
        bytes.extend([1, 20]);
        bytes.extend(b"\x0etop_block_hash\x0a\x80");
        bytes.extend(hex::decode(GENESIS).unwrap());
        bytes.extend(b"\x06status\x0a\x08OK\x0ecurrent_height\x05");
        bytes.extend(1u64.to_le_bytes());
        bytes.extend(b"\x0cstart_height\x05");
        bytes.extend(0u64.to_le_bytes());
        bytes.extend(b"\x06blocks\x8c\x04\x04\x05block\x0a");
        bytes.extend(((block.len() as u16) * 4 + 1).to_le_bytes());
        bytes.extend(block);
        let (height, blocks) = parse(&bytes, 0).unwrap();
        assert_eq!((height, blocks.len()), (1, 1));
        assert!(parse(&bytes, 1).is_err());
        let mut without_tip = bytes.clone();
        without_tip.drain(10..59);
        without_tip[9] = 16;
        assert!(parse(&without_tip, 0).is_ok());
        let mut fork = bytes.clone();
        fork[27] ^= 1;
        assert!(parse(&fork, 0).is_err());
        for n in 0..bytes.len() {
            assert!(parse(&bytes[..n], 0).is_err())
        }
    }
}
