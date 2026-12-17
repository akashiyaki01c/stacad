use std::fmt::Write;

use stacad_types::alignment::{
    Alignment, AlignmentPoint, AlignmentSegment, BuiltAlignment, GeometryError,
};
use stacad_types::point::Point2;
use stacad_types::station_yard::StationYard;
use stacad_types::turnout::{JAPANESE_GAUGE_M, TurnoutGeometry};
use uom::si::length::meter;

#[derive(Debug, Clone, PartialEq)]
pub struct TypstOptions {
    /// 曲線の1セグメントあたりの最大角度 [rad]
    pub arc_step_rad: f64,
    /// 図の余白 [mm]
    pub margin_mm: f64,
    /// グリッド間隔 [m]
    pub grid_m: f64,
    /// 座標ラベルを表示する
    pub show_coordinates: bool,
}

impl Default for TypstOptions {
    fn default() -> Self {
        Self {
            arc_step_rad: std::f64::consts::PI / 36.0,
            margin_mm: 12.0,
            grid_m: 20.0,
            show_coordinates: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl Bounds {
    fn from_built(built: &[BuiltAlignment], turnouts: &[TurnoutGeometry]) -> Self {
        let mut b = Bounds {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        };
        for ba in built {
            for seg in &ba.segments {
                for p in segment_points(ba, seg, TypstOptions::default().arc_step_rad) {
                    b.add(p);
                }
            }
        }
        for geom in turnouts {
            for i in 0..=16 {
                b.add(geom.branch_point_at(i as f64 / 16.0));
            }
            b.add(geom.common);
            b.add(geom.normal);
            b.add(geom.reverse);
        }
        if !b.is_finite() {
            b = Bounds {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 100.0,
                max_y: 100.0,
            };
        }
        b.expand(5.0);
        b
    }

    fn add(&mut self, p: Point2) {
        let x = p.x.get::<meter>();
        let y = p.y.get::<meter>();
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x);
        self.max_y = self.max_y.max(y);
    }

    fn expand(&mut self, m: f64) {
        self.min_x -= m;
        self.min_y -= m;
        self.max_x += m;
        self.max_y += m;
    }

    fn width(&self) -> f64 {
        self.max_x - self.min_x
    }

    fn height(&self) -> f64 {
        self.max_y - self.min_y
    }

    fn is_finite(&self) -> bool {
        self.min_x.is_finite()
            && self.min_y.is_finite()
            && self.max_x.is_finite()
            && self.max_y.is_finite()
    }
}

#[derive(Debug, Clone, Copy)]
struct Canvas<'a> {
    bounds: &'a Bounds,
    scale: f64,
    w_mm: f64,
    h_mm: f64,
}

pub fn render_alignments_typst(
    title: &str,
    alignments: &[Alignment],
    options: &TypstOptions,
) -> Result<String, GeometryError> {
    let built: Vec<BuiltAlignment> = alignments
        .iter()
        .map(|a| a.build())
        .collect::<Result<_, GeometryError>>()?;
    render_with_built(title, alignments, &built, &[], true, options)
}

/// 駅構内モデル（分岐器を含む）を描画する。
/// 線形の始点・終点は topology / 分岐器制約から導出する。
pub fn render_station_yard_typst(
    title: &str,
    yard: &StationYard,
    options: &TypstOptions,
) -> Result<String, GeometryError> {
    let built = yard.built_alignments()?;
    let geometries: Vec<TurnoutGeometry> = yard
        .turnouts
        .iter()
        .map(|t| t.geometry_with_topology(&yard.topology, JAPANESE_GAUGE_M))
        .collect();
    render_with_built(title, &yard.alignments, &built, &geometries, false, options)
}

/// AlignmentProject から Typst を生成する。
/// CLI互換: alignments が非空なら単独線形として描画し、そうでなければ yard を描画する。
pub fn render_project_typst(
    project: &stacad_types::project::AlignmentProject,
    options: &TypstOptions,
) -> Result<String, GeometryError> {
    if !project.alignments.is_empty() {
        return render_alignments_typst("線形図", &project.alignments, options);
    }
    if let Some(yard) = &project.yard {
        let title = yard.name.as_deref().unwrap_or("駅構内線形図");
        return render_station_yard_typst(title, yard, options);
    }
    Err(GeometryError::PointsTooFew)
}

fn render_with_built(
    title: &str,
    alignments: &[Alignment],
    built: &[BuiltAlignment],
    turnout_geometries: &[TurnoutGeometry],
    legacy_endpoints: bool,
    options: &TypstOptions,
) -> Result<String, GeometryError> {
    let bounds = Bounds::from_built(built, turnout_geometries);
    let page_w = 297.0; // A4 landscape [mm]
    let page_h = 210.0;
    let content_w = page_w - 2.0 * options.margin_mm;
    let content_h = page_h - 2.0 * options.margin_mm - 24.0;
    let scale = (content_w / bounds.width()).min(content_h / bounds.height());

    let canvas = Canvas {
        bounds: &bounds,
        scale,
        w_mm: content_w,
        h_mm: content_h,
    };
    let svg = render_svg(
        built,
        alignments,
        turnout_geometries,
        legacy_endpoints,
        options,
        &canvas,
    );

    let mut out = String::new();
    writeln!(
        out,
        "#set page(width: 297mm, height: 210mm, margin: {}mm)",
        options.margin_mm
    )
    .unwrap();
    writeln!(out, "#set text(size: 9pt)").unwrap();
    writeln!(
        out,
        "#text(size: 16pt, weight: \"bold\")[{}]",
        escape_typst(title)
    )
    .unwrap();
    writeln!(out, "#v(1mm)").unwrap();
    writeln!(out, "距離程・座標単位: m / 縮尺: 1:{:.0}", 1000.0 / scale).unwrap();
    writeln!(out, "#v(2mm)").unwrap();
    writeln!(
        out,
        "#image(bytes(\"{}\"), width: {}mm)",
        typst_string_literal(&svg),
        content_w
    )
    .unwrap();
    Ok(out)
}

fn render_svg(
    built: &[BuiltAlignment],
    alignments: &[Alignment],
    turnout_geometries: &[TurnoutGeometry],
    legacy_endpoints: bool,
    options: &TypstOptions,
    canvas: &Canvas<'_>,
) -> String {
    let mut s = String::new();
    writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\">",
        fmt_num(canvas.w_mm),
        fmt_num(canvas.h_mm),
        fmt_num(canvas.w_mm),
        fmt_num(canvas.h_mm)
    )
    .unwrap();

