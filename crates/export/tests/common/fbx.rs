//! A small reader that plays FBX files like a game does.

use glam::{DMat4, DQuat, DVec3, EulerRot, Vec3};
use std::collections::HashMap;

const SECOND: f64 = 46_186_158_000.0;

#[derive(Clone, Debug)]
pub enum Value {
    Number(f64),
    Text(String),
    Bytes(Vec<u8>),
    List(Vec<f64>),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub values: Vec<Value>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn child(&self, name: &str) -> &Node {
        self.find(name).unwrap_or_else(|| panic!("{} has no {name}", self.name))
    }

    pub fn find(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn number(&self, i: usize) -> f64 {
        let Value::Number(n) = self.values[i] else { panic!("{} is no number", self.name) };
        n
    }

    pub fn text(&self, i: usize) -> &str {
        let Value::Text(text) = &self.values[i] else { panic!("{} is no text", self.name) };
        text
    }

    pub fn list(&self) -> &[f64] {
        let Value::List(all) = &self.values[0] else { panic!("{} is no list", self.name) };
        all
    }

    pub fn setting(&self, name: &str) -> Vec<f64> {
        let settings = self.child("Properties70").children.iter();
        let found = settings.filter(|p| p.text(0) == name).collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "{name}");
        (4..found[0].values.len()).map(|i| found[0].number(i)).collect()
    }

    fn vector(&self, name: &str) -> DVec3 {
        DVec3::from_slice(&self.setting(name))
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        self.at += N;
        self.bytes[self.at - N..self.at].try_into().unwrap()
    }

    fn length(&mut self) -> usize {
        u32::from_le_bytes(self.take()) as usize
    }

    fn value(&mut self) -> Value {
        let [code] = self.take();
        match code {
            b'I' => Value::Number(i32::from_le_bytes(self.take()).into()),
            b'L' => Value::Number(i64::from_le_bytes(self.take()) as f64),
            b'D' => Value::Number(f64::from_le_bytes(self.take())),
            b'S' | b'R' => {
                let length = self.length();
                let bytes = self.bytes[self.at..self.at + length].to_vec();
                self.at += length;
                if code == b'S' { Value::Text(String::from_utf8(bytes).unwrap()) } else { Value::Bytes(bytes) }
            }
            _ => {
                let [count, packed, size] = [self.length(), self.length(), self.length()];
                let from = self.at;
                let list = (0..count).map(|_| match code {
                    b'i' => i32::from_le_bytes(self.take()).into(),
                    b'l' => i64::from_le_bytes(self.take()) as f64,
                    b'f' => f32::from_le_bytes(self.take()).into(),
                    b'd' => f64::from_le_bytes(self.take()),
                    _ => panic!("unknown value {code}"),
                });
                let list = list.collect();
                assert_eq!((packed, self.at - from), (0, size));
                Value::List(list)
            }
        }
    }

    /// The next record, or none at the end of a list.
    fn node(&mut self) -> Option<Node> {
        let [end, count, size] = [self.length(), self.length(), self.length()];
        let [name] = self.take();
        if end == 0 {
            assert_eq!((count, size, name), (0, 0, 0));
            return None;
        }
        let name = String::from_utf8(self.bytes[self.at..self.at + usize::from(name)].to_vec()).unwrap();
        self.at += name.len();
        let from = self.at;
        let values = (0..count).map(|_| self.value()).collect();
        assert_eq!(self.at - from, size, "{name}");
        let mut children = Vec::new();
        while self.at < end {
            match self.node() {
                Some(child) => children.push(child),
                None => assert_eq!(self.at, end, "{name}"),
            }
        }
        Some(Node { name, values, children })
    }
}

pub struct Fbx {
    pub top: Node,
    /// Objects by their numbers, in the order of the file.
    pub objects: Vec<(i64, Node)>,
    /// Child, parent and the setting that it belongs to.
    links: Vec<(i64, i64, String)>,
}

