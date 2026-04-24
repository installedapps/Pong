use color_eyre::eyre::Result;
use ratatui::{
    crossterm::event::{self, Event, KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    prelude::Stylize,
    style::{Color, Style},
    widgets::{Block, Paragraph},
    DefaultTerminal, Frame,
};
use std::time::Duration;

// ── Constants ────────────────────────────────────────────────────────────────

const PADDLE_HEIGHT: u16 = 5;
const PADDLE_MARGIN: u16 = 2;
const PADDLE_STEP: u16 = 2;
const BALL_SPEED_X: f32 = 0.8;
const BALL_SPEED_Y: f32 = 0.6;
const TICK_MS: u64 = 30;
const AI_MOVE_EVERY_N_TICKS: u64 = 3;

// ── Ball ─────────────────────────────────────────────────────────────────────

struct Ball {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
}

impl Ball {
    fn new(x: f32, y: f32) -> Self {
        Self { x, y, dx: BALL_SPEED_X, dy: BALL_SPEED_Y }
    }

    /// Resets position to the given centre and reverses horizontal direction.
    fn reset(&mut self, cx: f32, cy: f32) {
        self.x = cx;
        self.y = cy;
        self.dx = -self.dx;
    }

    fn col(&self) -> u16 {
        self.x.round() as u16
    }

    fn row(&self) -> u16 {
        self.y.round() as u16
    }
}

// ── Scores ───────────────────────────────────────────────────────────────────

#[derive(Default)]
struct Scores {
    player: u16,
    ai: u16,
}

// ── AI controller ────────────────────────────────────────────────────────────

#[derive(Default)]
struct Ai {
    tick: u64,
}

impl Ai {
    /// Moves the AI paddle toward the ball, lagging by only acting every N ticks.
    fn update(&mut self, paddle_y: &mut u16, ball: &Ball, max_y: u16) {
        self.tick += 1;
        if self.tick % AI_MOVE_EVERY_N_TICKS != 0 {
            return;
        }

        let center = *paddle_y + PADDLE_HEIGHT / 2;
        let ball_row = ball.row();

        if ball_row < center && *paddle_y > 0 {
            *paddle_y -= 1;
        } else if ball_row > center && *paddle_y < max_y {
            *paddle_y += 1;
        }
    }
}

// ── App ───────────────────────────────────────────────────────────────────────

struct App {
    player_y: u16,
    ai_y: u16,
    ball: Ball,
    scores: Scores,
    ai: Ai,
    game_area: Rect,
    exit: bool,
}

impl App {
    fn new() -> Self {
        Self {
            player_y: 2,
            ai_y: 2,
            ball: Ball::new(20.0, 6.0),
            scores: Scores::default(),
            ai: Ai::default(),
            game_area: Rect::default(),
            exit: false,
        }
    }

    fn run(&mut self, mut terminal: DefaultTerminal) -> Result<()> {
        while !self.exit {
            let area = terminal.draw(|frame| self.render(frame))?.area;
            self.game_area = game_area_from(area);

            if event::poll(Duration::from_millis(TICK_MS))? {
                if let Event::Key(key) = event::read()? {
                    self.handle_key(key);
                }
            }

            self.update();
        }
        Ok(())
    }

    // ── Update ────────────────────────────────────────────────────────────────

    fn update(&mut self) {
        let ga = self.game_area;
        if ga.width < 10 || ga.height < 5 {
            return;
        }

        let max_paddle_y = ga.height.saturating_sub(PADDLE_HEIGHT);
        self.update_ball(ga);
        self.ai.update(&mut self.ai_y, &self.ball, max_paddle_y);
    }

    fn update_ball(&mut self, ga: Rect) {
        self.ball.x += self.ball.dx;
        self.ball.y += self.ball.dy;
        self.bounce_vertical(ga);
        self.handle_horizontal(ga);
    }

    fn bounce_vertical(&mut self, ga: Rect) {
        let max_y = ga.height.saturating_sub(1) as f32;
        if self.ball.y < 0.0 {
            self.ball.y = 0.0;
            self.ball.dy = self.ball.dy.abs();
        } else if self.ball.y >= max_y {
            self.ball.y = max_y;
            self.ball.dy = -self.ball.dy.abs();
        }
    }

    fn handle_horizontal(&mut self, ga: Rect) {
        let col = self.ball.col();
        let row = self.ball.row();
        let lx = left_paddle_x();
        let rx = right_paddle_x(ga);

        if col <= lx {
            if hits_paddle(row, self.player_y) {
                self.ball.x = (lx + 1) as f32;
                self.ball.dx = self.ball.dx.abs();
            } else if col == 0 {
                self.scores.ai += 1;
                self.reset_ball(ga);
            }
        } else if col >= rx {
            if hits_paddle(row, self.ai_y) {
                self.ball.x = (rx - 1) as f32;
                self.ball.dx = -self.ball.dx.abs();
            } else if col >= ga.width {
                self.scores.player += 1;
                self.reset_ball(ga);
            }
        }
    }

    fn reset_ball(&mut self, ga: Rect) {
        self.ball.reset(ga.width as f32 / 2.0, ga.height as f32 / 2.0);
    }

    // ── Input ─────────────────────────────────────────────────────────────────

    fn handle_key(&mut self, key: KeyEvent) {
        let max_y = self.game_area.height.saturating_sub(PADDLE_HEIGHT);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.exit = true,
            KeyCode::Char('k') | KeyCode::Up => {
                self.player_y = self.player_y.saturating_sub(PADDLE_STEP);
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.player_y = (self.player_y + PADDLE_STEP).min(max_y);
            }
            _ => {}
        }
    }

    // ── Render ────────────────────────────────────────────────────────────────

    fn render(&self, frame: &mut Frame) {
        let area = frame.area();
        let [header, main] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)])
            .spacing(1)
            .areas(area);

        let score = format!("{}  :  {}", self.scores.player, self.scores.ai);
        frame.render_widget(Paragraph::new(score).centered(), header);
        frame.render_widget(
            Paragraph::new("q: quit | k/j: move").right_aligned().dark_gray(),
            header,
        );
        frame.render_widget(
            Block::bordered().border_style(Style::new().fg(Color::White)),
            main,
        );

        let ga = game_area_from(area);
        if ga.width < 2 || ga.height < 2 {
            return;
        }

        render_midfield(frame, ga);
        render_paddle(frame, ga.x + left_paddle_x(), ga.y + self.player_y, Color::Blue);
        render_paddle(frame, ga.x + right_paddle_x(ga), ga.y + self.ai_y, Color::Red);
        render_ball(frame, &self.ball, ga);
    }
}

