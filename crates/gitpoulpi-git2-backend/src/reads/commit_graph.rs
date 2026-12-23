//! A reader for git's commit-graph file (<https://git-scm.com/docs/gitformat-commit-graph>): every
//! commit's parents and commit date by position, without inflating a commit object.
//!
//! libgit2 before 2.0 had its own reader but refused any file holding a chunk it does not know, and git
//! writes the generation-data chunks (`GDA2`, `GDO2`) by default since 2.36: so libgit2 walked without
//! the file and parsed every commit object of the history before the Log's first row (0.5-1 s over
//! 50,000 commits). This reader takes the four chunks a walk needs (`OIDF`, `OIDL`, `CDAT`, `EDGE`)
//! and ignores the others, as git does.
//!
//! Both layouts are read: the single file `objects/info/commit-graph` (what the daemon writes, and
//! `git gc`), else the split chain `objects/info/commit-graphs/commit-graph-chain` (`git maintenance`,
//! `fetch.writeCommitGraph`), as git prefers them. A position is global: the base layer's commits
//! first, a parent of a commit in an upper layer may sit in any layer below it. Anything that does
//! not add up (a truncated chunk, a parent out of range, another hash) makes the whole file
//! unreadable: the caller walks as before.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const SIGNATURE: &[u8; 4] = b"CGPH";
const OID_FANOUT: u32 = 0x4f49_4446; // "OIDF"
const OID_LOOKUP: u32 = 0x4f49_444c; // "OIDL"
const COMMIT_DATA: u32 = 0x4344_4154; // "CDAT"
const EXTRA_EDGES: u32 = 0x4544_4745; // "EDGE"
const BASE_GRAPHS: u32 = 0x4241_5345; // "BASE"

/// SHA-1 ids only: a SHA-256 repository walks as before.
const HASH_LEN: usize = 20;
/// One `CDAT` row: the tree id, two parent words, generation and date.
const DATA_LEN: usize = HASH_LEN + 16;
const NO_PARENT: u32 = 0x7000_0000;
const EDGE_FLAG: u32 = 0x8000_0000;
/// A chain longer than this is not one git wrote (it merges layers well before).
const MAX_LAYERS: usize = 64;

struct Layer {
    /// Global position of this layer's first commit (the commits of the layers below it).
    offset: u32,
    fanout: Vec<u32>,
    oids: Vec<u8>,
    data: Vec<u8>,
    edges: Vec<u8>,
}

/// The commit-graph of a repository, read whole (ids, commit data and edge lists; not the
/// changed-path filters).
pub(crate) struct CommitGraphFile {
    layers: Vec<Layer>,
    len: u32,
}

/// The commit-graph data of one commit.
pub(crate) struct Entry {
    /// The committer date, in seconds (what libgit2's walk sorts by).
    pub time: i64,
    /// Global positions of the parents, in order.
    pub parents: Vec<u32>,
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn read_chunk(file: &mut std::fs::File, at: u64, len: u64) -> Option<Vec<u8>> {
    let mut out = vec![0u8; usize::try_from(len).ok()?];
    file.seek(SeekFrom::Start(at)).ok()?;
    file.read_exact(&mut out).ok()?;
    Some(out)
}

impl Layer {
    /// One file; `offset` is the number of commits in the layers below and `bases` how many layers
    /// that is (the header must agree).
    fn read(path: &Path, offset: u32, bases: usize) -> Option<Layer> {
        let mut file = std::fs::File::open(path).ok()?;
        let size = file.metadata().ok()?.len();
        let mut head = [0u8; 8];
        file.read_exact(&mut head).ok()?;
        if &head[..4] != SIGNATURE || head[4] != 1 || head[5] != 1 || usize::from(head[7]) != bases
        {
            return None;
        }
        let chunks = usize::from(head[6]);
        let mut table = vec![0u8; (chunks + 1) * 12];
        file.read_exact(&mut table).ok()?;
        let mut spans: Vec<(u32, u64)> = Vec::with_capacity(chunks + 1);
        for entry in table.as_chunks::<12>().0 {
            let id = u32::from_be_bytes(entry[..4].try_into().ok()?);
            let at = u64::from_be_bytes(entry[4..].try_into().ok()?);
            spans.push((id, at));
        }
        // The last row of the table is the terminating id 0 and the end of the last chunk.
        let chunk = |want: u32| -> Option<(u64, u64)> {
            let i = spans[..chunks].iter().position(|(id, _)| *id == want)?;
            let (start, end) = (spans[i].1, spans[i + 1].1);
            (start <= end && end <= size).then_some((start, end - start))
        };
        let (at, len) = chunk(OID_FANOUT)?;
        if len != 1024 {
            return None;
        }
        let raw = read_chunk(&mut file, at, len)?;
        let fanout: Vec<u32> = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_be_bytes(*b))
            .collect();
        if fanout.windows(2).any(|w| w[0] > w[1]) {
            return None;
        }
        let count = u64::from(fanout[255]);
        let (at, len) = chunk(OID_LOOKUP)?;
        if len != count * HASH_LEN as u64 {
            return None;
        }
        let oids = read_chunk(&mut file, at, len)?;
        let (at, len) = chunk(COMMIT_DATA)?;
        if len != count * DATA_LEN as u64 {
            return None;
        }
        let data = read_chunk(&mut file, at, len)?;
        let edges = match chunk(EXTRA_EDGES) {
            Some((at, len)) => read_chunk(&mut file, at, len)?,
            None => Vec::new(),
        };
        if bases > 0 && chunk(BASE_GRAPHS).is_none() {
            return None;
        }
        Some(Layer {
            offset,
            fanout,
            oids,
            data,
            edges,
        })
    }

