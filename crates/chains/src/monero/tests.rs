use super::*;
use monero_wallet::{
    block::{Block, BlockHeader},
    ed25519::{Commitment, CompressedPoint},
    ringct::{EncryptedAmount, PrunedRctProofs, RctBase, RctType},
    transaction::{Output, Pruned, Timelock, Transaction},
};
use sha3::{Digest, Keccak256};

fn keys() -> Keys {
    Keys::cake(&std::array::from_fn::<_, 16, _>(|i| i as u8)).unwrap()
}

#[test]
fn cake_primary_vector() {
    // Independently derived with Python cryptography, libsodium and OpenSSL Keccak.
    let address = keys().address();
    assert_eq!(
        address,
        "47Q531YDyPhLzMGmpwpEqqe2pU1LWG5Vs8kEMpS8Z1Zi5Nwi9vmKySKRQDPbKVwYsycXS9Egd9unaRkGEMbSesJeH5txUMM"
    );
    assert!(valid_primary(&address));
    assert!(!valid_primary(&address[1..]));
    assert!(Keys::cake(&[0; 15]).is_err());
}

// Construct a payment from the sender's side using only the public address.
fn payment(pair: &ViewPair, r: u64, value: u64) -> (TransactionPrefix, Scalar) {
    let r = Scalar::from(r);
    let mut extra = vec![1];
    extra.extend(EdwardsPoint::mul_base(&r).compress().to_bytes());
    let shared = (r * pair.view().into()).mul_by_cofactor().compress();
    let offset = MoneroScalar::hash([shared.as_bytes().as_slice(), &[0]].concat()).into();
    let key = (EdwardsPoint::mul_base(&offset) + pair.spend().into())
        .compress()
        .to_bytes()
        .into();
    (
        TransactionPrefix {
            additional_timelock: Timelock::None,
            inputs: vec![],
            outputs: vec![Output {
                key,
                amount: Some(value),
                view_tag: None,
            }],
            extra,
        },
        offset,
    )
}

fn block(
    number: usize,
    previous: Hash,
    mut prefix: TransactionPrefix,
    txs: Vec<Transaction<Pruned>>,
) -> ScannableBlock {
    prefix.inputs = vec![Input::Gen(number)];
    let header = BlockHeader {
        hardfork_version: 1,
        hardfork_signal: 1,
        timestamp: 1,
        previous,
        nonce: 0,
    };
    let miner = Transaction::V1 {
        prefix,
        signatures: vec![],
    };
    let block = Block::new(header, miner, vec![[5; 32]; txs.len()]).unwrap();
    ScannableBlock {
        block,
        transactions: txs,
        output_index_for_first_ringct_output: Some(0),
    }
}

#[test]
fn legacy_receipt_ringct_change_and_spent_key_reuse() {
    let k = keys();
    let mut scanner = Scanner::new(k.pair.clone());
    let mut state = State::new(10);
    let (receipt, offset) = payment(&k.pair, 5, 123);
    let image = k.image(receipt.outputs[0].key.decompress().unwrap(), offset);
    let first = block(10, [0; 32], receipt.clone(), vec![]);
    state.apply(&k, &mut scanner, first.clone()).unwrap();
    assert_eq!(state.balance(), Ok(123));
    let (mut change, shared) = payment(&k.pair, 8, 42);
    change.inputs.push(Input::ToKey {
        amount: Some(123),
        key_offsets: vec![1],
        key_image: image.into(),
    });
    change.outputs[0].amount = None;
    let mask = MoneroScalar::hash([b"commitment_mask".as_slice(), shared.as_bytes()].concat());
    let mut amount = 42u64.to_le_bytes();
    let stream = Keccak256::new()
        .chain_update(b"amount")
        .chain_update(shared.as_bytes())
        .finalize();
    for (byte, pad) in amount.iter_mut().zip(stream) {
        *byte ^= pad
    }
    let proofs = PrunedRctProofs {
        rct_type: RctType::ClsagBulletproofPlus,
        base: RctBase {
            fee: 1,
            pseudo_outs: vec![],
            encrypted_amounts: vec![EncryptedAmount::Compact { amount }],
            commitments: vec![Commitment::new(mask, 42).commit().compress()],
        },
    };
    let tx = Transaction::V2 {
        prefix: change,
        proofs: Some(proofs),
    };
    let mut next = block(11, state.previous().unwrap(), receipt, vec![tx]);
    let tx = &next.transactions[0];
    let suffix = [7; 32];
    next.block.transactions[0] = tx
        .hash_with_prunable_hash(monero_wallet::primitives::keccak256(suffix))
        .unwrap();
    let mut bytes = monero_epee::HEADER.to_vec();
    bytes.extend([1, 20]);
    bytes.extend(b"\x06status\x0a\x08OK\x0ecurrent_height\x05");
    bytes.extend(12u64.to_le_bytes());
    bytes.extend(b"\x0cstart_height\x05");
    bytes.extend(11u64.to_le_bytes());
    bytes.extend(b"\x0etop_block_hash\x0a\x80");
    bytes.extend(next.block.hash());
    bytes.extend(b"\x06blocks\x8c\x04\x0c\x05block\x0a");
    let blob = next.block.serialize();
    bytes.extend(((blob.len() as u16) * 4 + 1).to_le_bytes());
    bytes.extend(blob);
    bytes.extend(b"\x06pruned\x0b\x00\x03txs\x8a\x04");
    let mut blob = tx.serialize();
    blob.extend(suffix);
    bytes.extend(((blob.len() as u16) * 4 + 1).to_le_bytes());
    bytes.extend(blob);
    let (_, mut decoded) = node::parse(&bytes, 11).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    assert!(node::parse(&bytes, 11).is_err());
    state
        .apply(&k, &mut scanner, decoded.pop().unwrap())
        .unwrap();
    assert_eq!(state.balance(), Ok(42));
    state.spend(CompressedPoint::G.to_bytes());
    assert_eq!(state.balance(), Ok(42));
    assert_eq!(state.outputs.len(), 2);
    let mut concurrent = State::new(10);
    let monitor = Monitor::default();
    parallel(&k, vec![first, next], &monitor, |changes| {
        concurrent.merge(changes)?;
        Ok(true)
    })
    .unwrap();
    let activity = monitor.snapshot();
    assert_eq!(activity.workers.iter().map(|w| w.completed).sum::<u64>(), 2);
    assert_eq!(activity.scanning(), 0);
    assert!(serde_json::to_vec(&state).unwrap() == serde_json::to_vec(&concurrent).unwrap());
}

