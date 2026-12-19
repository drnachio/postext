//! Byte-backed ICC lookup stages. All source extents are checked while
//! loading the profile. A color conversion uses fixed-size stack buffers.
use super::{D50, Lab, Pcs, invalid, matrix, unit};
use crate::{Error, Result};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Data {
    bytes: Arc<[u8]>,
    offset: usize,
    len: usize,
}
impl Data {
    pub fn new(bytes: Arc<[u8]>) -> Self {
        Self { len: bytes.len(), bytes, offset: 0 }
    }
    pub fn get(&self, at: usize, len: usize) -> Result<&[u8]> {
        if len > self.len || at > self.len - len {
            return Err(invalid("truncated tag"));
        }
        Ok(&self.bytes[self.offset + at..self.offset + at + len])
    }
    pub fn rest(&self, at: usize) -> Result<&[u8]> {
        self.get(at, self.len.saturating_sub(at))
    }
    pub fn part(&self, at: usize, len: usize) -> Result<Self> {
        self.get(at, len)?;
        Ok(Self { bytes: self.bytes.clone(), offset: self.offset + at, len })
    }
    fn tail(&self, at: usize) -> Result<Self> {
        self.part(at, self.len.saturating_sub(at))
    }
    pub fn u8(&self, at: usize) -> Result<u8> {
        Ok(self.get(at, 1)?[0])
    }
    pub fn u16(&self, at: usize) -> Result<u16> {
        Ok(u16::from_be_bytes(self.get(at, 2)?.try_into().unwrap()))
    }
    pub fn u32(&self, at: usize) -> Result<usize> {
        Ok(u32::from_be_bytes(self.get(at, 4)?.try_into().unwrap()) as usize)
    }
    pub fn sig(&self, at: usize) -> Result<[u8; 4]> {
        Ok(self.get(at, 4)?.try_into().unwrap())
    }
    pub fn fixed(&self, at: usize) -> Result<f64> {
        Ok(f64::from(i32::from_be_bytes(self.sig(at)?)) / 65536.)
    }
    fn matrix(&self, at: usize) -> Result<[f64; 9]> {
        let mut m = [0.; 9];
        for (i, v) in m.iter_mut().enumerate() {
            *v = self.fixed(at + i * 4)?;
        }
        Ok(m)
    }
}

pub(super) struct Samples {
    view: Data,
    step: usize,
    count: usize,
}
impl Samples {
    fn take(data: &Data, at: &mut usize, count: usize, step: usize) -> Result<Self> {
        if count == 0 || !matches!(step, 1 | 2) {
            return Err(invalid("invalid lookup extent or precision"));
        }
        let size = count.checked_mul(step).ok_or(Error::Limit("ICC sample bytes"))?;
        let view = data.part(*at, size)?;
        *at += size;
        Ok(Self { view, step, count })
    }
    #[inline]
    fn sample(&self, index: usize) -> f64 {
        let pos = self.view.offset + index * self.step;
        let b = &self.view.bytes;
        if self.step == 1 {
            f64::from(b[pos]) / 255.
        } else {
            f64::from(u16::from_be_bytes([b[pos], b[pos + 1]])) / 65535.
        }
    }
    fn interpolate(&self, x: f64) -> f64 {
        let n = self.count - 1;
        if n == 0 || x <= 0. {
            return self.sample(0);
        }
        if x >= 1. {
            return self.sample(n);
        }
        let pos = unit(x) * n as f64;
        let i = (pos as usize).min(n - 1);
        let a = self.sample(i);
        a + (self.sample(i + 1) - a) * (pos - i as f64)
    }
}

