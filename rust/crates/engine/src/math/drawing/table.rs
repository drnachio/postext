use super::*;

fn dimension(n: &Node, key: &str, default: f64) -> Result<f64> {
    if let Some(v) = n.attribute(key).and_then(|v| v.strip_suffix("pt")).and_then(|v| v.parse::<f64>().ok()) {
        return Ok(v / 10.);
    }
    length(n, key, default)
}
impl Style {
    pub(super) fn table(self, n: &Node) -> Result<Boxed> {
        let style = Style { display: n.attribute("displaystyle") == Some("true"), ..self };
        let cols = n.children.iter().map(|r| r.children.len()).max().unwrap_or(0);
        let align: Vec<_> = n
            .attribute("columnalign")
            .unwrap_or(self.column)
            .split_whitespace()
            .map(|s| match s {
                "left" => "left",
                "right" => "right",
                _ => "center",
            })
            .collect();
        let mut widths = vec![0_f64; cols];
        let mut rows = Vec::with_capacity(n.children.len());
        let mut total = 0.;
        let gutter = dimension(n, "columnspacing", 0.8)?;
        let gap = dimension(n, "rowspacing", 0.5)?;
        for row in &n.children {
            let mut h = 0.75_f64;
            let mut d = 0.25_f64;
            let mut cells = Vec::with_capacity(row.children.len());
            for (col, (width, cell)) in widths.iter_mut().zip(&row.children).enumerate() {
                let column = align.get(col).or_else(|| align.last()).copied().unwrap_or("center");
                let b = Style { column, ..style }.row_start(
                    &cell.children,
                    col % 2 == 1 && gutter == 0. && !cell.children.first().is_some_and(|s| s.name == "mstyle"),
                )?;
                h = h.max(b.h);
                d = d.max(b.d);
                *width = width.max(b.w);
                cells.push(b);
            }
            if !rows.is_empty() {
                total += gap
            }
            total += h + d;
            rows.push((h, d, cells));
        }
        let mut b = Boxed {
            w: widths.iter().sum::<f64>() + cols.saturating_sub(1) as f64 * gutter,
            h: total / 2. + 0.25,
            d: total / 2. - 0.25,
            ..Boxed::default()
        };
        let mut y = b.h;
        b.label_y = rows.first().map_or(0., |(h, _, _)| pos(y - h));

        for (h, d, cells) in rows {
            y -= h;
            let mut x = 0.;
            for (i, (w, c)) in widths.iter().zip(cells).enumerate() {
                let dx = match align.get(i).or_else(|| align.last()).copied() {
                    Some("left") => 0.,
                    Some("right") => w - c.w,
                    _ => (w - c.w) / 2.,
                };
                b.put(c, x + dx, y);
                x += w + gutter;
            }
            y -= d + gap;
        }
        Ok(b)
    }
}

impl Style {
    // A tagged display is a pair of nested viewports. The body is
    // centered while the number keeps its right edge at the measure.
    pub(super) fn tagged(self, mut b: Boxed, labels: &[String], measure: Option<f64>) -> Result<MathLayout> {
        let [label] = labels else { return Err(Error::Unsupported("multiple equation tags".into())) };
        let mut number = self.token(&Node::token("mtext", label), false)?;
        let em = self.em;
        let width = ex(b.w + 2. * (number.w + 0.8), em).max(measure.unwrap_or(0.));
        let height = ex(b.h + b.d, em);
        let depth = ex(b.d, em);
        let h = pos(b.h);
        let units = pos(b.h + b.d);
        let scale = (height / units).min(width);
        let device = fixed(em / 1000., 1e6) * fixed(1000. / em, 100.);
        let y = (height - units * scale) / 2. + h * scale;
        let body_x = (width - scale) / 2. - pos(b.w / 2.) * scale;
        let label_x = width - scale - pos(number.w) * scale;
        let label_baseline = b.label_y;
        for (boxx, x, dy) in [(&mut b, body_x, 0.), (&mut number, label_x, label_baseline)] {
            boxx.scale_ink(scale * device, scale * device);
            for item in &mut boxx.ink {
                item.origin.x += x * device;
                item.origin.y += (dy * scale - y) * device;
            }
        }
        b.ink.extend(number.ink);
        Ok(MathLayout {
            width,
            ascent: height - depth,
            depth,
            scale: 1.,
            view_box: Rect::new(0., 0., width, height),
            ink: b.ink.into(),
        })
    }
}
