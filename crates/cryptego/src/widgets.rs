use std::{collections::HashMap, hash::Hash};

use cryptego_backend::worker::{Command, WorkerHandle};
use cryptego_core::{
    commit::{AdditiveCommitmentScheme, CommitmentScheme},
    model::{self, GameContext, LAKE_POSITIONS, Move, Player, Position, Rank},
};
use eframe::egui::{
    Align2, Color32, FontId, Frame, Grid, Id, Rect, Response, Sense, StrokeKind, Ui, UiBuilder,
    Vec2, Widget, vec2,
};
use strum::IntoEnumIterator;

pub struct Board<'a, 'b, CS: CommitmentScheme> {
    id: Id,
    game_ctx: &'a GameContext<CS>,
    worker: &'b mut WorkerHandle,
}

impl<'a, 'b, CS: AdditiveCommitmentScheme> Board<'a, 'b, CS> {
    pub fn new(
        id_source: impl Hash,
        game_ctx: &'a GameContext<CS>,
        worker: &'b mut WorkerHandle,
    ) -> Board<'a, 'b, CS> {
        Board {
            id: Id::new(id_source),
            game_ctx,
            worker,
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        const CELL_SPACING: f32 = 4.0;
        ui.spacing_mut().item_spacing = Vec2::splat(CELL_SPACING);
        const FRAME_PADDING: f32 = 0.0;
        let frame = Frame::default().inner_margin(FRAME_PADDING);

        let rect = ui.available_rect_before_wrap();
        let size = rect.width().min(rect.height()) - 10.0 * (CELL_SPACING + 2.0 * FRAME_PADDING);
        let space_size = size / 10.0;

        let mut origin = None;
        let mut destination = None;

        ui.scope(|ui| {
            ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;

            ui.add_enabled_ui(self.game_ctx.player_in_turn == Player::Local, |ui| {
                Grid::new(self.id.with("grid")).show(ui, |ui| {
                    for row in 0..10 {
                        for col in 0..10 {
                            let position = Position(row, col);

                            if LAKE_POSITIONS.contains(&position) {
                                ui.scope(|ui| {
                                    ui.set_min_size(Vec2::splat(space_size));
                                    ui.set_max_size(Vec2::splat(space_size));
                                    ui.add(Lake(position));
                                });
                            } else {
                                let (_, dropped_payload) =
                                    ui.dnd_drop_zone::<Position, _>(frame, |ui| {
                                        ui.set_min_size(Vec2::splat(space_size));
                                        ui.set_max_size(Vec2::splat(space_size));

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
                        }
                        ui.end_row();
                    }
                });
            });
        });

        if let (Some(origin), Some(destination)) = (origin, destination) {
            let mv = Move::new(origin, destination, Player::Local);
            self.worker.push_command(Command::Move(mv)).unwrap();
        }
    }
}

pub struct Piece {
    id: Id,
    rank: String,
    is_moved_enemy_piece: bool,
    color: Color32,
}

impl Piece {
    fn from_model<CS: CommitmentScheme>(p: &model::Piece<CS>, id: impl Hash) -> Piece {
        match p {
            model::Piece::Friendly(friendly_piece) => Piece {
                id: Id::new(id),
                rank: friendly_piece.rank.to_string(),
                is_moved_enemy_piece: false,
                color: Color32::BLUE,
            },
            model::Piece::Enemy(enemy_piece) => {
                let rank = if let Some(rank) = enemy_piece.rank {
                    rank.to_string()
                } else {
                    "?".to_string()
                };
                let is_moved_enemy_piece = enemy_piece.can_move.unwrap_or(false);

                Piece {
                    id: Id::new(id),
                    rank,
                    is_moved_enemy_piece,
                    color: Color32::RED,
                }
            }
        }
    }
}

impl Widget for Piece {
    fn ui(self, ui: &mut Ui) -> Response {
        let bg = ui.visuals().extreme_bg_color;

        let rect = ui.available_rect_before_wrap();

        let painter = ui.painter_at(rect);
        painter.rect(
            rect,
            5.0,
            bg.lerp_to_gamma(self.color, 0.3),
            (1.0, ui.visuals().text_color()),
            StrokeKind::Inside,
        );
        let rank_text_rect = painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            self.rank.clone(),
            FontId::proportional(12.0),
            ui.visuals().text_color(),
        );
        if self.is_moved_enemy_piece {
            painter.text(
                rank_text_rect.center_bottom(),
                Align2::CENTER_TOP,
                "Moved",
                FontId::monospace(12.0),
                ui.visuals().text_color(),
            );
        }

        ui.interact(rect, self.id.with(self.rank), Sense::empty())
    }
}

pub struct Lake(Position);

impl Widget for Lake {
    fn ui(self, ui: &mut Ui) -> Response {
        let rect = ui.available_rect_before_wrap();

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::BLUE);

        ui.interact(rect, Id::new(("lake", self.0)), Sense::empty())
    }
}

pub struct SetupBoard<'a> {
    pieces: &'a mut HashMap<Position, Rank>,
}

impl SetupBoard<'_> {
    pub fn new(pieces: &mut HashMap<Position, Rank>) -> SetupBoard<'_> {
        SetupBoard { pieces }
    }
}