// ── Free functions ────────────────────────────────────────────────────────────

/// Derives the inner play area from the full terminal area.
fn game_area_from(area: Rect) -> Rect {
    let [_, main] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)])
        .spacing(1)
        .areas(area);
    Rect {
        x: main.x + 1,
        y: main.y + 1,
        width: main.width.saturating_sub(2),
        height: main.height.saturating_sub(2),
    }
}

fn left_paddle_x() -> u16 {
    PADDLE_MARGIN
}

fn right_paddle_x(ga: Rect) -> u16 {
    ga.width.saturating_sub(PADDLE_MARGIN + 1)
}

fn hits_paddle(ball_row: u16, paddle_y: u16) -> bool {
    ball_row >= paddle_y && ball_row < paddle_y + PADDLE_HEIGHT
}

fn render_midfield(frame: &mut Frame, ga: Rect) {
    let mid_x = ga.x + ga.width / 2;
    for y in (0..ga.height).step_by(2) {
        frame.render_widget(
            Paragraph::new("│").dark_gray(),
            Rect::new(mid_x, ga.y + y, 1, 1),
        );
    }
}

fn render_paddle(frame: &mut Frame, x: u16, y: u16, color: Color) {
    frame.render_widget(Block::new().bg(color), Rect::new(x, y, 1, PADDLE_HEIGHT));
}

fn render_ball(frame: &mut Frame, ball: &Ball, ga: Rect) {
    let (col, row) = (ball.col(), ball.row());
    if col < ga.width && row < ga.height {
        frame.render_widget(
            Paragraph::new("●").yellow(),
            Rect::new(ga.x + col, ga.y + row, 1, 1),
        );
    }
}

// ── Entry point ───────────────────────────────────────────────────────────────

fn main() -> Result<()> {
    color_eyre::install()?;
    let terminal = ratatui::init();
    let result = App::new().run(terminal);
    ratatui::restore();
    result
}
