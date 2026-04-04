use std::hash::Hash;

use cryptego_commit::{AdditiveCommitmentScheme, CommitmentScheme};
use cryptego_core::{game::GameEngine, model::Position, transport::Transport};
use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Grid, Id, Response, Sense, StrokeKind, Ui, Vec2, Widget,
};
use egui_toast::{Toast, ToastKind, ToastOptions, Toasts};

pub struct Board<'a, CS: CommitmentScheme, T: Transport<CS>> {
    id: Id,
    game_engine: &'a mut GameEngine<CS, T>,
}

impl<'a, CS: AdditiveCommitmentScheme, T: Transport<CS>> Board<'a, CS, T> {
    pub fn new(id_source: impl Hash, game_engine: &'a mut GameEngine<CS, T>) -> Board<'a, CS, T> {
        Board {
            id: Id::new(id_source),
            game_engine,
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        const CELL_SPACING: f32 = 4.0;
        ui.spacing_mut().item_spacing = Vec2::splat(CELL_SPACING);
        const FRAME_PADDING: f32 = 0.0;
        let frame = Frame::default().inner_margin(FRAME_PADDING);

        let rect = ui.available_rect_before_wrap();
        let size =
            f32::min(rect.width(), rect.height()) - 10.0 * (CELL_SPACING + 2.0 * FRAME_PADDING);
        let space_size = size / 10.0;

        let mut origin = None;
        let mut destination = None;

        let mut toasts = Toasts::new()
            .anchor(Align2::RIGHT_BOTTOM, (-10.0, -10.0)) // 10 units from the bottom right corner
            .direction(egui::Direction::BottomUp);

        ui.scope(|ui| {
            ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;

            Grid::new(self.id.with("grid")).show(ui, |ui| {
                for row in 0..10 {
                    for col in 0..10 {
                        let position = Position(row, col);
                        let (_, dropped_payload) = ui.dnd_drop_zone::<Position, _>(frame, |ui| {
                            ui.set_min_size(Vec2::splat(space_size));

                            if let Some(piece) = self.game_engine.piece_at(position) {
                                ui.dnd_drag_source(
                                    self.id.with(("piece", position)),
                                    position,
                                    |ui| {
                                        ui.take_available_space();
                                        ui.add(Piece::from_model(piece, position));
                                    },
                                );
                            }
                        });

                        if let Some(dropped_payload) = dropped_payload {
                            origin = Some(*dropped_payload);
                            destination = Some(position);
                        }
                    }
                    ui.end_row();
                }
            });
        });

        if let (Some(origin), Some(destination)) = (origin, destination) {
            if let Err(err) = self.game_engine.move_piece(origin, destination) {
                toasts.add(Toast {
                    text: err.to_string().into(),
                    kind: ToastKind::Error,
                    options: ToastOptions::default()
                        .duration_in_seconds(5.0)
                        .show_progress(true),
                    ..Default::default()
                });
            }
        }

        // Show and update all toasts
        toasts.show(ui);
    }
}

pub struct Piece {
    rank: String,
    position: Position,
}

impl Piece {
    fn from_model<CS: CommitmentScheme>(
        p: &cryptego_core::model::Piece<CS>,
        position: Position,
    ) -> Piece {
        match p {
            cryptego_core::model::Piece::Friendly(friendly_piece) => Piece {
                rank: friendly_piece.rank.to_string(),
                position,
            },
            cryptego_core::model::Piece::Enemy(_enemy_piece) => Piece {
                rank: "?".to_string(),
                position,
            },
        }
    }
}

impl Widget for Piece {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();

        let painter = ui.painter_at(rect);
        painter.rect(
            rect,
            5.0,
            Color32::BLACK,
            (1.0, ui.visuals().text_color()),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            self.rank,
            FontId::proportional(12.0),
            ui.visuals().text_color(),
        );

        ui.interact(rect, Id::new(self.position), Sense::empty())
    }
}
