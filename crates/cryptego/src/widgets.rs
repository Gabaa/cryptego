use std::hash::Hash;

use cryptego_core::{
    commit::{AdditiveCommitmentScheme, CommitmentScheme},
    model::{GameContext, Move, Player, Position},
};
use eframe::egui::{
    Align2, Color32, FontId, Frame, Grid, Id, Response, Sense, StrokeKind, Ui, Vec2, Widget,
};
use egui_toast::Toasts;

use crate::networking::{Command, NetworkThreadHandler};

pub struct Board<'a, 'b, CS: CommitmentScheme> {
    id: Id,
    game_ctx: &'a GameContext<CS>,
    network_thread_handler: &'b mut NetworkThreadHandler,
}

impl<'a, 'b, CS: AdditiveCommitmentScheme> Board<'a, 'b, CS> {
    pub fn new(
        id_source: impl Hash,
        game_ctx: &'a GameContext<CS>,
        network_thread_handler: &'b mut NetworkThreadHandler,
    ) -> Board<'a, 'b, CS> {
        Board {
            id: Id::new(id_source),
            game_ctx,
            network_thread_handler,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, toasts: &mut Toasts) {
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

        ui.scope(|ui| {
            ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;

            Grid::new(self.id.with("grid")).show(ui, |ui| {
                for row in 0..10 {
                    for col in 0..10 {
                        let position = Position(row, col);
                        let (_, dropped_payload) = ui.dnd_drop_zone::<Position, _>(frame, |ui| {
                            ui.set_min_size(Vec2::splat(space_size));

                            if let Some(piece) = self.game_ctx.piece_at(position) {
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
            let mv = Move::new(origin, destination, Player::Local);

            let move_legality = mv.is_legal(self.game_ctx);
            if move_legality.is_err() {
                todo!("illegal move? (use toasts) {:?}", move_legality)
            }
            // TODO: handle conditions, or just leave that for the backend?
            let move_legality = move_legality.unwrap();

            self.network_thread_handler
                .push_command(Command::Move(mv))
                .unwrap();
        }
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
