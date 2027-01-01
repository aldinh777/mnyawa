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
    let concurrent = Mutex::new(State::new(10));
    let monitor = Monitor::default();
    let mut batches = [first, next].into_iter();
    run(
        k,
        &concurrent,
        (12, [0; 32], &monitor),
        Arc::default(),
        |_, _| {},
        |_, _| Ok(()),
        |_, _| Ok((12, vec![batches.next().unwrap()])),
    )
    .unwrap();
    let concurrent = concurrent.into_inner().unwrap();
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
    let cancel = Arc::new(AtomicBool::new(false));
    let mut cache = vec![];
    let position = Cell::new(None);
    run(
        k,
        &Mutex::new(State::new(4)),
        (6, [0; 32], &Monitor::default()),
        cancel.clone(),
        |current, latest| position.set(Some((current, latest))),
        |state, p| {
            assert!(p.balance.is_none());
            assert_eq!(position.get(), Some((4, 5)));
            cache = serde_json::to_vec(state).unwrap();
            cancel.store(true, Ordering::Release);
            Ok(())
        },
        |height, _| {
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
            Arc::default(),
            |current, latest| position.set(Some((current, latest))),
            |_, p| {
                total = p.balance;
                Ok(())
            },
            |height, _| {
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
            Arc::default(),
            |_, _| {},
            |_, p| {
                assert!(p.balance.is_none());
                Ok(())
            },
            |_, _| Ok((6, vec![first.clone(), wrong.clone()]))
        )
        .is_err()
    );
    assert!(
        run(
            keys(),
            &Mutex::new(State::new(4)),
            (6, [0; 32], &Monitor::default()),
            Arc::default(),
            |_, _| {},
            |_, _| panic!(),
            |_, _| Ok((4, vec![]))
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
        Arc::default(),
        |_, _| {},
        |_, p| {
            amount = p.balance;
            Ok(())
        },
        |_, _| panic!("already at tip"),
    )
    .unwrap();
    assert_eq!(amount, Some(8));
}

#[test]
fn four_batches_share_workers_and_release_slots_only_after_merge() {
    use std::time::{Duration, Instant};
    let monitor = Monitor::default();
    let k = keys();
    let receipt = payment(&k.pair, 5, 10).0;
    let mut previous = [0; 32];
    let mut requests = vec![];
    let mut merged = vec![];
    let result = run(
        k,
        &Mutex::new(State::new(0)),
        (1000, [0; 32], &monitor),
        Arc::default(),
        |_, _| {},
        |_, progress| {
            assert!(progress.balance.is_none());
            merged.push(progress.next);
            if progress.next == 1 {
                // Hold the first merge open. Later batches must run even while it waits.
                let deadline = Instant::now() + Duration::from_secs(3);
                while monitor.snapshot().merging != 11 {
                    assert!(Instant::now() < deadline);
                    std::thread::yield_now();
                }
                let activity = monitor.snapshot();
                assert_eq!(activity.occupied(), 4);
                assert_eq!(activity.queued(), 0);
                for (i, d) in activity.downloads.into_iter().enumerate() {
                    let d = d.unwrap();
                    assert_eq!(d.first, 3 * i as u64);
                    assert!(matches!(d.status, Transfer::Processing(0)));
                }
            }
            Ok(())
        },
        |start, count| {
            assert_eq!(monitor.snapshot().downloading(), 1);
            requests.push((start, count));
            if start == 12 {
                assert!(monitor.snapshot().next >= 3);
                return Err("provider failure");
            }
            let mut blocks = vec![];
            for n in start..start + 3 {
                let b = block(n as usize, previous, receipt.clone(), vec![]);
                previous = b.block.hash();
                blocks.push(b);
            }
            Ok((1000, blocks))
        },
    );
    assert_eq!(result, Err("provider failure"));
    assert_eq!(merged, (1..=12).collect::<Vec<_>>());
    assert_eq!(
        requests,
        [(0, 120), (3, 120), (6, 120), (9, 120), (12, 240)]
    );
    assert!(
        monitor.snapshot().downloads[0]
            .is_some_and(|d| d.first == 12 && matches!(d.status, Transfer::Failed))
    );
}

#[test]
fn cancellation_with_four_unmerged_batches_keeps_only_the_verified_prefix() {
    use std::time::{Duration, Instant};
    let k = keys();
    let receipt = payment(&k.pair, 5, 10).0;
    let monitor = Monitor::default();
    let state = Mutex::new(State::new(0));
    let cancel = Arc::new(AtomicBool::new(false));
    let mut previous = [0; 32];
    let mut requests = vec![];
    run(
        k,
        &state,
        (10, [0; 32], &monitor),
        cancel.clone(),
        |_, _| {},
        |_, p| {
            assert_eq!(p.next, 1);
            assert!(p.balance.is_none());
            let deadline = Instant::now() + Duration::from_secs(3);
            while monitor.snapshot().merging != 3 {
                assert!(Instant::now() < deadline);
                std::thread::yield_now();
            }
            cancel.store(true, Ordering::Release);
            Ok(())
        },
        |start, _| {
            requests.push(start);
            let b = block(start as usize, previous, receipt.clone(), vec![]);
            previous = b.block.hash();
            Ok((10, vec![b]))
        },
    )
    .unwrap();
    assert_eq!(requests, [0, 1, 2, 3]);
    assert_eq!(state.lock().unwrap().next_block(), 1);
    let activity = monitor.snapshot();
    assert_eq!(activity.occupied(), 0);
    assert_eq!(activity.scanning(), 0);
    assert_eq!(activity.merging, 0);
}

#[test]
fn oversized_response_retries_without_skipping_blocks() {
    let monitor = Monitor::default();
    let receipt = payment(&keys().pair, 5, 10).0;
    let mut requests = [(1, 120), (1, 60), (61, 60), (121, 2)].into_iter();
    let mut fetch = move |start, count| {
        assert_eq!(requests.next(), Some((start, count)));
        if count == 120 {
            return Err(node::TOO_LARGE);
        }
        Ok((
            123,
            (start..start + count)
                .map(|n| block(n as usize, [0; 32], receipt.clone(), vec![]))
                .collect(),
        ))
    };
    let mut downloads = node::Downloads::new(123, monitor.clone(), Arc::default());
    for (start, count) in [(1, 60), (61, 60), (121, 2)] {
        let (_, blocks) = downloads.next(start, &mut fetch).unwrap();
        monitor.take(start);
        assert_eq!(blocks.len(), count);
        assert_eq!(blocks[0].block.number() as u64, start);
    }
    assert!(monitor.snapshot().downloads.iter().all(Option::is_none));
}

#[test]
fn reorg_discards_results_from_later_batches() {
    let k = keys();
    let monitor = Monitor::default();
    let mut state = State::new(4);
    let receipt = payment(&k.pair, 5, 10).0;
    state
        .apply(
            &k,
            &mut Scanner::new(k.pair.clone()),
            block(4, [0; 32], receipt, vec![]),
        )
        .unwrap();
    let mut previous = [1; 32];
    let mut replay = false;
    let mut merged = vec![];
    let mut fresh = (4..8)
        .map(|n| payment(&k.pair, n, 2).0)
        .collect::<Vec<_>>()
        .into_iter();
    let stale = payment(&k.pair, 9, 99).0;
    run(
        k,
        &Mutex::new(state),
        (8, [0; 32], &monitor),
        Arc::default(),
        |_, _| {},
        |_, p| {
            merged.push((p.next, p.balance));
            Ok(())
        },
        |start, _| {
            if start == 4 {
                replay = true;
                previous = [0; 32];
            }
            let receipt = if replay {
                fresh.next().unwrap()
            } else {
                stale.clone()
            };
            let b = block(start as usize, previous, receipt, vec![]);
            previous = b.block.hash();
            Ok((8, vec![b]))
        },
    )
    .unwrap();
    assert_eq!(merged, [(5, None), (6, None), (7, None), (8, Some(8))]);
    assert_eq!(monitor.snapshot().queued(), 0);
    assert_eq!(monitor.snapshot().merging, 0);
}

#[test]
fn adaptive_downloads_keep_ranges_contiguous_at_the_tip() {
    let monitor = Monitor::default();
    let receipt = payment(&keys().pair, 5, 10).0;
    let mut downloads = node::Downloads::new(367, monitor.clone(), Arc::default());
    for (start, count) in [
        (0, 120),
        (120, 120),
        (240, 60),
        (300, 30),
        (330, 20),
        (350, 17),
    ] {
        let (_, blocks) = downloads
            .next(start, |first, requested| {
                assert_eq!((first, requested), (start, count));
                Ok((
                    367,
                    (first..first + requested)
                        .map(|n| block(n as usize, [0; 32], receipt.clone(), vec![]))
                        .collect(),
                ))
            })
            .unwrap();
        assert_eq!(blocks.len() as u64, count);
        monitor.take(start);
    }
    assert_eq!(monitor.snapshot().batch_size, 17);
    assert!(downloads.next(367, |_, _| unreachable!()).is_err());
}

#[test]
fn full_worker_batch_returns_every_block_in_order() {
    let k = keys();
    let receipt = payment(&k.pair, 5, 10).0;
    let mut previous = [0; 32];
    let monitor = Monitor::default();
    let mut heights = Vec::new();
    run(
        k,
        &Mutex::new(State::new(1)),
        (18, [0; 32], &monitor),
        Arc::default(),
        |_, _| {},
        |_, p| {
            heights.push(p.next);
            Ok(())
        },
        |start, count| {
            Ok((
                18,
                (start..start + count)
                    .map(|n| {
                        let b = block(n as usize, previous, receipt.clone(), vec![]);
                        previous = b.block.hash();
                        b
                    })
                    .collect(),
            ))
        },
    )
    .unwrap();
    assert_eq!(heights, (2..=18).collect::<Vec<_>>());
    let activity = monitor.snapshot();
    assert_eq!(activity.workers.len(), 16);
    assert_eq!(activity.scanning(), 0);
    assert_eq!(
        activity.workers.iter().map(|w| w.completed).sum::<u64>(),
        17
    );
}

#[test]
fn browser_scan_only_publishes_verified_tip_and_rewinds_after_fork() {
    let key = keys();
    let first = block(10, [0; 32], payment(&key.pair, 5, 123).0, vec![]);
    let alternate = block(10, [0; 32], payment(&key.pair, 7, 42).0, vec![]);
    let info = |hash| {
        serde_json::to_vec(&serde_json::json!({
            "mainnet":true,"synchronized":true,"status":"OK","height":11,
            "top_block_hash":hex::encode(hash)
        }))
        .unwrap()
    };
    let batch = |b: &ScannableBlock| {
        let mut bytes = monero_epee::HEADER.to_vec();
        bytes.extend([1, 16]);
        bytes.extend(b"\x06status\x0a\x08OK\x0ecurrent_height\x05");
        bytes.extend(11u64.to_le_bytes());
        bytes.extend(b"\x0cstart_height\x05");
        bytes.extend(10u64.to_le_bytes());
        bytes.extend(b"\x06blocks\x8c\x04\x04\x05block\x0a");
        let blob = b.block.serialize();
        bytes.extend(((blob.len() as u16) * 4 + 1).to_le_bytes());
        bytes.extend(blob);
        bytes
    };
    let mut scan = BrowserScan::new(key, State::new(10)).unwrap();
    assert!(scan.request(1).is_err());
    let tip = info(first.block.hash());
    assert_eq!(scan.sync(&tip), Ok(None));
    assert_eq!(scan.request(120).unwrap(), wire::request(10, 1));
    scan.accept(&batch(&first)).unwrap();
    assert_eq!(scan.pending(), 1);
    assert_eq!(scan.state.next_block(), 10);
    scan.step().unwrap();
    assert_eq!(scan.sync(&tip), Ok(Some(123)));
    let mut resumed = BrowserScan::new(keys(), scan.state).unwrap();
    let fork = info(alternate.block.hash());
    assert_eq!(resumed.sync(&fork), Ok(None));
    assert_eq!(resumed.state.next_block(), 10);
    resumed.request(1).unwrap();
    resumed.accept(&batch(&alternate)).unwrap();
    resumed.step().unwrap();
    assert_eq!(resumed.sync(&fork), Ok(Some(42)));
    assert!(resumed.sync(&tip).is_err());
}
