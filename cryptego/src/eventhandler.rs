use ggegui::{egui, Gui};
use ggez::{
    event::EventHandler,
    graphics::{Canvas, Color, DrawParam},
    Context, GameResult,
};

pub struct GameEventHandler {
    gui: Gui,
}

impl GameEventHandler {
    pub fn new(ctx: &mut Context) -> GameEventHandler {
        GameEventHandler { gui: Gui::new(ctx) }
    }
}

impl EventHandler for GameEventHandler {
    fn update(&mut self, ctx: &mut Context) -> GameResult<()> {
        let gui_ctx = self.gui.ctx();

        egui::Window::new("UI").show(&gui_ctx, |ui| {
            ui.label("Hello, World!");
            if ui.button("Quit").clicked() {
                ctx.request_quit();
            }
        });

        self.gui.update(ctx);

        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult<()> {
        let mut canvas = Canvas::from_frame(ctx, Color::from_rgb(255, 116, 0));

        canvas.draw(&self.gui, DrawParam::default().dest(ggez::glam::Vec2::ZERO));

        canvas.finish(ctx)
    }
}