#[test]
fn cancellation_resume_and_reorg_replay() {
    use std::cell::Cell;
    let k = keys();
    let old = block(4, [0; 32], payment(&k.pair, 7, 11).0, vec![]);
    let cancel = Cell::new(false);
    let mut cache = vec![];
    let position = Cell::new(None);
    run(
        k,
        &Mutex::new(State::new(4)),
        (6, [0; 32], &Monitor::default()),
        || cancel.get(),
        |current, latest| position.set(Some((current, latest))),
        |state, p| {
            assert!(p.balance.is_none());
            assert_eq!(position.get(), Some((4, 5)));
            cache = serde_json::to_vec(state).unwrap();
            cancel.set(true);
            Ok(())
        },
        |height| {
            assert_eq!(height, 4);
            Ok((
                6,
                vec![
                    old.clone(),
                    block(5, old.block.hash(), payment(&keys().pair, 9, 2).0, vec![]),
                ],
            ))
        },
    )
    .unwrap();
    for reorg in [false, true] {
        let k = keys();
        let first = if reorg {
            block(4, [0; 32], payment(&k.pair, 8, 20).0, vec![])
        } else {
            old.clone()
        };
        let second = block(5, first.block.hash(), payment(&k.pair, 9, 2).0, vec![]);
        let mut requests = vec![];
        let mut total = None;
        run(
            k,
            &Mutex::new(serde_json::from_slice(&cache).unwrap()),
            (6, second.block.hash(), &Monitor::default()),
            || false,
            |current, latest| position.set(Some((current, latest))),
            |_, p| {
                total = p.balance;
                Ok(())
            },
            |height| {
                requests.push(height);
                if height == 5 {
                    Ok((6, vec![second.clone()]))
                } else {
                    Ok((6, vec![first.clone(), second.clone()]))
                }
            },
        )
        .unwrap();
        assert_eq!(position.get(), Some((5, 5)));
        assert_eq!(total, Some(if reorg { 22 } else { 13 }));
        assert_eq!(requests, if reorg { vec![5, 4] } else { vec![5] });
    }
}
#[test]
fn malformed_batches_never_publish_a_balance() {
    let k = keys();
    let first = block(4, [0; 32], payment(&k.pair, 1, 9).0, vec![]);
    let wrong = block(5, [1; 32], payment(&k.pair, 2, 5).0, vec![]);
    assert!(
        run(
            k,
            &Mutex::new(State::new(4)),
            (6, [0; 32], &Monitor::default()),
            || false,
            |_, _| {},
            |_, p| {
                assert!(p.balance.is_none());
                Ok(())
            },
            |_| Ok((6, vec![first.clone(), wrong.clone()]))
        )
        .is_err()
    );
    assert!(
        run(
            keys(),
            &Mutex::new(State::new(4)),
            (6, [0; 32], &Monitor::default()),
            || false,
            |_, _| {},
            |_, _| panic!(),
            |_| Ok((4, vec![]))
        )
        .is_err()
    );
}