pub(super) enum Curve {
    Identity,
    Table(Samples),
    Param(u16, [f64; 7]),
}
impl Curve {
    pub fn parse(tag: &Data) -> Result<(Self, usize)> {
        match &tag.sig(0)? {
            b"curv" => {
                let count = tag.u32(8)?;
                let mut end = 12;
                let curve = match count {
                    0 => Self::Identity,
                    1 => {
                        end += 2;
                        Self::Param(0, [f64::from(tag.u16(12)?) / 256., 1., 0., 0., 0., 0., 0.])
                    }
                    _ => Self::Table(Samples::take(tag, &mut end, count, 2)?),
                };
                Ok((curve, end.next_multiple_of(4)))
            }
            b"para" => {
                let kind = tag.u16(8)?;
                let count = *[1, 3, 4, 5, 7].get(kind as usize).ok_or_else(|| invalid("unknown curve function"))?;
                let mut v = [1., 1., 0., 0., 0., 0., 0.];
                for (i, x) in v[..count].iter_mut().enumerate() {
                    *x = tag.fixed(12 + i * 4)?;
                }
                if v[0] <= 0. || (kind > 0 && v[1] == 0.) {
                    return Err(invalid("degenerate parametric curve"));
                }
                Ok((Self::Param(kind, v), 12 + 4 * count))
            }
            _ => Err(invalid("unsupported tone curve")),
        }
    }
    pub fn eval(&self, x: f64) -> f64 {
        let x = unit(x);
        match *self {
            Self::Identity => x,
            Self::Table(ref values) => values.interpolate(x),
            Self::Param(kind, [g, a, b, c, d, e, f]) => {
                let power = || (a * x + b).max(0.).powf(g);
                unit(match kind {
                    0 => {
                        if x <= 0. {
                            0.
                        } else {
                            x.powf(g)
                        }
                    }
                    1 => {
                        if x >= -b / a {
                            power()
                        } else {
                            0.
                        }
                    }
                    2 => {
                        if x >= -b / a {
                            power() + c
                        } else {
                            c
                        }
                    }
                    3 => {
                        if x >= d {
                            power()
                        } else {
                            c * x
                        }
                    }
                    _ => {
                        if x >= d {
                            power() + e
                        } else {
                            c * x + f
                        }
                    }
                })
            }
        }
    }
}

struct Grid {
    samples: Samples,
    dims: usize,
    outputs: usize,
    size: [usize; 4],
    stride: [usize; 4],
}
impl Grid {
    fn read(data: &Data, at: &mut usize, grid: &[u8], out: usize, step: usize) -> Result<Self> {
        let mut stride = [0; 4];
        let mut size = [1; 4];
        let mut count = out;
        for (i, &n) in grid.iter().enumerate().rev() {
            if n == 0 {
                return Err(invalid("empty color lookup axis"));
            }
            size[i] = n as usize;
            stride[i] = if n > 1 { count } else { 0 };
            count = count.checked_mul(n as usize).ok_or(Error::Limit("ICC lookup grid"))?;
        }
        let samples = Samples::take(data, at, count, step)?;
        Ok(Self { samples, dims: grid.len(), outputs: out, size, stride })
    }

    fn eval(&self, input: [f64; 4]) -> [f64; 4] {
        let mut out = [0.; 4];
        let mut base = 0;
        let mut frac = [0.; 4];
        for i in 0..self.dims {
            let end = self.size[i] - 1;
            let position = unit(input[i]) * end as f64;
            let pos = (position as usize).min(end.saturating_sub(1));
            base += pos * self.stride[i];
            frac[i] = position - pos as f64;
        }
        if self.dims == 3 {
            // The four vertices are visited in descending fractional
            // order. Sum the three increments in channel order.
            let (x, y, z) = (frac[0], frac[1], frac[2]);
            let axes = if x >= y {
                if y >= z {
                    [0, 1, 2]
                } else if z >= x {
                    [2, 0, 1]
                } else {
                    [0, 2, 1]
                }
            } else if z >= y {
                [2, 1, 0]
            } else if z >= x {
                [1, 2, 0]
            } else {
                [1, 0, 2]
            };
            for (j, dest) in out[..self.outputs].iter_mut().enumerate() {
                let mut pos = base + j;
                let first = self.samples.sample(pos);
                let mut previous = first;
                let mut diff = [0.; 3];
                for axis in axes {
                    pos += self.stride[axis];
                    let next = self.samples.sample(pos);
                    diff[axis] = next - previous;
                    previous = next;
                }
                *dest = first + diff[0] * x + diff[1] * y + diff[2] * z;
            }
        } else {
            for mask in 0..(1usize << self.dims) {
                let mut pos = base;
                let mut weight = 1.;
                for (i, &f) in frac[..self.dims].iter().enumerate() {
                    if mask & (1 << (self.dims - i - 1)) != 0 {
                        weight *= f;
                        pos += self.stride[i]
                    } else {
                        weight *= 1. - f
                    }
                }
                if weight != 0. {
                    for (j, dest) in out[..self.outputs].iter_mut().enumerate() {
                        *dest += self.samples.sample(pos + j) * weight;
                    }
                }
            }
        }
        out
    }
}

enum Stage {
    Curves(Vec<Curve>),
    Matrix([f64; 9], [f64; 3]),
    Grid(Grid),
}

