//! Native `iced::widget::Canvas` data-visualization widgets (`sparkline` & `bar_chart`)
//! shared by `expd-shell` widgets and `expd-lua` declarative `ui.sparkline` / `ui.bar_chart`.

use crate::theme::{ExpdTheme, with_alpha};
use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::widget::{column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Theme, mouse};

struct SparklineProgram {
    samples: Vec<f32>,
    min: f32,
    max: f32,
    stroke: Color,
    fill: Option<Color>,
}

impl<Message> canvas::Program<Message> for SparklineProgram {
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
        if self.samples.len() < 2 || bounds.width <= 1.0 || bounds.height <= 1.0 {
            return vec![frame.into_geometry()];
        }
        let span = (self.max - self.min).abs().max(1e-4);
        let n = self.samples.len();
        let dx = bounds.width / (n - 1) as f32;
        let pad_y = 2.0f32;
        let usable_h = (bounds.height - pad_y * 2.0).max(1.0);

        let pt = |i: usize, v: f32| -> Point {
            let norm = ((v - self.min) / span).clamp(0.0, 1.0);
            Point::new(i as f32 * dx, bounds.height - pad_y - norm * usable_h)
        };

        if let Some(fill_col) = self.fill {
            let area = Path::new(|b| {
                let first = pt(0, self.samples[0]);
                b.move_to(Point::new(0.0, bounds.height));
                b.line_to(first);
                for (i, &v) in self.samples.iter().enumerate().skip(1) {
                    b.line_to(pt(i, v));
                }
                b.line_to(Point::new(bounds.width, bounds.height));
                b.close();
            });
            frame.fill(&area, fill_col);
        }

        let line = Path::new(|b| {
            b.move_to(pt(0, self.samples[0]));
            for (i, &v) in self.samples.iter().enumerate().skip(1) {
                b.line_to(pt(i, v));
            }
        });
        frame.stroke(
            &line,
            Stroke::default()
                .with_color(self.stroke)
                .with_width(2.0),
        );

        vec![frame.into_geometry()]
    }
}

/// Renders a smooth filled area/line sparkline chart.
pub fn sparkline<'a, Message: 'a>(
    samples: Vec<f32>,
    min: f32,
    max: f32,
    color: Color,
    height: f32,
) -> Element<'a, Message> {
    Canvas::new(SparklineProgram {
        samples,
        min,
        max,
        stroke: color,
        fill: Some(with_alpha(color, 0.20)),
    })
    .width(Length::Fill)
    .height(Length::Fixed(height))
    .into()
}

#[derive(Debug, Clone)]
pub struct BarChartItem {
    pub label: String,
    pub value: f32,
    pub text: String,
    pub color: Option<Color>,
}

/// Renders a horizontal labeled Material 3 Expressive bar chart.
pub fn bar_chart<'a, Message: 'a>(
    items: &[BarChartItem],
    theme: &ExpdTheme,
    empty_text: &'a str,
) -> Element<'a, Message> {
    let c = theme.colors;
    if items.is_empty() {
        return text(empty_text)
            .size(theme.typo.label)
            .color(c.on_surface_variant)
            .into();
    }
    let max_val = items
        .iter()
        .map(|i| i.value)
        .fold(0.0f32, f32::max)
        .max(1e-4);

    let mut col = column![].spacing(8);
    for it in items {
        let frac = (it.value / max_val).clamp(0.04, 1.0);
        let fill_col = it.color.unwrap_or(c.primary);
        let track_col = c.surface_container_highest;
        let fill_portion = (frac * 1000.0).round().max(1.0) as u16;
        let rem_portion = 1000u16.saturating_sub(fill_portion);

        let mut track_row = row![
            container(iced::widget::Space::new().width(Length::Fill).height(7.0))
                .width(Length::FillPortion(fill_portion))
                .style(move |_| container::Style {
                    background: Some(Background::Color(fill_col)),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
        ];
        if rem_portion > 0 {
            track_row = track_row.push(
                iced::widget::Space::new()
                    .width(Length::FillPortion(rem_portion))
                    .height(7.0),
            );
        }

        let bar = container(track_row)
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(track_col)),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        col = col.push(
            column![
                row![
                    text(it.label.clone())
                        .size(theme.typo.label)
                        .color(c.on_surface),
                    iced::widget::Space::new().width(Length::Fill),
                    text(it.text.clone())
                        .size(theme.typo.caption)
                        .color(c.on_surface_variant),
                ]
                .align_y(Alignment::Center),
                bar,
            ]
            .spacing(3),
        );
    }
    col.into()
}
