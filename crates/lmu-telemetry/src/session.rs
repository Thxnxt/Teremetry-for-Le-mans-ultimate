//! V1 append-only stream: metadata then independently compressed half-second blocks.
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{json, Value};
use std::io::{self, Error, ErrorKind, Read, Seek, SeekFrom, Write};
pub const LIMIT: u64 = 250_000_000;
const MAGIC: &[u8; 8] = b"TEREM03\n";
const MAX: u64 = 2000000;
fn bad() -> Error {
    Error::new(ErrorKind::InvalidData, "Invalid session block or schema")
}
fn len(r: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn blob(r: &mut impl Read, n: u32) -> io::Result<Vec<u8>> {
    if n as u64 > MAX {
        return Err(bad());
    }
    let mut b = vec![0; n as usize];
    r.read_exact(&mut b)?;
    Ok(b)
}
pub fn header(w: &mut impl Write, meta: &Value) -> io::Result<()> {
    let b = serde_json::to_vec(meta)?;
    if b.len() > 16384 || meta["schemaVersion"] != 1 {
        return Err(bad());
    }
    w.write_all(MAGIC)?;
    w.write_all(&(b.len() as u32).to_le_bytes())?;
    w.write_all(&b)
}
pub fn block(row: &Value) -> io::Result<Vec<u8>> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    serde_json::to_writer(&mut z, row)?;
    let bytes = z.finish()?;
    let idx = serde_json::to_vec(&row["index"])?;
    if idx.len() > 8192 || bytes.len() as u64 > MAX {
        return Err(bad());
    }
    let mut out = Vec::with_capacity(12 + idx.len() + bytes.len());
    for size in [idx.len(), bytes.len()] {
        out.extend((size as u32).to_le_bytes())
    }
    out.extend(idx);
    out.extend(bytes);
    out.extend(*b"DONE");
    Ok(out)
}
pub struct Index {
    pub meta: Value,
    pub keys: Vec<Value>,
    offsets: Vec<(u64, u32)>,
    pub recovered: bool,
}
impl Index {
    pub fn scan(r: &mut (impl Read + Seek)) -> io::Result<Self> {
        let size = r.seek(SeekFrom::End(0))?;
        if size > LIMIT {
            return Err(bad());
        }
        r.rewind()?;
        let mut magic = [0; 8];
        r.read_exact(&mut magic)?;
        if &magic != MAGIC {
            return Err(bad());
        }
        let n = len(r)?;
        if n > 16384 {
            return Err(bad());
        }
        let meta: Value = serde_json::from_slice(&blob(r, n)?)?;
        if meta["schemaVersion"] != 1
            || !matches!(meta["source"].as_str(), Some("Demo" | "LMU_Live"))
        {
            return Err(bad());
        }
        let mut out = Self {
            meta,
            keys: vec![],
            offsets: vec![],
            recovered: false,
        };
        let mut total = 0;
        while r.stream_position()? < size {
            if size - r.stream_position()? < 8 {
                out.recovered = true;
                break;
            }
            let (a, b) = (len(r)?, len(r)?);
            total += a as u64;
            if a > 8192 || b as u64 > MAX || total > 32000000 || out.keys.len() >= 100000 {
                return Err(bad());
            }
            if size - r.stream_position()? < a as u64 + b as u64 + 4 {
                out.recovered = true;
                break;
            }
            let key: Value = serde_json::from_slice(&blob(r, a)?)?;
            let t = key["t"].as_u64().ok_or_else(bad)?;
            if t > 86400000
                || out
                    .keys
                    .last()
                    .is_some_and(|p| p["t"].as_u64().unwrap() >= t)
            {
                return Err(bad());
            }
            let offset = r.stream_position()?;
            r.seek(SeekFrom::Current(b as i64))?;
            if blob(r, 4)? != b"DONE" {
                out.recovered = true;
                break;
            }
            out.keys.push(key);
            out.offsets.push((offset, b));
        }
        Ok(out)
    }
    pub fn seek(&self, t: u64) -> usize {
        self.keys
            .partition_point(|k| k["t"].as_u64().unwrap() <= t)
            .saturating_sub(1)
    }
    pub fn read(&self, r: &mut (impl Read + Seek), i: usize) -> io::Result<Value> {
        let &(offset, n) = self.offsets.get(i).ok_or_else(bad)?;
        r.seek(SeekFrom::Start(offset))?;
        let data = blob(r, n)?;
        let mut result = vec![];
        ZlibDecoder::new(&data[..])
            .take(MAX + 1)
            .read_to_end(&mut result)?;
        if result.len() as u64 > MAX {
            return Err(bad());
        }
        let row: Value = serde_json::from_slice(&result)?;
        if row["index"] != self.keys[i] || !row["inputs"].is_array() {
            return Err(bad());
        }
        Ok(row)
    }
    // Optional v1 extension: append distance (cm), lap, lap time (ms), sector.
    // Stream a bounded window of inputs without shipping all race rows to Analysis.
    pub fn trace(
        &self,
        r: &mut (impl Read + Seek),
        first: usize,
        count: usize,
    ) -> io::Result<Vec<Value>> {
        let mut points = Vec::new();
        for i in first..first.saturating_add(count.min(96)).min(self.keys.len()) {
            let mut row = self.read(r, i)?;
            let inputs = row["inputs"].as_array_mut().ok_or_else(bad)?;
            if inputs.len() > 120 {
                return Err(bad());
            }
            points.extend(inputs.drain(..).filter(|p| {
                p.as_array()
                    .is_some_and(|v| v.len() == 12 && v.iter().all(Value::is_number))
            }));
        }
        Ok(points)
    }
    pub fn summary(&self) -> Value {
        json!({"meta":self.meta,"count":self.keys.len(),"duration":self.keys.last().map(|k|&k["t"]),"recovered":self.recovered})
    }
}
#[test]
fn seek_and_truncated_recovery() {
    let mut b = vec![];
    header(&mut b, &json!({"schemaVersion":1,"source":"Demo"})).unwrap();
    for t in [0, 500, 1000] {
        b.extend(block(&json!({"index":{"t":t},"inputs":[[t,120]]})).unwrap())
    }
    let mut file = std::io::Cursor::new(b);
    let idx = Index::scan(&mut file).unwrap();
    assert_eq!(idx.seek(999), 1);
    assert_eq!(
        idx.read(&mut file, idx.seek(1000)).unwrap()["inputs"][0][1],
        120
    );
    let size = file.get_ref().len();
    file.get_mut().truncate(size - 6);
    let idx = Index::scan(&mut file).unwrap();
    assert!(idx.recovered);
    assert_eq!(idx.keys.len(), 2);
    assert_eq!(
        idx.read(&mut file, idx.seek(2000)).unwrap()["index"]["t"],
        500
    );
}

