//! A small mesh builder: beveled boxes, tapered cylinders and loose triangles with vertex colours,
//! all collected into one mesh so that a whole cabin is one draw call.

use bevy::{
    asset::RenderAssetUsages, mesh::Mesh, prelude::*, render::render_resource::PrimitiveTopology,
};

/// Linear colour from an sRGB hex number, like `0x8a5a3c`.
pub fn hex(c: u32) -> LinearRgba {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).to_linear()
}

pub fn shade(c: LinearRgba, k: f32) -> LinearRgba {
    LinearRgba::new(c.red * k, c.green * k, c.blue * k, c.alpha)
}

pub struct Geo {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    /// Applied to everything added from now on.
    pub at: Transform,
    seed: u32,
}

impl Geo {
    pub fn new(seed: u32) -> Self {
        Self {
            pos: vec![],
            nor: vec![],
            col: vec![],
            at: Transform::IDENTITY,
            seed: seed.wrapping_mul(747796405) | 1,
        }
    }

    /// A number in 0..1, the same sequence for the same seed.
    pub fn rnd(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// A number in -a..a.
    pub fn jit(&mut self, a: f32) -> f32 {
        (self.rnd() * 2.0 - 1.0) * a
    }

    /// `c`, a little lighter or darker.
    pub fn vary(&mut self, c: LinearRgba, a: f32) -> LinearRgba {
        let k = 1.0 + self.jit(a);
        shade(c, k)
    }

    fn vert(&mut self, p: Vec3, n: Vec3, c: LinearRgba) {
        self.pos.push(self.at.transform_point(p).to_array());
        self.nor
            .push((self.at.rotation * n).normalize_or_zero().to_array());
        self.col.push([c.red, c.green, c.blue, c.alpha]);
    }

    /// A flat triangle that faces away from `inside`, whatever order its corners come in.
    pub fn tri(&mut self, mut p: [Vec3; 3], inside: Vec3, c: LinearRgba) {
        let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        if n.dot((p[0] + p[1] + p[2]) / 3.0 - inside) < 0.0 {
            p.swap(1, 2);
            n = -n;
        }
        for q in p {
            self.vert(q, n, c);
        }
    }

    /// A flat quad, corners in order around it, facing away from `inside`.
    pub fn quad(&mut self, p: [Vec3; 4], inside: Vec3, c: LinearRgba) {
        self.tri([p[0], p[1], p[2]], inside, c);
        self.tri([p[0], p[2], p[3]], inside, c);
    }

    /// A box of full size `s` centred on `o`, turned by `r`, edges cut off by `b`.
    pub fn boxx(&mut self, o: Vec3, s: Vec3, r: Quat, b: f32, c: LinearRgba) {
        let h = s * 0.5;
        // The three corners the bevel makes of one corner; entry `a` lies on the face of axis `a`.
        let corner = |sg: [f32; 3], a: usize| {
            let mut v = h - Vec3::splat(b);
            v[a] = h[a];
            o + r * (v * Vec3::from(sg))
        };
        const S: [f32; 2] = [-1.0, 1.0];
        for a in 0..3 {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            let sg = |x: f32, y: f32, z: f32| {
                let mut g = [0.0; 3];
                g[a] = x;
                g[u] = y;
                g[v] = z;
                g
            };
            for s in S {
                let f = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                    .map(|(p, q)| corner(sg(s, p, q), a));
                self.quad(f, o, c);
                if b > 0.0 {
                    // The edges along axis `a`.
                    for t in S {
                        let e = [
                            corner(sg(-1.0, s, t), u),
                            corner(sg(1.0, s, t), u),
                            corner(sg(1.0, s, t), v),
                            corner(sg(-1.0, s, t), v),
                        ];
                        self.quad(e, o, shade(c, 1.12));
                    }
                }
            }
        }
        if b > 0.0 {
            for x in S {
                for y in S {
                    for z in S {
                        self.tri([0, 1, 2].map(|a| corner([x, y, z], a)), o, c);
                    }
                }
            }
        }
    }

    /// An unturned box.
    pub fn block(&mut self, o: Vec3, s: Vec3, b: f32, c: LinearRgba) {
        self.boxx(o, s, Quat::IDENTITY, b, c);
    }

    /// A round, tapering bar from `a` to `b` with `n` sides, smooth around, its ends coloured `end`.
    #[allow(clippy::too_many_arguments)]
    pub fn bar(
        &mut self,
        a: Vec3,
        b: Vec3,
        ra: f32,
        rb: f32,
        n: usize,
        c: LinearRgba,
        end: LinearRgba,
    ) {
        let d = (b - a).normalize_or_zero();
        let u = d.any_orthonormal_vector();
        let v = d.cross(u);
        let dir = |i: usize| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            u * t.cos() + v * t.sin()
        };
        for i in 0..n {
            let (p, q) = (dir(i), dir(i + 1));
            let (a0, a1, b0, b1) = (a + p * ra, a + q * ra, b + p * rb, b + q * rb);
            for (w, m) in [(a0, p), (a1, q), (b1, q), (a0, p), (b1, q), (b0, p)] {
                self.vert(w, m, c);
            }
            self.tri([a, a0, a1], b, end);
            self.tri([b, b0, b1], a, end);
        }
    }

    /// A lumpy stone of about size `s`.
    pub fn stone(&mut self, o: Vec3, s: Vec3, c: LinearRgba) {
        let r = Quat::from_euler(EulerRot::XYZ, self.jit(0.15), self.jit(0.5), self.jit(0.15));
        let b = s.min_element() * (0.22 + 0.1 * self.rnd());
        let c = self.vary(c, 0.22);
        self.boxx(o, s, r, b, c);
    }

    pub fn build(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
    }
}