    // 背景
    writeln!(s, "<rect width=\"100%\" height=\"100%\" fill=\"white\"/>").unwrap();

    // grid
    let gx0 = (canvas.bounds.min_x / options.grid_m).floor() * options.grid_m;
    let gy0 = (canvas.bounds.min_y / options.grid_m).floor() * options.grid_m;
    let mut gx = gx0;
    while gx <= canvas.bounds.max_x {
        let (u, _) = to_canvas(gx, canvas.bounds.min_y, canvas);
        writeln!(
            s,
            "<line x1=\"{u}\" y1=\"0\" x2=\"{u}\" y2=\"{}\" stroke=\"#ddd\" stroke-width=\"0.3\"/>",
            fmt_num(canvas.h_mm)
        )
        .unwrap();
        writeln!(
            s,
            "<text x=\"{u}\" y=\"{}\" font-size=\"7\" fill=\"#888\">{}</text>",
            fmt_num(canvas.h_mm - 2.0),
            fmt_num(gx)
        )
        .unwrap();
        gx += options.grid_m;
    }
    let mut gy = gy0;
    while gy <= canvas.bounds.max_y {
        let (_, v) = to_canvas(canvas.bounds.min_x, gy, canvas);
        writeln!(
            s,
            "<line x1=\"0\" y1=\"{v}\" x2=\"{}\" y2=\"{v}\" stroke=\"#ddd\" stroke-width=\"0.3\"/>",
            fmt_num(canvas.w_mm)
        )
        .unwrap();
        writeln!(
            s,
            "<text x=\"2\" y=\"{}\" font-size=\"7\" fill=\"#888\">{}</text>",
            fmt_num(v - 1.5),
            fmt_num(gy)
        )
        .unwrap();
        gy += options.grid_m;
    }

