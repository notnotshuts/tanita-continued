use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    path::Path,
};
pub type Point = [f32; 2];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub pos: Point,
    pub radius: f32,
    pub color: [u8; 3],
    pub sprite: Option<String>,
    pub region: Vec<Point>,
    pub path: Vec<Point>,
    pub seconds: f32,
}
impl Item {
    pub fn new(i: usize, pos: Point) -> Self {
        Self {
            name: format!("Объект {i}"),
            pos,
            radius: 28.,
            color: [255, 183, 99],
            sprite: None,
            region: vec![],
            path: vec![],
            seconds: 4.,
        }
    }
    pub fn at(&self, time: f32) -> Point {
        if self.path.is_empty() {
            return self.pos;
        }
        let f = (time / self.seconds).rem_euclid(1.) * (self.path.len() + 1) as f32;
        let i = (f.floor() as usize).min(self.path.len());
        let a = if i == 0 { self.pos } else { self.path[i - 1] };
        let b = self.path.get(i).copied().unwrap_or(self.pos);
        std::array::from_fn(|j| a[j] + (b[j] - a[j]) * f.fract())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub items: Vec<Item>,
}
impl Scene {
    pub fn validate(&self) -> io::Result<()> {
        if self.items.len() > 1024
            || self.items.iter().any(|o| {
                !(1.0..=500.).contains(&o.radius)
                    || !(0.1..=600.).contains(&o.seconds)
                    || o.path.len() + o.region.len() > 4096
                    || o.name.len() > 512
                    || o.path
                        .iter()
                        .chain(&o.region)
                        .chain([&o.pos])
                        .flatten()
                        .any(|x| !x.is_finite() || x.abs() > 1e5)
            })
        {
            return Err(io::Error::other("Проверьте размер и координаты объектов"));
        }
        Ok(())
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        let bytes = resources::direct(path)?;
        let scene: Self = serde_json::from_slice(&bytes)?;
        scene.validate()?;
        Ok(scene)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.validate()?;
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
        serde_json::to_writer_pretty(&mut tmp, self)?;
        tmp.flush()?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("test.json");
        let mut o = Item::new(1, [0., 0.]);
        o.path.push([200., 100.]);
        o.region = vec![[0., 0.], [1., 0.], [1., 1.]];
        assert_eq!(o.at(1.), [100., 50.]);
        assert_eq!(o.at(4.), o.pos);
        let mut s = Scene { items: vec![o] };
        s.save(&file).unwrap();
        assert_eq!(s, Scene::read(&file).unwrap());
        s.items[0].seconds = 0.;
        assert!(s.save(&file).is_err());
        assert!(Scene::read(&file).is_ok());
    }
}