impl Fbx {
    pub fn new(bytes: &[u8]) -> Self {
        assert_eq!(&bytes[..18], b"Kaydara FBX Binary");
        let mut reader = Reader { bytes, at: 23 };
        assert_eq!(reader.length(), 7400);
        let mut top = Node { name: String::new(), values: Vec::new(), children: Vec::new() };
        while let Some(node) = reader.node() {
            top.children.push(node);
        }
        let objects: Vec<(i64, Node)> =
            top.child("Objects").children.iter().map(|o| (o.number(0) as i64, o.clone())).collect();
        let link = |c: &Node| {
            let setting = if c.text(0) == "OP" { c.text(3) } else { "" };
            (c.number(1) as i64, c.number(2) as i64, setting.to_owned())
        };
        let links: Vec<_> = top.child("Connections").children.iter().map(link).collect();
        let is_known = |id: i64| id == 0 || objects.iter().any(|o| o.0 == id);
        assert!(links.iter().all(|l| is_known(l.0) && is_known(l.1)));
        Self { top, objects, links }
    }

    pub fn all(&self, kind: &str) -> Vec<(i64, &Node)> {
        self.objects.iter().filter(|o| o.1.name == kind).map(|(id, node)| (*id, node)).collect()
    }

    pub fn name(node: &Node) -> &str {
        node.text(1).split('\0').next().unwrap()
    }

    /// Objects of a kind that belong to another one.
    pub fn below(&self, id: i64, kind: &str) -> Vec<(i64, &Node, &str)> {
        let own = self.links.iter().filter(|l| l.1 == id);
        let found = own.filter_map(|l| Some((l.0, &self.objects.iter().find(|o| o.0 == l.0)?.1, l.2.as_str())));
        found.filter(|f| f.1.name == kind).collect()
    }

    /// What clips set, by the object and the setting.
    fn moved(&self, clip: &str, seconds: f64) -> HashMap<(i64, String), DVec3> {
        let stack = self.all("AnimationStack").into_iter().find(|(_, s)| Self::name(s) == clip).unwrap().0;
        let layer = self.below(stack, "AnimationLayer")[0].0;
        let mut out = HashMap::new();
        for (node, ..) in self.below(layer, "AnimationCurveNode") {
            let mut value = DVec3::ZERO;
            for (_, curve, part) in self.below(node, "AnimationCurve") {
                let (times, values) = (curve.child("KeyTime").list(), curve.child("KeyValueFloat").list());
                assert!(times.is_sorted_by(|a, b| a < b) && times.len() == values.len());
                assert_eq!(curve.child("KeyAttrRefCount").list(), [times.len() as f64]);
                let now = seconds * SECOND;
                let to = times.partition_point(|&t| t <= now).clamp(1, times.len() - 1);
                let share = ((now - times[to - 1]) / (times[to] - times[to - 1])).clamp(0.0, 1.0);
                let axis = ["d|X", "d|Y", "d|Z"].iter().position(|p| *p == part);
                let axis = axis.unwrap_or_else(|| {
                    assert_eq!(part, "d|DeformPercent");
                    0
                });
                value[axis] = values[to - 1] + (values[to] - values[to - 1]) * share;
            }
            let (_, bone, setting) = self.links.iter().find(|l| l.0 == node && !l.2.is_empty()).unwrap();
            out.insert((*bone, setting.clone()), value);
        }
        out
    }

    /// Places of all models in the world, in centimeters.
    pub fn places(&self, moment: Option<(&str, f32)>) -> HashMap<i64, DMat4> {
        let moved = moment.map(|(clip, seconds)| self.moved(clip, seconds.into())).unwrap_or_default();
        let mut out = HashMap::from([(0, DMat4::IDENTITY)]);
        let mut open = vec![0];
        while let Some(parent) = open.pop() {
            for (id, model, _) in self.below(parent, "Model") {
                let now = |name: &str| moved.get(&(id, name.to_owned())).copied().unwrap_or(model.vector(name));
                let turn = now("Lcl Rotation").map(f64::to_radians);
                let turn = DQuat::from_euler(EulerRot::ZYX, turn.z, turn.y, turn.x);
                let local = DMat4::from_scale_rotation_translation(now("Lcl Scaling"), turn, now("Lcl Translation"));
                out.insert(id, out[&parent] * local);
                open.push(id);
            }
        }
        out
    }