enum Encoding {
    Lab16,
    Lab,
    Xyz,
}
pub(super) struct Pipeline {
    stages: Vec<Stage>,
    encoding: Encoding,
}
impl Pipeline {
    pub fn parse(tag: &Data, forward: bool, pcs: Pcs, channels: usize) -> Result<Self> {
        let n = tag.u8(8)? as usize;
        let m = tag.u8(9)? as usize;
        if (n, m) != if forward { (channels, 3) } else { (3, channels) } || n > 4 || m > 4 {
            return Err(invalid("profile transform channel mismatch"));
        }
        let kind = tag.sig(0)?;
        let mut stages = Vec::with_capacity(5);
        let encoding = if pcs == Pcs::Xyz {
            Encoding::Xyz
        } else if &kind == b"mft2" {
            Encoding::Lab16
        } else {
            Encoding::Lab
        };
        match &kind {
            b"mft1" | b"mft2" => {
                let grid = tag.u8(10)?;
                let transform = tag.matrix(12)?;
                let (step, ni, no, mut at) = if &kind == b"mft2" {
                    (2, tag.u16(48)? as usize, tag.u16(50)? as usize, 52)
                } else {
                    (1, 256, 256, 48)
                };
                if !forward && pcs == Pcs::Xyz {
                    stages.push(Stage::Matrix(transform, [0.; 3]));
                }
                let curves = |at: &mut usize, num: usize, len: usize| -> Result<Stage> {
                    let mut group = Vec::with_capacity(num);
                    for _ in 0..num {
                        group.push(Curve::Table(Samples::take(tag, at, len, step)?))
                    }
                    Ok(Stage::Curves(group))
                };
                stages.push(curves(&mut at, n, ni)?);
                stages.push(Stage::Grid(Grid::read(tag, &mut at, &[grid; 4][..n], m, step)?));
                stages.push(curves(&mut at, m, no)?);
            }
            b"mAB " | b"mBA " => {
                if forward != (&kind == b"mAB ") {
                    return Err(invalid("reversed multi-stage transform"));
                }
                let mut has_grid = false;
                for i in if forward { [4, 3, 2, 1, 0] } else { [0, 1, 2, 3, 4] } {
                    let at = tag.u32(12 + i * 4)?;
                    if at == 0 {
                        continue;
                    }
                    if at < 32 {
                        return Err(invalid("multi-stage transform offset inside header"));
                    }
                    let data = tag.tail(at)?;
                    stages.push(match i {
                        1 => Stage::Matrix(data.matrix(0)?, [data.fixed(36)?, data.fixed(40)?, data.fixed(44)?]),
                        3 => {
                            has_grid = true;
                            let mut start = 20;
                            Stage::Grid(Grid::read(&data, &mut start, data.get(0, n)?, m, usize::from(data.u8(16)?))?)
                        }
                        _ => {
                            let count = if i == 4 { channels } else { 3 };
                            let mut curves = Vec::with_capacity(count);
                            let mut base = 0;
                            for _ in 0..count {
                                let (curve, len) = Curve::parse(&data.tail(base)?)?;
                                curves.push(curve);
                                base += len;
                            }
                            Stage::Curves(curves)
                        }
                    })
                }
                if (n != m && !has_grid) || stages.is_empty() {
                    return Err(invalid("incomplete multi-stage transform"));
                }
            }
            _ => return Err(invalid("unknown ICC lookup type")),
        }
        Ok(Self { stages, encoding })
    }

    fn eval(&self, mut v: [f64; 4]) -> [f64; 4] {
        for stage in &self.stages {
            match stage {
                Stage::Curves(curves) => {
                    for (x, c) in v.iter_mut().zip(curves) {
                        *x = c.eval(*x)
                    }
                }
                Stage::Grid(table) => v = table.eval(v),
                Stage::Matrix(m, t) => {
                    let xyz = matrix(m, [v[0], v[1], v[2]]);
                    for i in 0..3 {
                        v[i] = unit(xyz[i] + t[i])
                    }
                }
            }
        }
        v
    }

    pub fn decode(&self, input: [f64; 4]) -> Lab {
        let [l, a, b, _] = self.eval(input);
        match self.encoding {
            Encoding::Lab16 => Lab { l: l * 65535. / 652.8, a: a * 65535. / 256. - 128., b: b * 65535. / 256. - 128. },
            Encoding::Lab => Lab { l: l * 100., a: a * 255. - 128., b: b * 255. - 128. },
            Encoding::Xyz => Lab::from_xyz([l, a, b].map(|v| v * (65535. / 32768.)), D50),
        }
    }
    pub fn encode(&self, lab: Lab) -> [f64; 4] {
        let [a, b, c] = match self.encoding {
            Encoding::Lab16 => [lab.l * 652.8 / 65535., (lab.a + 128.) * 256. / 65535., (lab.b + 128.) * 256. / 65535.],
            Encoding::Lab => [lab.l / 100., (lab.a + 128.) / 255., (lab.b + 128.) / 255.],
            Encoding::Xyz => lab.to_xyz(D50).map(|v| v * (32768. / 65535.)),
        };
        self.eval([unit(a), unit(b), unit(c), 0.]).map(unit)
    }
}