    fn count(&self) -> u32 {
        self.fanout[255]
    }

    fn find(&self, oid: &[u8]) -> Option<u32> {
        let first = usize::from(oid[0]);
        let lo = if first == 0 {
            0
        } else {
            self.fanout[first - 1]
        } as usize;
        let hi = self.fanout[first] as usize;
        let (mut lo, mut hi) = (lo, hi);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match self.oids[mid * HASH_LEN..(mid + 1) * HASH_LEN].cmp(oid) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Some(mid as u32),
            }
        }
        None
    }
}

impl CommitGraphFile {
    /// The commit-graph under `objects_dir` (`<common dir>/objects`), `None` when there is none or it
    /// cannot be read whole.
    pub(crate) fn open(objects_dir: &Path) -> Option<CommitGraphFile> {
        let info = objects_dir.join("info");
        let single = info.join("commit-graph");
        if single.is_file() {
            let layer = Layer::read(&single, 0, 0)?;
            let len = layer.count();
            return Some(CommitGraphFile {
                layers: vec![layer],
                len,
            });
        }
        let dir = info.join("commit-graphs");
        let chain = std::fs::read_to_string(dir.join("commit-graph-chain")).ok()?;
        let mut layers: Vec<Layer> = Vec::new();
        let mut len = 0u32;
        for hash in chain.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if layers.len() >= MAX_LAYERS
                || hash.len() != HASH_LEN * 2
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            let layer = Layer::read(&dir.join(format!("graph-{hash}.graph")), len, layers.len())?;
            len = len.checked_add(layer.count())?;
            layers.push(layer);
        }
        (!layers.is_empty()).then_some(CommitGraphFile { layers, len })
    }

    /// How many commits it holds.
    pub(crate) fn len(&self) -> u32 {
        self.len
    }

    /// The position of `oid`, if the graph holds it.
    pub(crate) fn find(&self, oid: &[u8]) -> Option<u32> {
        if oid.len() != HASH_LEN {
            return None;
        }
        self.layers
            .iter()
            .find_map(|layer| layer.find(oid).map(|i| layer.offset + i))
    }

    fn layer_of(&self, pos: u32) -> Option<&Layer> {
        self.layers
            .iter()
            .rev()
            .find(|layer| pos >= layer.offset)
            .filter(|layer| pos - layer.offset < layer.count())
    }

    /// The id at `pos`.
    pub(crate) fn oid(&self, pos: u32) -> Option<&[u8]> {
        let layer = self.layer_of(pos)?;
        let i = (pos - layer.offset) as usize;
        layer.oids.get(i * HASH_LEN..(i + 1) * HASH_LEN)
    }

    /// The parents and date of the commit at `pos`; `None` when the file contradicts itself (a
    /// parent that is not below the commit's own layer end, a broken edge list).
    pub(crate) fn entry(&self, pos: u32) -> Option<Entry> {
        let layer = self.layer_of(pos)?;
        let row = (pos - layer.offset) as usize * DATA_LEN;
        let data = layer.data.get(row + HASH_LEN..row + DATA_LEN)?;
        // A parent may sit in this layer or one below it, never above.
        let limit = layer.offset + layer.count();
        let check = |p: u32| (p < limit).then_some(p);
        let mut parents = Vec::new();
        let first = be32(data, 0)?;
        let second = be32(data, 4)?;
        if first != NO_PARENT {
            parents.push(check(first)?);
            if second & EDGE_FLAG != 0 {
                // An octopus: the second parent word indexes the edge list, whose last entry has
                // the top bit set.
                let mut at = (second & !EDGE_FLAG) as usize * 4;
                loop {
                    let word = be32(&layer.edges, at)?;
                    parents.push(check(word & !EDGE_FLAG)?);
                    if word & EDGE_FLAG != 0 {
                        break;
                    }
                    at += 4;
                }
            } else if second != NO_PARENT {
                parents.push(check(second)?);
            }
        }
        // The date is 34 bits: the low two bits of the generation word, then a word.
        let high = u64::from(be32(data, 8)? & 0x3);
        let low = u64::from(be32(data, 12)?);
        Some(Entry {
            time: ((high << 32) | low) as i64,
            parents,
        })
    }
}
