use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Dashboard,
    Wallpapers,
    Shaders,
    Playlist,
    Settings,
    Plus,
    Folder,
    Refresh,
    ChevronRight,
    Close,
    Play,
    Pause,
}

struct VectorIcon {
    kind: IconKind,
    color: Color,
}

pub fn icon<'a, Message: 'a>(kind: IconKind, size: f32, color: Color) -> Element<'a, Message> {
    Canvas::new(VectorIcon { kind, color })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

struct BrandMark;

pub fn brand_logo_mark<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
    Canvas::new(BrandMark)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

impl<Message> canvas::Program<Message> for BrandMark {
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
        let s = bounds.width.min(bounds.height);
        let p = |x: f32, y: f32| Point::new(x * s, y * s);

        // Squircle chassis
        let bg = Path::rounded_rectangle(
            p(0.04, 0.04),
            Size::new(0.92 * s, 0.92 * s),
            (0.22 * s).into(),
        );
        frame.fill(&bg, Color::from_rgba(0.05, 0.05, 0.07, 0.95));
        frame.stroke(
            &bg,
            Stroke::default()
                .with_width(1.2)
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.22)),
        );

        // Frosted glass optical frame (top-right)
        let glass = Path::rounded_rectangle(
            p(0.42, 0.21),
            Size::new(0.35 * s, 0.39 * s),
            (0.08 * s).into(),
        );
        frame.fill(&glass, Color::from_rgba(1.0, 1.0, 1.0, 0.16));
        frame.stroke(
            &glass,
            Stroke::default()
                .with_width(1.2)
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.42)),
        );

        // Crisp 'L' monolith
        let l_bar_v = Path::rounded_rectangle(
            p(0.25, 0.21),
            Size::new(0.145 * s, 0.57 * s),
            (0.055 * s).into(),
        );
        let l_bar_h = Path::rounded_rectangle(
            p(0.25, 0.645),
            Size::new(0.50 * s, 0.135 * s),
            (0.055 * s).into(),
        );
        frame.fill(&l_bar_v, Color::from_rgb(0.96, 0.96, 0.98));
        frame.fill(&l_bar_h, Color::from_rgb(0.96, 0.96, 0.98));

        // Optical focal dot
        frame.fill(
            &Path::circle(p(0.595, 0.405), 0.045 * s),
            Color::WHITE,
        );

        vec![frame.into_geometry()]
    }
}

impl<Message> canvas::Program<Message> for VectorIcon {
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
        let s = w.min(h);
        let stroke = Stroke {
            style: canvas::Style::Solid(self.color),
            width: (s * 0.11).clamp(1.25, 2.0),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };

        let p = |x: f32, y: f32| Point::new(x * w, y * h);

        match self.kind {
            IconKind::Dashboard => {
                for (rx, ry) in [(0.14, 0.14), (0.56, 0.14), (0.14, 0.56), (0.56, 0.56)] {
                    let rect = Path::rectangle(p(rx, ry), Size::new(0.30 * w, 0.30 * h));
                    frame.stroke(&rect, stroke);
                }
            }
            IconKind::Wallpapers => {
                let outer = Path::rectangle(p(0.12, 0.18), Size::new(0.76 * w, 0.64 * h));
                frame.stroke(&outer, stroke);
                let mtn = Path::new(|b| {
                    b.move_to(p(0.18, 0.72));
                    b.line_to(p(0.40, 0.48));
                    b.line_to(p(0.56, 0.64));
                    b.line_to(p(0.70, 0.52));
                    b.line_to(p(0.84, 0.72));
                });
                frame.stroke(&mtn, stroke);
                let dot = Path::circle(p(0.68, 0.34), s * 0.06);
                frame.fill(&dot, self.color);
            }
            IconKind::Shaders => {
                let top = Path::new(|b| {
                    b.move_to(p(0.50, 0.14));
                    b.line_to(p(0.86, 0.36));
                    b.line_to(p(0.50, 0.58));
                    b.line_to(p(0.14, 0.36));
                    b.close();
                });
                frame.stroke(&top, stroke);
                let lower = Path::new(|b| {
                    b.move_to(p(0.14, 0.58));
                    b.line_to(p(0.50, 0.80));
                    b.line_to(p(0.86, 0.58));
                });
                frame.stroke(&lower, stroke);
            }
            IconKind::Playlist => {
                for y in [0.24, 0.50, 0.76] {
                    let line = Path::line(p(0.14, y), p(0.60, y));
                    frame.stroke(&line, stroke);
                }
                let tri = Path::new(|b| {
                    b.move_to(p(0.70, 0.34));
                    b.line_to(p(0.88, 0.50));
                    b.line_to(p(0.70, 0.66));
                    b.close();
                });
                frame.fill(&tri, self.color);
            }
            IconKind::Settings => {
                for (y, kx) in [(0.24, 0.36), (0.50, 0.66), (0.76, 0.42)] {
                    frame.stroke(&Path::line(p(0.14, y), p(0.86, y)), stroke);
                    frame.fill(&Path::circle(p(kx, y), s * 0.095), self.color);
                }
            }
            IconKind::Plus => {
                frame.stroke(&Path::line(p(0.50, 0.20), p(0.50, 0.80)), stroke);
                frame.stroke(&Path::line(p(0.20, 0.50), p(0.80, 0.50)), stroke);
            }
            IconKind::Close => {
                frame.stroke(&Path::line(p(0.24, 0.24), p(0.76, 0.76)), stroke);
                frame.stroke(&Path::line(p(0.76, 0.24), p(0.24, 0.76)), stroke);
            }
            IconKind::Folder => {
                let folder = Path::new(|b| {
                    b.move_to(p(0.12, 0.24));
                    b.line_to(p(0.42, 0.24));
                    b.line_to(p(0.50, 0.34));
                    b.line_to(p(0.88, 0.34));
                    b.line_to(p(0.88, 0.78));
                    b.line_to(p(0.12, 0.78));
                    b.close();
                });
                frame.stroke(&folder, stroke);
            }
            IconKind::Refresh => {
                let arc = Path::new(|b| {
                    b.move_to(p(0.78, 0.34));
                    b.line_to(p(0.68, 0.20));
                    b.line_to(p(0.32, 0.20));
                    b.line_to(p(0.18, 0.40));
                    b.line_to(p(0.18, 0.62));
                    b.line_to(p(0.32, 0.80));
                    b.line_to(p(0.68, 0.80));
                    b.line_to(p(0.82, 0.62));
                });
                frame.stroke(&arc, stroke);
                frame.stroke(&Path::line(p(0.78, 0.16), p(0.78, 0.36)), stroke);
                frame.stroke(&Path::line(p(0.58, 0.36), p(0.78, 0.36)), stroke);
            }
            IconKind::ChevronRight => {
                let chev = Path::new(|b| {
                    b.move_to(p(0.36, 0.22));
                    b.line_to(p(0.66, 0.50));
                    b.line_to(p(0.36, 0.78));
                });
                frame.stroke(&chev, stroke);
            }
            IconKind::Play => {
                let tri = Path::new(|b| {
                    b.move_to(p(0.28, 0.18));
                    b.line_to(p(0.82, 0.50));
                    b.line_to(p(0.28, 0.82));
                    b.close();
                });
                frame.fill(&tri, self.color);
            }
            IconKind::Pause => {
                frame.fill(&Path::rectangle(p(0.24, 0.20), Size::new(0.18 * w, 0.60 * h)), self.color);
                frame.fill(&Path::rectangle(p(0.58, 0.20), Size::new(0.18 * w, 0.60 * h)), self.color);
            }
        }

        vec![frame.into_geometry()]
    }
}