    /// Values of all shape keys in percent, by their numbers.
    pub fn percents(&self, moment: Option<(&str, f32)>) -> HashMap<i64, f64> {
        let moved = moment.map(|(clip, seconds)| self.moved(clip, seconds.into())).unwrap_or_default();
        let channels = self.all("Deformer").into_iter().filter(|(_, d)| d.text(2) == "BlendShapeChannel");
        let value = |(id, channel): (i64, &Node)| {
            let own = channel.child("DeformPercent").number(0);
            assert!((own - channel.setting("DeformPercent")[0]).abs() < 1e-4);
            (id, moved.get(&(id, "DeformPercent".to_owned())).map_or(own, |v| v.x))
        };
        channels.map(value).collect()
    }

    /// Moves points as far as the shape keys of a surface say.
    fn shape(&self, geometry: i64, percents: &HashMap<i64, f64>, points: &mut [DVec3]) {
        for (blend, ..) in self.below(geometry, "Deformer").into_iter().filter(|d| d.1.text(2) == "BlendShape") {
            for (channel, node, _) in self.below(blend, "Deformer") {
                assert_eq!(node.child("FullWeights").list(), [100.0]);
                let shapes = self.below(channel, "Geometry");
                assert_eq!((shapes.len(), shapes[0].1.text(2)), (1, "Shape"));
                let list = |name: &str| shapes[0].1.child(name).list();
                let ways = list("Vertices").chunks(3).map(DVec3::from_slice);
                assert!(!list("Indexes").is_empty() && list("Indexes").is_sorted_by(|a, b| a < b));
                assert_eq!([list("Vertices").len(), list("Normals").len()], [list("Indexes").len() * 3; 2]);
                let share = percents[&channel] / 100.0;
                list("Indexes").iter().zip(ways).for_each(|(&i, way)| points[i as usize] += way * share);
            }
        }
    }

    /// Triangles in the world in meters, with the normals of their first corners.
    pub fn triangles(&self, moment: Option<(&str, f32)>) -> Vec<([Vec3; 3], Vec3)> {
        let (places, rest, percents) = (self.places(moment), self.places(None), self.percents(moment));
        let mut out = Vec::new();
        for (model, _) in self.all("Model") {
            for (geometry, node, _) in self.below(model, "Geometry") {
                let points = node.child("Vertices").list().chunks(3).map(DVec3::from_slice);
                let mut points: Vec<DVec3> = points.collect();
                self.shape(geometry, &percents, &mut points);
                let mut moves = vec![places[&model]; points.len()];
                for (skin, ..) in self.below(geometry, "Deformer").into_iter().filter(|d| d.1.text(2) == "Skin") {
                    moves.fill(DMat4::ZERO);
                    let mut sums = vec![0.0; points.len()];
                    for (cluster, node, _) in self.below(skin, "Deformer") {
                        let bone = self.below(cluster, "Model")[0].0;
                        let matrix = |name| DMat4::from_cols_slice(node.child(name).list());
                        assert!(matrix("TransformLink").abs_diff_eq(rest[&bone], 1e-3));
                        assert!((matrix("TransformLink") * matrix("Transform")).abs_diff_eq(rest[&model], 1e-3));
                        let change = places[&bone] * matrix("Transform");
                        for (&i, &share) in node.child("Indexes").list().iter().zip(node.child("Weights").list()) {
                            moves[i as usize] += change * share;
                            sums[i as usize] += share;
                        }
                    }
                    assert!(sums.iter().all(|s: &f64| (s - 1.0).abs() < 1e-5));
                }
                let normals = node.find("LayerElementNormal").map(|l| l.child("Normals").list());
                let corners = node.child("PolygonVertexIndex").list();
                assert_eq!(normals.map_or(corners.len() * 3, <[f64]>::len), corners.len() * 3);
                for (face, corner) in corners.chunks(3).enumerate() {
                    let [a, b, c] = [corner[0] as usize, corner[1] as usize, -(corner[2] + 1.0) as usize];
                    let at = |i: usize| (moves[i].transform_point3(points[i]) / 100.0).as_vec3();
                    let normal = normals.map_or(DVec3::ZERO, |n| DVec3::from_slice(&n[face * 9..]));
                    let is_mirrored = moves[a].determinant() < 0.0;
                    let normal = moves[a].inverse().transpose().transform_vector3(normal).as_vec3();
                    out.push((if is_mirrored { [at(a), at(c), at(b)] } else { [at(a), at(b), at(c)] }, normal));
                }
            }
        }
        out
    }
}
