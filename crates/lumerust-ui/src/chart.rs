use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

pub struct TelemetryChart {
    pub samples: Vec<f32>,
    pub max_val: f32,
    pub active: bool,
}

pub fn telemetry_chart<'a, Message: 'a>(
    samples: Vec<f32>,
    max_val: f32,
    active: bool,
) -> Element<'a, Message> {
    Canvas::new(TelemetryChart {
        samples,
        max_val: max_val.max(1.0),
        active,
    })
    .width(Length::Fill)
    .height(Length::Fixed(92.0))
    .into()
}

impl<Message> canvas::Program<Message> for TelemetryChart {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let pad_top = 8.0;
        let pad_bot = 6.0;
        let usable_h = (h - pad_top - pad_bot).max(10.0);

        // Subtle horizontal reference hairlines
        let grid_stroke = Stroke {
            style: canvas::Style::Solid(Color::from_rgba(1.0, 1.0, 1.0, 0.045)),
            width: 1.0,
            ..Default::default()
        };
        for step in [0.25_f32, 0.55, 0.85] {
            let y = pad_top + usable_h * step;
            frame.stroke(&Path::line(Point::new(0.0, y), Point::new(w, y)), grid_stroke);
        }

        let count = self.samples.len().max(1);
        let gap = 6.0;
        let bar_w = ((w - gap * (count.saturating_sub(1) as f32)) / count as f32).clamp(4.0, 22.0);
        let total_w = bar_w * count as f32 + gap * (count.saturating_sub(1) as f32);
        let start_x = ((w - total_w) * 0.5).max(0.0);

        let mut line_pts = Vec::with_capacity(count);

        for (i, &val) in self.samples.iter().enumerate() {
            let ratio = (val / self.max_val).clamp(0.06, 1.0);
            let bar_h = (usable_h * ratio).max(5.0);
            let x = start_x + i as f32 * (bar_w + gap);
            let y = pad_top + (usable_h - bar_h);

            // Soft tonal vertical column gradient (lighter near top, deeper at base)
            let is_latest = i + 1 == count;
            let base_alpha = if !self.active {
                0.14
            } else if is_latest {
                0.34
            } else {
                0.18 + 0.10 * (i as f32 / count as f32)
            };

            let col_rect = Path::rectangle(Point::new(x, y), Size::new(bar_w, bar_h));
            frame.fill(&col_rect, Color::from_rgba(0.92, 0.92, 0.96, base_alpha));

            // Crisp top cap matching reference aesthetic
            let cap_h = 3.0_f32.min(bar_h);
            let cap_color = if !self.active {
                Color::from_rgba(0.60, 0.60, 0.66, 0.5)
            } else if is_latest {
                Color::from_rgb(0.98, 0.98, 1.0)
            } else {
                Color::from_rgba(0.94, 0.94, 0.98, 0.72)
            };
            frame.fill(&Path::rectangle(Point::new(x, y), Size::new(bar_w, cap_h)), cap_color);

            line_pts.push(Point::new(x + bar_w * 0.5, y));
        }

        // Smooth trend polyline across the tops of live samples
        if self.active && line_pts.len() >= 2 {
            let trend = Path::new(|b| {
                b.move_to(line_pts[0]);
                for pt in &line_pts[1..] {
                    b.line_to(*pt);
                }
            });
            frame.stroke(
                &trend,
                Stroke {
                    style: canvas::Style::Solid(Color::from_rgba(1.0, 1.0, 1.0, 0.42)),
                    width: 1.4,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
            );
        }

        vec![frame.into_geometry()]
    }
}