    for (idx, (alignment, ba)) in alignments.iter().zip(built.iter()).enumerate() {
        let color = palette(idx);
        for seg in &ba.segments {
            let pts = segment_points(ba, seg, options.arc_step_rad);
            let points: Vec<String> = pts
                .iter()
                .map(|p| {
                    let (u, v) = to_canvas_m(*p, canvas);
                    format!("{},{}", fmt_num(u), fmt_num(v))
                })
                .collect();
            writeln!(
                s,
                "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                points.join(" "),
                color
            )
            .unwrap();
        }

        // 新しいモデルでは points は実 IP のみ。旧形式では先頭・末尾が始点・終点なので除く。
        let ip_points: &[AlignmentPoint] = if legacy_endpoints && alignment.points.len() >= 2 {
            &alignment.points[1..alignment.points.len() - 1]
        } else {
            &alignment.points
        };
        for p in ip_points {
            let (u, v) = to_canvas_m(p.position(), canvas);
            writeln!(
                s,
                "<circle cx=\"{u}\" cy=\"{v}\" r=\"1.5\" fill=\"{color}\"/>"
            )
            .unwrap();
            if options.show_coordinates {
                writeln!(
                    s,
                    "<text x=\"{}\" y=\"{}\" font-size=\"7\" fill=\"{color}\">IP{} ({}, {})</text>",
                    fmt_num(u + 2.0),
                    fmt_num(v + 2.0),
                    p.id,
                    fmt_num(p.x_m),
                    fmt_num(p.y_m)
                )
                .unwrap();
            }
        }

        // 始点・終点は IP 列ではなく、構築された線形の両端から導出する
        if let (Some(first), Some(last)) = (ba.segments.first(), ba.segments.last()) {
            let start = segment_points(ba, first, options.arc_step_rad)[0];
            let end = *segment_points(ba, last, options.arc_step_rad)
                .last()
                .unwrap();
            for (label, p) in [("START", start), ("END", end)] {
                let (u, v) = to_canvas_m(p, canvas);
                writeln!(
                    s,
                    "<circle cx=\"{u}\" cy=\"{v}\" r=\"2\" fill=\"{color}\"/>"
                )
                .unwrap();
                if options.show_coordinates {
                    writeln!(
                        s,
                        "<text x=\"{}\" y=\"{}\" font-size=\"7\" font-weight=\"bold\" fill=\"{color}\">{} ({}, {})</text>",
                        fmt_num(u + 2.0),
                        fmt_num(v - 2.0),
                        label,
                        fmt_num(p.x.get::<meter>()),
                        fmt_num(p.y.get::<meter>())
                    )
                    .unwrap();
                }
            }
        }

        for seg in &ba.segments {
            if let AlignmentSegment::Arc { ip_id, bc, ec, .. } = seg {
                for (label, p) in [("BCC", bc), ("ECC", ec)] {
                    let (u, v) = to_canvas_m(*p, canvas);
                    writeln!(s, "<circle cx=\"{u}\" cy=\"{v}\" r=\"1.2\" fill=\"#00f\"/>").unwrap();
                    writeln!(
                        s,
                        "<text x=\"{}\" y=\"{}\" font-size=\"7\" fill=\"#00f\">{}{}</text>",
                        fmt_num(u + 2.0),
                        fmt_num(v - 2.0),
                        label,
                        ip_id
                    )
                    .unwrap();
                }
            }

            if let AlignmentSegment::Transition(t) = seg {
                let labels = if t.decreasing {
                    [("ECC", t.start), ("ETC", t.end)]
                } else {
                    [("BTC", t.start), ("BCC", t.end)]
                };
                for (label, p) in labels {
                    let (u, v) = to_canvas_m(p, canvas);
                    writeln!(s, "<circle cx=\"{u}\" cy=\"{v}\" r=\"1.2\" fill=\"#0a8\"/>").unwrap();
                    writeln!(
                        s,
                        "<text x=\"{}\" y=\"{}\" font-size=\"7\" fill=\"#0a8\">{}{}</text>",
                        fmt_num(u + 2.0),
                        fmt_num(v - 2.0),
                        label,
                        t.ip_id
                    )
                    .unwrap();
                }
            }

            let kp = (seg.start_kp_m() + seg.end_kp_m()) / 2.0;
            let p = mid_point(ba, seg, options.arc_step_rad);
            let (u, v) = to_canvas_m(p, canvas);
            writeln!(
                s,
                "<text x=\"{}\" y=\"{}\" font-size=\"7\">kp {}</text>",
                fmt_num(u),
                fmt_num(v - 4.0),
                fmt_num(kp)
            )
            .unwrap();
        }

        if let Some(name) = &alignment.name {
            let p = ba.segments.first().and_then(|seg| {
                segment_points(ba, seg, options.arc_step_rad)
                    .first()
                    .copied()
            });
            let Some(p) = p else {
                continue;
            };
            let (u, v) = to_canvas_m(p, canvas);
            writeln!(
                s,
                "<text x=\"{}\" y=\"{}\" font-size=\"9\" font-weight=\"bold\" fill=\"{}\">{}</text>",
                fmt_num(u),
                fmt_num(v + 10.0),
                color,
                escape_xml(name)
            )
            .unwrap();
        }
    }