impl Widget for SetupBoard<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let id = Id::new("setup_board!!!");
        let space_size = 60.0;

        ui.take_available_space();
        let rect = ui.available_rect_before_wrap();

        // Row of Ranks to draw from.
        ui.horizontal(|ui| {
            let mut min = ui.cursor().min;
            for rank in Rank::iter() {
                let max = min + vec2(space_size, space_size);
                let max_rect = Rect::from_min_max(min, max);

                ui.add_enabled_ui(
                    self.pieces.values().filter(|r| **r == rank).count() < rank.placement_limit(),
                    |ui| {
                        ui.scope_builder(UiBuilder::default().max_rect(max_rect), |ui| {
                            ui.dnd_drag_source(
                                id.with(("rank_drag_source", rank)),
                                PositionOrRank::Rank(rank),
                                |ui| {
                                    ui.take_available_space();
                                    ui.add(Piece {
                                        id: Id::new(("draw_piece", rank)),
                                        rank: rank.to_string(),
                                        is_moved_enemy_piece: false,
                                        color: Color32::BLUE,
                                    });
                                },
                            );
                        });
                    },
                );

                min += vec2(64.0, 0.0);
            }
        });

        ui.separator();

        const CELL_SPACING: f32 = 4.0;
        ui.spacing_mut().item_spacing = Vec2::splat(CELL_SPACING);
        const FRAME_PADDING: f32 = 0.0;
        let frame = Frame::default().inner_margin(FRAME_PADDING);

        let mut origin = None;
        let mut destination = None;

        // Grid to place pieces into.
        Grid::new(id.with("grid")).show(ui, |ui| {
            for row in 0..4 {
                for col in 0..10 {
                    let position = Position(row, col);

                    let (_, dropped_payload) = ui.dnd_drop_zone::<PositionOrRank, _>(frame, |ui| {
                        ui.set_min_size(Vec2::splat(space_size));
                        ui.set_max_size(Vec2::splat(space_size));

                        if let Some(rank) = self.pieces.get(&position) {
                            ui.dnd_drag_source(
                                id.with(("piece_drag_source", position)),
                                PositionOrRank::Position(position),
                                |ui| {
                                    ui.take_available_space();
                                    ui.add(Piece {
                                        id: Id::new(("dest_setup_piece", rank, position)),
                                        rank: rank.to_string(),
                                        is_moved_enemy_piece: false,
                                        color: Color32::BLUE,
                                    });
                                },
                            );
                        }
                    });

                    if let Some(dropped_payload) = dropped_payload {
                        origin = Some(dropped_payload);
                        destination = Some(position);
                    }
                }
                ui.end_row();
            }
        });

        if let Some(origin) = origin
            && let Some(destination) = destination
        {
            match *origin {
                PositionOrRank::Rank(rank) => {
                    self.pieces.insert(destination, rank);
                }
                PositionOrRank::Position(position) => {
                    let rank = self.pieces.remove(&position).unwrap();
                    self.pieces.insert(destination, rank);
                }
            }
        }

        ui.interact(rect, Id::new("setup_board"), Sense::empty())
    }
}

enum PositionOrRank {
    Rank(Rank),
    Position(Position),
}
