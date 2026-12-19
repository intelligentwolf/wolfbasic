use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Pointer,
    CommandButton,
    Label,
    TextBox,
    CheckBox,
    OptionButton,
    Frame,
    ListBox,
    ComboBox,
    Timer,
    PictureBox,
    Shape,
    Line,
    HScrollBar,
    VScrollBar,
    FlexGrid,
    DataGrid,
    ListView,
    TreeView,
    ProgressBar,
    Slider,
    TabStrip,
    StatusBar,
    DataControl,
    WebBrowser,
    Inet,
    Winsock,
    CommonDialog,
}

impl ToolKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pointer => "Pointer",
            Self::CommandButton => "Button",
            Self::Label => "Label",
            Self::TextBox => "TextBox",
            Self::CheckBox => "CheckBox",
            Self::OptionButton => "Option",
            Self::Frame => "Frame",
            Self::ListBox => "ListBox",
            Self::ComboBox => "ComboBox",
            Self::Timer => "Timer",
            Self::PictureBox => "Picture",
            Self::Shape => "Shape",
            Self::Line => "Line",
            Self::HScrollBar => "HScroll",
            Self::VScrollBar => "VScroll",
            Self::FlexGrid => "FlexGrid",
            Self::DataGrid => "DataGrid",
            Self::ListView => "ListView",
            Self::TreeView => "TreeView",
            Self::ProgressBar => "Progress",
            Self::Slider => "Slider",
            Self::TabStrip => "TabStrip",
            Self::StatusBar => "StatusBar",
            Self::DataControl => "Data",
            Self::WebBrowser => "Browser",
            Self::Inet => "Inet",
            Self::Winsock => "Winsock",
            Self::CommonDialog => "Dialog",
        }
    }

    pub fn vb_type(self) -> &'static str {
        match self {
            Self::Pointer => "",
            Self::CommandButton => "VB.CommandButton",
            Self::Label => "VB.Label",
            Self::TextBox => "VB.TextBox",
            Self::CheckBox => "VB.CheckBox",
            Self::OptionButton => "VB.OptionButton",
            Self::Frame => "VB.Frame",
            Self::ListBox => "VB.ListBox",
            Self::ComboBox => "VB.ComboBox",
            Self::Timer => "VB.Timer",
            Self::PictureBox => "VB.PictureBox",
            Self::Shape => "VB.Shape",
            Self::Line => "VB.Line",
            Self::HScrollBar => "VB.HScrollBar",
            Self::VScrollBar => "VB.VScrollBar",
            Self::FlexGrid => "MSFlexGridLib.MSFlexGrid",
            Self::DataGrid => "MSDataGridLib.DataGrid",
            Self::ListView => "MSComctlLib.ListView",
            Self::TreeView => "MSComctlLib.TreeView",
            Self::ProgressBar => "MSComctlLib.ProgressBar",
            Self::Slider => "MSComctlLib.Slider",
            Self::TabStrip => "MSComctlLib.TabStrip",
            Self::StatusBar => "MSComctlLib.StatusBar",
            Self::DataControl => "VB.Data",
            Self::WebBrowser => "SHDocVwCtl.WebBrowser",
            Self::Inet => "InetCtlsObjects.Inet",
            Self::Winsock => "MSWinsockLib.Winsock",
            Self::CommonDialog => "MSComDlg.CommonDialog",
        }
    }

    pub fn default_prefix(self) -> &'static str {
        match self {
            Self::Pointer => "",
            Self::CommandButton => "cmd",
            Self::Label => "lbl",
            Self::TextBox => "txt",
            Self::CheckBox => "chk",
            Self::OptionButton => "opt",
            Self::Frame => "fra",
            Self::ListBox => "lst",
            Self::ComboBox => "cbo",
            Self::Timer => "tmr",
            Self::PictureBox => "pic",
            Self::Shape => "shp",
            Self::Line => "lin",
            Self::HScrollBar => "hsb",
            Self::VScrollBar => "vsb",
            Self::FlexGrid => "fg",
            Self::DataGrid => "dg",
            Self::ListView => "lv",
            Self::TreeView => "tv",
            Self::ProgressBar => "pb",
            Self::Slider => "sld",
            Self::TabStrip => "ts",
            Self::StatusBar => "sb",
            Self::DataControl => "dat",
            Self::WebBrowser => "wb",
            Self::Inet => "Inet",
            Self::Winsock => "Winsock",
            Self::CommonDialog => "cdl",
        }
    }

    pub fn default_size_px(self) -> Vec2 {
        match self {
            Self::Pointer => Vec2::ZERO,
            Self::CommandButton => Vec2::new(96.0, 32.0),
            Self::Label => Vec2::new(96.0, 22.0),
            Self::TextBox => Vec2::new(128.0, 26.0),
            Self::CheckBox => Vec2::new(112.0, 22.0),
            Self::OptionButton => Vec2::new(112.0, 22.0),
            Self::Frame => Vec2::new(176.0, 120.0),
            Self::ListBox => Vec2::new(128.0, 96.0),
            Self::ComboBox => Vec2::new(128.0, 26.0),
            Self::Timer => Vec2::new(32.0, 32.0),
            Self::PictureBox => Vec2::new(144.0, 104.0),
            Self::Shape => Vec2::new(72.0, 56.0),
            Self::Line => Vec2::new(88.0, 24.0),
            Self::HScrollBar => Vec2::new(128.0, 20.0),
            Self::VScrollBar => Vec2::new(20.0, 128.0),
            Self::FlexGrid | Self::DataGrid => Vec2::new(224.0, 128.0),
            Self::ListView => Vec2::new(208.0, 128.0),
            Self::TreeView => Vec2::new(176.0, 144.0),
            Self::ProgressBar => Vec2::new(160.0, 22.0),
            Self::Slider => Vec2::new(144.0, 28.0),
            Self::TabStrip => Vec2::new(208.0, 128.0),
            Self::StatusBar => Vec2::new(240.0, 24.0),
            Self::DataControl => Vec2::new(224.0, 28.0),
            Self::WebBrowser => Vec2::new(360.0, 240.0),
            Self::Inet | Self::Winsock | Self::CommonDialog => Vec2::new(32.0, 32.0),
        }
    }
}

