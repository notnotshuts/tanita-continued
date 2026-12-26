use serde::Deserialize;
use std::{io, path::Path, time::Duration};
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("configuration I/O: {0}")]
    Io(#[from] io::Error),
    #[error("configuration syntax: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("tick_hz must be between 1 and 1000")]
    Rate,
    #[error("application: {0}")]
    App(String),
}
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Deserialize, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub tick_hz: u32,
    pub ticks: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            tick_hz: 60,
            ticks: 60,
        }
    }
}
impl Config {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        Ok(toml::from_str(&std::fs::read_to_string(path)?)?)
    }
    pub fn step(&self) -> Result<Duration> {
        if !(1..=1000).contains(&self.tick_hz) {
            return Err(Error::Rate);
        }
        Ok(Duration::from_secs(1) / self.tick_hz)
    }
}
pub trait Application {
    fn init(&mut self) -> Result<()>;
    fn update(&mut self, step: Duration) -> Result<()>;
    fn shutdown(&mut self);
}
pub fn run(config: &Config, app: &mut impl Application) -> Result<()> {
    let step = config.step()?;
    log::info!("starting at {} Hz", config.tick_hz);
    app.init()?;
    let result = (0..config.ticks).try_for_each(|_| app.update(step));
    app.shutdown();
    log::info!("stopped");
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config() {
        assert!(toml::from_str::<Config>("typo=1").is_err());
        assert!(matches!(
            toml::from_str::<Config>("tick_hz=0").unwrap().step(),
            Err(Error::Rate)
        ));
    }
    #[test]
    fn cleanup_on_error() {
        struct Test(String);
        impl Application for Test {
            fn init(&mut self) -> Result<()> {
                self.0.push('i');
                Ok(())
            }
            fn update(&mut self, _: Duration) -> Result<()> {
                self.0.push('u');
                Err(Error::App("test".into()))
            }
            fn shutdown(&mut self) {
                self.0.push('s')
            }
        }
        let mut app = Test(String::new());
        assert!(run(&Config::default(), &mut app).is_err());
        assert_eq!(app.0, "ius");
    }
}
