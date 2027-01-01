//! Writes FBX files by hand, also such as no program would write.

use std::io::Write;

pub enum Value {
    Long(i64),
    Real(f64),
    Text(String),
    Longs(Vec<i64>),
    Reals(Vec<f64>),
}

pub struct Record(pub &'static str, pub Vec<Value>, pub Vec<Record>);

pub fn long(n: i64) -> Value {
    Value::Long(n)
}

pub fn text(t: &str) -> Value {
    Value::Text(t.into())
}

pub fn reals(name: &'static str, all: &[f64]) -> Record {
    Record(name, vec![Value::Reals(all.to_vec())], vec![])
}

pub fn longs(name: &'static str, all: &[i64]) -> Record {
    Record(name, vec![Value::Longs(all.to_vec())], vec![])
}

/// Settings of an object with their numbers.
pub fn settings(all: &[(&str, &[f64])]) -> Record {
    let one = |(name, values): &(&str, &[f64])| {
        let head = [*name, "", "", "A"].map(text);
        Record("P", head.into_iter().chain(values.iter().map(|&v| Value::Real(v))).collect(), vec![])
    };
    Record("Properties70", vec![], all.iter().map(one).collect())
}

/// The same with whole numbers.
pub fn choices(all: &[(&str, i64)]) -> Record {
    let one = |(name, value): &(&str, i64)| {
        Record(
            "P",
            ["", "", "A"]
                .iter()
                .fold(vec![text(name)], |mut v, t| {
                    v.push(text(t));
                    v
                })
                .into_iter()
                .chain([long(*value)])
                .collect(),
            vec![],
        )
    };
    Record("Properties70", vec![], all.iter().map(one).collect())
}

pub fn object(kind: &'static str, id: i64, detail: &str, parts: Vec<Record>) -> Record {
    named(kind, id, &format!("{kind}{id}"), detail, parts)
}

pub fn named(kind: &'static str, id: i64, name: &str, detail: &str, parts: Vec<Record>) -> Record {
    Record(kind, vec![long(id), text(&format!("{name}\0\x01{kind}")), text(detail)], parts)
}

/// A record with a single text.
pub fn note(name: &'static str, value: &str) -> Record {
    Record(name, vec![text(value)], vec![])
}

pub fn tie(child: i64, parent: i64, setting: &str) -> Record {
    let kind = if setting.is_empty() { "OO" } else { "OP" };
    let mut values = vec![text(kind), long(child), long(parent)];
    if !setting.is_empty() {
        values.push(text(setting));
    }
    Record("C", values, vec![])
}

/// How a file is written.
#[derive(Clone, Copy)]
pub struct Form {
    pub version: u32,
    /// Whether lists are packed.
    pub is_packed: bool,
}

impl Form {
    fn write(self, record: &Record, out: &mut Vec<u8>) {
        // Newer files have longer numbers.
        let wide = if self.version >= 7500 { 8 } else { 4 };
        let start = out.len();
        out.resize(start + wide * 3, 0);
        out.push(record.0.len() as u8);
        out.extend(record.0.as_bytes());
        let values = out.len();
        record.1.iter().for_each(|v| self.value(v, out));
        let size = out.len() - values;
        if !record.2.is_empty() {
            record.2.iter().for_each(|r| self.write(r, out));
            out.resize(out.len() + wide * 3 + 1, 0);
        }
        for (i, number) in [out.len(), record.1.len(), size].into_iter().enumerate() {
            let at = start + i * wide;
            out[at..at + wide].copy_from_slice(&(number as u64).to_le_bytes()[..wide]);
        }
    }

    fn value(self, value: &Value, out: &mut Vec<u8>) {
        let list = |out: &mut Vec<u8>, kind: u8, bytes: Vec<u8>| {
            out.push(kind);
            out.extend((bytes.len() as u32 / 8).to_le_bytes());
            out.extend(u32::from(self.is_packed).to_le_bytes());
            let bytes = if self.is_packed { packed(&bytes) } else { bytes };
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        };
        match value {
            Value::Long(n) => {
                out.push(b'L');
                out.extend(n.to_le_bytes());
            }
            Value::Real(n) => {
                out.push(b'D');
                out.extend(n.to_le_bytes());
            }
            Value::Text(t) => {
                out.push(b'S');
                out.extend((t.len() as u32).to_le_bytes());
                out.extend(t.as_bytes());
            }
            Value::Longs(all) => list(out, b'l', all.iter().flat_map(|n| n.to_le_bytes()).collect()),
            Value::Reals(all) => list(out, b'd', all.iter().flat_map(|n| n.to_le_bytes()).collect()),
        }
    }

    pub fn head(self) -> Vec<u8> {
        let mut out = b"Kaydara FBX Binary\x20\x20\x00\x1a\x00".to_vec();
        out.extend(self.version.to_le_bytes());
        out
    }

    pub fn file(self, records: &[Record]) -> Vec<u8> {
        let mut out = self.head();
        records.iter().for_each(|r| self.write(r, &mut out));
        out.resize(out.len() + if self.version >= 7500 { 25 } else { 13 }, 0);
        out
    }
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut out = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

const USUAL: Form = Form { version: 7400, is_packed: false };

pub fn head() -> Vec<u8> {
    USUAL.head()
}

/// Settings of a whole file.
pub fn global(all: &[(&str, &[f64])]) -> Record {
    Record("GlobalSettings", vec![], vec![settings(all)])
}

/// Objects and connections of a file.
pub fn body(objects: Vec<Record>, ties: Vec<Record>) -> [Record; 2] {
    [Record("Objects", vec![], objects), Record("Connections", vec![], ties)]
}

/// A file in meters with these objects and connections.
pub fn file(objects: Vec<Record>, ties: Vec<Record>) -> Vec<u8> {
    let [objects, ties] = body(objects, ties);
    USUAL.file(&[global(&[("UnitScaleFactor", &[100.0])]), objects, ties])
}

/// Parts of a second in the times of files.
pub const SECOND: f64 = 46_186_158_000.0;

pub fn triangle(id: i64, at: [[f64; 3]; 3], more: Vec<Record>) -> Record {
    let parts = vec![reals("Vertices", at.as_flattened()), longs("PolygonVertexIndex", &[0, 1, -3])];
    object("Geometry", id, "Mesh", parts.into_iter().chain(more).collect())
}

/// The places of a matrix that only moves.
pub fn moved(x: f64, y: f64, z: f64) -> [f64; 16] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}

pub fn cluster(id: i64, points: &[i64], to_bone: [f64; 16], bone: [f64; 16]) -> Record {
    let shares = vec![1.0; points.len()];
    let parts = vec![
        longs("Indexes", points),
        reals("Weights", &shares),
        reals("Transform", &to_bone),
        reals("TransformLink", &bone),
    ];
    object("Deformer", id, "Cluster", parts)
}