#[test]
fn rewind_restores_spent_outputs_and_limits_backfill() {
    let mut state = State::new(100);
    state.receive([1; 32], 9);
    for i in 0..65 {
        state.recent.push_back([i; 32]);
        state.next += 1;
    }
    state.spend([1; 32]);
    state.receive([2; 32], 7);
    state.recent.pop_front();
    state.recent.push_back([65; 32]);
    state.next += 1;
    assert_eq!(state.balance(), Ok(7));
    state.rewind().unwrap();
    assert_eq!(state.balance(), Ok(9));
    assert_eq!(state.next, 102);
    assert_eq!(state.previous(), Some([1; 32]));
    assert!(state.rewind().is_err());
}

#[test]
fn resume_at_tip_verifies_hash_without_fetching_again() {
    let k = keys();
    let mut state = State::new(42);
    let received = block(42, [0; 32], payment(&k.pair, 5, 8).0, vec![]);
    let hash = received.block.hash();
    state
        .apply(&k, &mut Scanner::new(k.pair.clone()), received)
        .unwrap();
    assert_eq!(state.next_block(), 43);
    let mut amount = None;
    run(
        k,
        &Mutex::new(state),
        (43, hash, &Monitor::default()),
        || false,
        |_, _| {},
        |_, p| {
            amount = p.balance;
            Ok(())
        },
        |_| panic!("already at tip"),
    )
    .unwrap();
    assert_eq!(amount, Some(8));
}

#[test]
fn serial_downloads_fill_four_slots_and_refill_on_consumption() {
    use std::time::Duration;
    let monitor = Monitor::default();
    let observed = monitor.clone();
    let receipt = payment(&keys().pair, 5, 10).0;
    let (called, calls) = mpsc::channel();
    let fetch = move |start: u64, count: u64| {
        assert_eq!(observed.snapshot().downloading(), 1);
        called.send(start).unwrap();
        if start == 641 {
            return Err("provider failure");
        }
        let len = if start == 0 { 1 } else { count };
        Ok((
            1024,
            (start..start + len)
                .map(|n| block(n as usize, [0; 32], receipt.clone(), vec![]))
                .collect(),
        ))
    };
    let mut downloads = node::Downloads::new(1024, monitor.clone(), Arc::default());
    let (_, first) = downloads.next(0, fetch.clone()).unwrap();
    assert_eq!(first.len(), 1);
    for expected in [0, 1, 129, 257, 385] {
        assert_eq!(
            calls.recv_timeout(Duration::from_secs(2)).unwrap(),
            expected
        );
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while monitor.snapshot().buffered() != 4 {
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert_eq!(monitor.snapshot().queued(), 512);
    assert!(calls.try_recv().is_err());
    let (_, second) = downloads.next(1, fetch.clone()).unwrap();
    assert_eq!(second.len(), 128);
    assert_eq!(calls.recv_timeout(Duration::from_secs(2)).unwrap(), 513);
    for start in [129, 257, 385, 513] {
        let (_, blocks) = downloads.next(start, fetch.clone()).unwrap();
        assert_eq!(blocks[0].block.number() as u64, start);
    }
    assert!(matches!(
        downloads.next(641, fetch),
        Err("provider failure")
    ));
    assert!(
        monitor.snapshot().downloads[0]
            .is_some_and(|d| d.first == 641 && matches!(d.status, Transfer::Failed))
    );
}

#[test]
fn serial_downloads_discard_stale_ranges_on_rewind_and_stop_at_tip() {
    let monitor = Monitor::default();
    let receipt = payment(&keys().pair, 5, 10).0;
    let fetch = move |start: u64, count: u64| {
        assert_eq!(count, (300 - start).min(128));
        Ok((
            300,
            (start..start + count)
                .map(|n| block(n as usize, [0; 32], receipt.clone(), vec![]))
                .collect(),
        ))
    };
    let mut downloads = node::Downloads::new(300, monitor.clone(), Arc::default());
    for start in [120, 56, 184] {
        let (_, blocks) = downloads.next(start, fetch.clone()).unwrap();
        assert_eq!(blocks[0].block.number() as u64, start);
        assert_eq!(blocks.len() as u64, (300 - start).min(128));
    }
    assert_eq!(monitor.snapshot().queued(), 0);
    assert!(downloads.next(300, fetch).is_err());
}

#[test]
fn adaptive_downloads_keep_ranges_contiguous_at_the_tip() {
    let monitor = Monitor::default();
    monitor.processed(128, Duration::from_nanos(1));
    let receipt = payment(&keys().pair, 5, 10).0;
    let fetch = move |start: u64, count: u64| {
        Ok((
            210,
            (start..start + count)
                .map(|n| block(n as usize, [0; 32], receipt.clone(), vec![]))
                .collect(),
        ))
    };
    let mut downloads = node::Downloads::new(210, monitor.clone(), Arc::default());
    for (start, count) in [(0, 128), (128, 64), (192, 18)] {
        let (_, blocks) = downloads.next(start, fetch.clone()).unwrap();
        assert_eq!(blocks.len(), count);
        assert_eq!(blocks[0].block.number() as u64, start);
    }
    assert_eq!(monitor.snapshot().batch_size, 18);
}
