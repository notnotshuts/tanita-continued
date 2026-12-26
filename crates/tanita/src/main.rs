use runtime::{Application, Config, Result};
use std::time::Duration;
#[derive(Default)]
struct Clock(Duration);
impl Application for Clock {
    fn init(&mut self) -> Result<()> {
        self.0 = Duration::ZERO;
        Ok(())
    }
    fn update(&mut self, dt: Duration) -> Result<()> {
        self.0 += dt;
        Ok(())
    }
    fn shutdown(&mut self) {
        println!("simulated {:.6} s", self.0.as_secs_f64())
    }
}
fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let config = std::env::args_os()
        .nth(1)
        .map(Config::load)
        .transpose()?
        .unwrap_or_default();
    runtime::run(&config, &mut Clock::default())
}
