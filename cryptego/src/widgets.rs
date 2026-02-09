use std::hash::Hash;

use eframe::egui::{vec2, Color32, Grid, Id, Response, Sense, StrokeKind, Ui, Widget};

pub struct Board {
    id: Id,
}

impl Board {
    pub fn new(id_salt: impl Hash) -> Board {
        Board {
            id: Id::new(id_salt),
        }
    }
}

impl Widget for Board {
    fn ui(self, ui: &mut Ui) -> Response {
        Grid::new(self.id.with("grid"))
            .show(ui, |ui| {
                for _ in 0..10 {
                    for _ in 0..10 {
                        ui.add(Square {});
                    }
                    ui.end_row();
                }
            })
            .response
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