    // 分岐器（分岐器自身が計算した曲線を描画）
    for (idx, geom) in turnout_geometries.iter().enumerate() {
        let reverse_points: Vec<String> = (0..=24)
            .map(|i| {
                let p = geom.reverse_point_at(i as f64 / 24.0);
                let (u, v) = to_canvas_m(p, canvas);
                format!("{},{}", fmt_num(u), fmt_num(v))
            })
            .collect();
        writeln!(
            s,
            "<polyline points=\"{}\" fill=\"none\" stroke=\"#e65100\" stroke-width=\"1.8\"/>",
            reverse_points.join(" ")
        )
        .unwrap();

        if geom.normal_angle_rad.abs() <= 1e-12 {
            // 片開き: 定位側は直線（common -> normal）
            let (cu, cv) = to_canvas_m(geom.common, canvas);
            let (nu, nv) = to_canvas_m(geom.normal, canvas);
            writeln!(
                s,
                "<line x1=\"{cu}\" y1=\"{cv}\" x2=\"{nu}\" y2=\"{nv}\" stroke=\"#e65100\" stroke-width=\"1.8\"/>"
            )
            .unwrap();
        } else {
            // 両開き/振分: 定位側も曲線
            let normal_points: Vec<String> = (0..=24)
                .map(|i| {
                    let p = geom.normal_point_at(i as f64 / 24.0);
                    let (u, v) = to_canvas_m(p, canvas);
                    format!("{},{}", fmt_num(u), fmt_num(v))
                })
                .collect();
            writeln!(
                s,
                "<polyline points=\"{}\" fill=\"none\" stroke=\"#e65100\" stroke-width=\"1.8\"/>",
                normal_points.join(" ")
            )
            .unwrap();
        }

        for (label, p) in [("C", geom.common), ("N", geom.normal), ("R", geom.reverse)] {
            let (u, v) = to_canvas_m(p, canvas);
            writeln!(
                s,
                "<circle cx=\"{u}\" cy=\"{v}\" r=\"1.8\" fill=\"#e65100\"/>"
            )
            .unwrap();
            writeln!(
                s,
                "<text x=\"{}\" y=\"{}\" font-size=\"7\" font-weight=\"bold\" fill=\"#e65100\">{}{}</text>",
                fmt_num(u + 2.5),
                fmt_num(v - 2.5),
                label,
                idx + 1
            )
            .unwrap();
        }

        // 分岐器番号ラベル
        let (mu, mv) = to_canvas_m(geom.common, canvas);
        writeln!(
            s,
            "<text x=\"{}\" y=\"{}\" font-size=\"8\" font-weight=\"bold\" fill=\"#e65100\">#{}</text>",
            fmt_num(mu - 2.0),
            fmt_num(mv + 10.0),
            idx + 1
        )
        .unwrap();
    }

    writeln!(s, "</svg>").unwrap();
    s
}

fn segment_points(ba: &BuiltAlignment, seg: &AlignmentSegment, arc_step_rad: f64) -> Vec<Point2> {
    let steps = match *seg {
        AlignmentSegment::Line { .. } => 1,
        AlignmentSegment::Arc {
            delta_angle_rad, ..
        } => ((delta_angle_rad.abs() / arc_step_rad).ceil() as usize).clamp(2, 360),
        AlignmentSegment::Transition(ref t) => {
            let angle = t.length_m * t.length_m / (2.0 * t.a_squared_m2);
            ((angle / arc_step_rad).ceil() as usize).clamp(2, 360)
        }
    };
    let a = seg.start_kp_m();
    let b = seg.end_kp_m();
    (0..=steps)
        .map(|i| {
            ba.point_at(a + (b - a) * (i as f64 / steps as f64))
                .expect("segment kp should be in range")
        })
        .collect()
}

fn mid_point(ba: &BuiltAlignment, seg: &AlignmentSegment, arc_step_rad: f64) -> Point2 {
    let pts = segment_points(ba, seg, arc_step_rad);
    pts[pts.len() / 2]
}

fn to_canvas(x_m: f64, y_m: f64, canvas: &Canvas<'_>) -> (f64, f64) {
    (
        (x_m - canvas.bounds.min_x) * canvas.scale,
        (canvas.bounds.max_y - y_m) * canvas.scale,
    )
}

fn to_canvas_m(p: Point2, canvas: &Canvas<'_>) -> (f64, f64) {
    to_canvas(p.x.get::<meter>(), p.y.get::<meter>(), canvas)
}

fn fmt_num(v: f64) -> String {
    let s = format!("{:.3}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn palette(i: usize) -> &'static str {
    const COLORS: &[&str] = &[
        "#000", "#0057b8", "#c62828", "#2e7d32", "#6a1b9a", "#ef6c00",
    ];
    COLORS[i % COLORS.len()]
}

fn escape_typst(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
}

fn typst_string_literal(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