pub const GRACE_MS: u64 = 20_000;
#[derive(Debug)]
pub struct AutoClose {
    key: String,
    last_live: u64,
    elapsed: Option<f64>,
}
impl AutoClose {
    pub fn new(key: String) -> Self {
        Self {
            key,
            last_live: 0,
            elapsed: None,
        }
    }
    pub fn remaining(&self, now: u64) -> u64 {
        GRACE_MS.saturating_sub(now.saturating_sub(self.last_live))
    }
    pub fn observe(&mut self, now: u64, key: Option<&str>, elapsed: Option<f64>) -> bool {
        if self.remaining(now) == 0 {
            return true;
        }
        if let Some(k) = key {
            if k != self.key
                || self
                    .elapsed
                    .zip(elapsed)
                    .is_some_and(|(old, t)| t + 1.0 < old)
            {
                return true;
            }
            self.elapsed = elapsed;
            self.last_live = now;
        }
        false
    }
}
#[test]
fn grace_reconnect_and_session_rollover() {
    let mut gate = AutoClose::new("Monza/10/AMG".into());
    assert!(!gate.observe(1000, Some("Monza/10/AMG"), Some(42.0)));
    assert!(!gate.observe(19000, None, None));
    assert!(!gate.observe(20000, Some("Monza/10/AMG"), Some(43.0)));
    assert!(!gate.observe(39999, None, None));
    assert!(gate.observe(40000, None, None));
    assert!(AutoClose::new("A".into()).observe(1, Some("B"), None));
    let mut reset = AutoClose::new("A".into());
    reset.observe(10, Some("A"), Some(123.0));
    assert!(reset.observe(20, Some("A"), Some(0.0)));
}
#[test]
fn mixed_input_extensions_keep_legacy_rows_readable() {
    let mut b = vec![];
    header(&mut b, &json!({"schemaVersion":1,"source":"Demo"})).unwrap();
    for (t, p) in [
        (0, json!([0, 800, 3, 0, 250, -1, 0, 0])),
        (
            500,
            json!([495, 800, 3, 0, 700, -1, 0, 0, 499990, 2, 100004, 3]),
        ),
        (1000, json!([511, 800, 3, 0, 655, -1, 0, 0, 22, 3, 12, 1])),
    ] {
        b.extend(block(&json!({"index":{"t":t},"inputs":[p]})).unwrap());
    }
    let mut r = std::io::Cursor::new(b);
    let idx = Index::scan(&mut r).unwrap();
    assert!(idx.trace(&mut r, 0, 1).unwrap().is_empty());
    assert_eq!(idx.read(&mut r, 0).unwrap()["inputs"][0][4], 250);
    let trace = idx.trace(&mut r, 0, 3).unwrap();
    assert_eq!(trace.len(), 2);
    assert_eq!(trace[0][8], 499990);
    assert_eq!(trace[1][9], 3);
}
