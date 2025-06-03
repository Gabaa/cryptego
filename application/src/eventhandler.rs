use ggez::{
    event::EventHandler,
    graphics::{Canvas, Color},
    Context, GameResult,
};

type State = crate::state::GameState<crate::conn::ProtocolConnectionImpl>;

pub struct GameEventHandler {
    state: State,
}

impl GameEventHandler {
    pub fn new(state: State, _ctx: &mut Context) -> GameEventHandler {
        GameEventHandler { state }
    }
}

impl EventHandler for GameEventHandler {
    fn update(&mut self, _ctx: &mut Context) -> GameResult<()> {
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult<()> {
        let canvas = Canvas::from_frame(ctx, Color::from_rgb(255, 116, 0));

        canvas.finish(ctx)
    }
}
