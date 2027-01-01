//! One worker, one bounded batch. Only merged blocks enter checkpoints.
use super::*;

pub struct BrowserScan {
    keys: Keys,
    scanner: Scanner,
    pub state: State,
    height: u64,
    requested: u64,
    queue: VecDeque<ScannableBlock>,
    rewound: bool,
}

impl BrowserScan {
    pub fn new(keys: Keys, state: State) -> Result<Self> {
        if state.coverage != [PRIMARY]
            || state.restore > state.next
            || state.next > 500_000_000
            || state.recent.len() > 65
            || state.recent.len() as u64 > state.next - state.restore
            || (state.next > state.restore && state.recent.is_empty())
        {
            return Err("Invalid Monero checkpoint. Restart the scan.");
        }
        Ok(Self {
            scanner: Scanner::new(keys.pair.clone()),
            keys,
            state,
            height: 0,
            requested: 0,
            queue: VecDeque::new(),
            rewound: false,
        })
    }

    pub fn height(&self) -> u64 {
        self.height
    }
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    fn rewind(&mut self) -> Result<()> {
        if self.rewound {
            return Err("Monero chain changed again. Restart from a restore height.");
        }
        self.state.rewind()?;
        self.rewound = true;
        self.queue.clear();
        Ok(())
    }

    /// A fresh, synchronized tip is required even after the last binary batch.
    pub fn sync(&mut self, bytes: &[u8]) -> Result<Option<u64>> {
        let (height, hash) = wire::mainnet_tip(bytes)?;
        if height < self.height || height < self.state.next || height <= self.state.restore {
            return Err("Check the restore height and node synchronization.");
        }
        self.height = height;
        if height == self.state.next {
            if self.state.previous() == Some(hash) {
                return self.state.balance().map(Some);
            }
            self.rewind()?;
        }
        Ok(None)
    }

    pub fn request(&mut self, count: u64) -> Result<Vec<u8>> {
        if !self.queue.is_empty() || self.height <= self.state.next || !(1..=120).contains(&count) {
            return Err(BAD);
        }
        self.requested = count.min(self.height - self.state.next);
        Ok(wire::request(self.state.next, self.requested))
    }

    pub fn accept(&mut self, bytes: &[u8]) -> Result<()> {
        let count = std::mem::take(&mut self.requested);
        if count == 0 || bytes.len() > 16 * 1024 * 1024 {
            return Err(BAD);
        }
        let (height, blocks) = wire::parse(bytes, self.state.next).map_err(|_| BAD)?;
        if height < self.height
            || height > 500_000_000
            || blocks.is_empty()
            || blocks.len() as u64 > count
        {
            return Err(BAD);
        }
        self.height = height;
        if self
            .state
            .previous()
            .is_some_and(|h| h != blocks[0].block.header.previous)
        {
            return self.rewind();
        }
        self.queue = blocks.into();
        Ok(())
    }

    pub fn step(&mut self) -> Result<()> {
        let block = self.queue.pop_front().ok_or(BAD)?;
        self.state.apply(&self.keys, &mut self.scanner, block)
    }
}