/// Procedural vector icon renderer for Wolf Basic Studio toolbox items.
pub fn paint_tool_icon(
    painter: &Painter,
    rect: Rect,
    kind: ToolKind,
    ink: Color32,
    accent: Color32,
) {
    let r = rect.shrink(2.0);
    let st = Stroke::new(1.4, ink);
    let acc = Stroke::new(1.5, accent);
    let c = r.center();

    match kind {
        ToolKind::Pointer => {
            let pts = vec![
                Pos2::new(r.left() + 3.0, r.top() + 2.0),
                Pos2::new(r.left() + 3.0, r.bottom() - 3.0),
                Pos2::new(c.x - 1.0, c.y + 1.5),
                Pos2::new(r.right() - 2.0, c.y + 1.5),
            ];
            painter.add(egui::Shape::closed_line(pts, st));
        }
        ToolKind::CommandButton => {
            let br = Rect::from_center_size(c, Vec2::new(r.width() - 2.0, r.height() * 0.65));
            painter.rect_stroke(br, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(br.left() + 3.0, br.center().y),
                    Pos2::new(br.right() - 3.0, br.center().y),
                ],
                acc,
            );
        }
        ToolKind::Label => {
            // Geometric "A"
            let top = Pos2::new(c.x, r.top() + 2.0);
            let bl = Pos2::new(r.left() + 3.0, r.bottom() - 2.0);
            let br = Pos2::new(r.right() - 3.0, r.bottom() - 2.0);
            painter.line_segment([top, bl], st);
            painter.line_segment([top, br], st);
            painter.line_segment(
                [
                    Pos2::new(c.x - 3.0, c.y + 2.0),
                    Pos2::new(c.x + 3.0, c.y + 2.0),
                ],
                acc,
            );
        }
        ToolKind::TextBox => {
            let br = Rect::from_center_size(c, Vec2::new(r.width() - 2.0, r.height() * 0.65));
            painter.rect_stroke(br, CornerRadius::same(1), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(br.left() + 4.0, br.top() + 3.0),
                    Pos2::new(br.left() + 4.0, br.bottom() - 3.0),
                ],
                acc,
            );
        }
        ToolKind::CheckBox => {
            let box_r = Rect::from_center_size(c, Vec2::splat(r.height().min(r.width()) - 4.0));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(box_r.left() + 2.0, box_r.center().y),
                    Pos2::new(box_r.center().x - 0.5, box_r.bottom() - 2.5),
                ],
                acc,
            );
            painter.line_segment(
                [
                    Pos2::new(box_r.center().x - 0.5, box_r.bottom() - 2.5),
                    Pos2::new(box_r.right() - 2.0, box_r.top() + 2.5),
                ],
                acc,
            );
        }
        ToolKind::OptionButton => {
            let rad = (r.height().min(r.width()) * 0.38).max(4.0);
            painter.circle_stroke(c, rad, st);
            painter.circle_filled(c, rad * 0.45, accent);
        }
        ToolKind::Frame => {
            let fr = r.shrink(1.5);
            painter.rect_stroke(fr, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(fr.left() + 3.0, fr.top()),
                    Pos2::new(fr.left() + 8.0, fr.top()),
                ],
                acc,
            );
        }
        ToolKind::ListBox => {
            painter.rect_stroke(r.shrink(1.0), CornerRadius::same(1), st, StrokeKind::Inside);
            for dy in [-3.5, 0.0, 3.5] {
                painter.line_segment(
                    [
                        Pos2::new(r.left() + 3.5, c.y + dy),
                        Pos2::new(r.right() - 3.5, c.y + dy),
                    ],
                    if dy == 0.0 { acc } else { st },
                );
            }
        }
        ToolKind::ComboBox => {
            let br = Rect::from_center_size(c, Vec2::new(r.width() - 2.0, r.height() * 0.65));
            painter.rect_stroke(br, CornerRadius::same(1), st, StrokeKind::Inside);
            let dx = br.right() - 4.0;
            painter.line_segment(
                [Pos2::new(dx - 2.5, c.y - 1.5), Pos2::new(dx, c.y + 1.5)],
                acc,
            );
            painter.line_segment(
                [Pos2::new(dx + 2.5, c.y - 1.5), Pos2::new(dx, c.y + 1.5)],
                acc,
            );
        }
        ToolKind::Timer => {
            let rad = (r.height().min(r.width()) * 0.4).max(4.0);
            painter.circle_stroke(c, rad, st);
            painter.line_segment([c, Pos2::new(c.x, c.y - rad * 0.6)], acc);
            painter.line_segment([c, Pos2::new(c.x + rad * 0.5, c.y)], acc);
        }
        ToolKind::PictureBox => {
            painter.rect_stroke(r.shrink(1.0), CornerRadius::same(1), st, StrokeKind::Inside);
            painter.circle_filled(Pos2::new(r.left() + 5.0, r.top() + 5.0), 1.8, accent);
            painter.line_segment(
                [
                    Pos2::new(r.left() + 2.5, r.bottom() - 2.5),
                    Pos2::new(c.x, c.y),
                ],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y), Pos2::new(r.right() - 2.5, r.bottom() - 2.5)],
                st,
            );
        }
        ToolKind::Shape => {
            let sr = Rect::from_min_size(r.left_top() + Vec2::splat(1.0), Vec2::splat(r.width() * 0.6));
            painter.rect_stroke(sr, CornerRadius::ZERO, st, StrokeKind::Inside);
            painter.circle_stroke(Pos2::new(r.right() - 4.5, r.bottom() - 4.5), 4.0, acc);
        }
        ToolKind::Line => {
            painter.line_segment([r.left_bottom(), r.right_top()], acc);
        }
        ToolKind::HScrollBar => {
            let br = Rect::from_center_size(c, Vec2::new(r.width() - 2.0, 7.0));
            painter.rect_stroke(br, CornerRadius::same(1), st, StrokeKind::Inside);
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::new(5.0, 5.0)),
                CornerRadius::ZERO,
                accent,
            );
        }
        ToolKind::VScrollBar => {
            let br = Rect::from_center_size(c, Vec2::new(7.0, r.height() - 2.0));
            painter.rect_stroke(br, CornerRadius::same(1), st, StrokeKind::Inside);
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::new(5.0, 5.0)),
                CornerRadius::ZERO,
                accent,
            );
        }
        ToolKind::FlexGrid | ToolKind::DataGrid => {
            let gr = r.shrink(1.0);
            painter.rect_stroke(gr, CornerRadius::same(1), st, StrokeKind::Inside);
            let hbar = Rect::from_min_size(gr.left_top(), Vec2::new(gr.width(), 4.5));
            painter.rect_filled(hbar, CornerRadius::ZERO, accent);
            for frac in [0.34, 0.67] {
                let x = gr.left() + gr.width() * frac;
                let y = gr.top() + gr.height() * frac;
                painter.line_segment([Pos2::new(x, gr.top()), Pos2::new(x, gr.bottom())], st);
                painter.line_segment([Pos2::new(gr.left(), y), Pos2::new(gr.right(), y)], st);
            }
        }
        ToolKind::ListView => {
            let gr = r.shrink(1.0);
            painter.rect_stroke(gr, CornerRadius::same(1), st, StrokeKind::Inside);
            for (i, dy) in [-4.0, 0.0, 4.0].into_iter().enumerate() {
                let sq = Rect::from_center_size(Pos2::new(r.left() + 4.0, c.y + dy), Vec2::splat(2.5));
                painter.rect_filled(sq, CornerRadius::ZERO, if i == 0 { accent } else { ink });
                painter.line_segment(
                    [Pos2::new(r.left() + 7.5, c.y + dy), Pos2::new(r.right() - 2.5, c.y + dy)],
                    st,
                );
            }
        }
        ToolKind::TreeView => {
            let p1 = Pos2::new(r.left() + 3.0, r.top() + 3.0);
            let p2 = Pos2::new(r.left() + 3.0, r.bottom() - 3.0);
            painter.line_segment([p1, p2], st);
            for (i, y) in [r.top() + 4.0, c.y, r.bottom() - 4.0].into_iter().enumerate() {
                let x_end = r.left() + if i == 0 { 8.0 } else { 11.0 };
                painter.line_segment([Pos2::new(r.left() + 3.0, y), Pos2::new(x_end, y)], st);
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(x_end, y - 1.5), Vec2::new(5.0, 3.0)),
                    CornerRadius::ZERO,
                    if i == 1 { accent } else { ink },
                );
            }
        }
        ToolKind::ProgressBar => {
            let br = Rect::from_center_size(c, Vec2::new(r.width() - 1.5, 7.0));
            painter.rect_stroke(br, CornerRadius::same(1), st, StrokeKind::Inside);
            let fill_w = (br.width() - 3.0) * 0.62;
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(br.left() + 1.5, br.top() + 1.5), Vec2::new(fill_w, br.height() - 3.0)),
                CornerRadius::ZERO,
                accent,
            );
        }
        ToolKind::Slider => {
            painter.line_segment([Pos2::new(r.left() + 2.0, c.y), Pos2::new(r.right() - 2.0, c.y)], st);
            let knob = Rect::from_center_size(Pos2::new(c.x - 1.5, c.y), Vec2::new(5.0, 10.0));
            painter.rect_filled(knob, CornerRadius::same(1), accent);
            painter.rect_stroke(knob, CornerRadius::same(1), st, StrokeKind::Inside);
        }
        ToolKind::TabStrip => {
            let t1 = Rect::from_min_size(r.left_top() + Vec2::new(1.0, 1.0), Vec2::new(r.width() * 0.42, 5.0));
            let t2 = Rect::from_min_size(Pos2::new(t1.right() + 1.0, t1.top() + 1.0), Vec2::new(r.width() * 0.42, 4.0));
            painter.rect_filled(t1, CornerRadius::ZERO, accent);
            painter.rect_stroke(t2, CornerRadius::ZERO, st, StrokeKind::Inside);
            let body = Rect::from_min_max(Pos2::new(r.left() + 1.0, t1.bottom()), r.right_bottom() - Vec2::splat(1.0));
            painter.rect_stroke(body, CornerRadius::ZERO, st, StrokeKind::Inside);
        }
        ToolKind::StatusBar => {
            let br = Rect::from_min_size(Pos2::new(r.left() + 1.0, r.bottom() - 7.0), Vec2::new(r.width() - 2.0, 6.0));
            painter.rect_stroke(br, CornerRadius::ZERO, st, StrokeKind::Inside);
            let sx = br.left() + br.width() * 0.58;
            painter.line_segment([Pos2::new(sx, br.top()), Pos2::new(sx, br.bottom())], acc);
        }
        ToolKind::DataControl => {
            let br = Rect::from_center_size(c, Vec2::new(r.width() - 1.5, 9.0));
            painter.rect_stroke(br, CornerRadius::same(1), st, StrokeKind::Inside);
            let lb = Pos2::new(br.left() + 4.5, c.y);
            let rb = Pos2::new(br.right() - 4.5, c.y);
            painter.line_segment([Pos2::new(lb.x, br.top() + 2.0), Pos2::new(lb.x, br.bottom() - 2.0)], acc);
            painter.line_segment([Pos2::new(rb.x, br.top() + 2.0), Pos2::new(rb.x, br.bottom() - 2.0)], acc);
            painter.line_segment([Pos2::new(lb.x + 2.5, c.y), Pos2::new(rb.x - 2.5, c.y)], st);
        }
        ToolKind::WebBrowser => {
            // Browser window frame with accent header bar + globe meridian
            let fr = r.shrink(0.8);
            painter.rect_stroke(fr, CornerRadius::same(2), st, StrokeKind::Inside);
            let hbar = Rect::from_min_size(fr.left_top(), Vec2::new(fr.width(), 3.6));
            painter.rect_filled(hbar, CornerRadius::same(1), accent);
            let gc = Pos2::new(c.x, c.y + 1.6);
            let rad = ((fr.height() - 5.5).min(fr.width() - 4.0) * 0.42).max(2.6);
            painter.circle_stroke(gc, rad, st);
            painter.line_segment([Pos2::new(gc.x - rad, gc.y), Pos2::new(gc.x + rad, gc.y)], acc);
            painter.line_segment([Pos2::new(gc.x, gc.y - rad), Pos2::new(gc.x, gc.y + rad)], acc);
        }
        ToolKind::Inet => {
            let rad = (r.width().min(r.height()) * 0.42).max(4.0);
            painter.circle_stroke(c, rad, st);
            painter.line_segment([Pos2::new(c.x - rad, c.y), Pos2::new(c.x + rad, c.y)], acc);
            painter.line_segment([Pos2::new(c.x, c.y - rad), Pos2::new(c.x, c.y + rad)], acc);
        }
        ToolKind::Winsock => {
            let n1 = Rect::from_center_size(Pos2::new(r.left() + 4.5, r.top() + 5.0), Vec2::splat(5.0));
            let n2 = Rect::from_center_size(Pos2::new(r.right() - 4.5, r.bottom() - 5.0), Vec2::splat(5.0));
            painter.line_segment([n1.center(), n2.center()], acc);
            painter.rect_filled(n1, CornerRadius::same(1), ink);
            painter.rect_filled(n2, CornerRadius::same(1), accent);
        }
        ToolKind::CommonDialog => {
            let fr = r.shrink(1.5);
            painter.rect_stroke(fr, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.rect_filled(
                Rect::from_min_size(fr.left_top(), Vec2::new(fr.width(), 4.0)),
                CornerRadius::ZERO,
                accent,
            );
            painter.circle_stroke(Pos2::new(c.x, c.y + 1.5), 2.8, st);
        }
    }
}
