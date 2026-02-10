use eframe::egui::{pos2, vec2, Color32, Response, Sense, Stroke, StrokeKind, Ui, Widget};

pub struct Board {}

impl Board {
    pub fn new() -> Board {
        Board {}
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        let size = f32::min(rect.width(), rect.height());
        let line_space = size / 10.0;

        for i in 0..=10 {
            let offset = i as f32 * line_space;
            let painter = ui.painter();

            // Vertical lines
            painter.line_segment(
                [
                    pos2(rect.min.x + offset, rect.min.y),
                    pos2(rect.min.x + offset, rect.min.y + size),
                ],
                Stroke::new(1.0, Color32::WHITE),
            );

            // Horizontal lines
            painter.line_segment(
                [
                    pos2(rect.min.x, rect.min.y + offset),
                    pos2(rect.min.x + size, rect.min.y + offset),
                ],
                Stroke::new(1.0, Color32::WHITE),
            );
        }
    }
}

pub struct Square {}

impl Widget for Square {
    fn ui(self, ui: &mut Ui) -> Response {
        let (id, rect) = ui.allocate_space(vec2(50.0, 50.0));

        let painter = ui.painter_at(rect);
        painter.rect(
            rect,
            5.0,
            Color32::from_rgb(0, 255, 0),
            (1.0, Color32::from_rgb(0, 0, 0)),
            StrokeKind::Inside,
        );

        ui.interact(rect, id, Sense::click())
    }
}
