use resources::{Archive, Id, Loader, hash, points};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let archive = Archive::open("crates/resources/tests/data")?;
    let loader = Loader::new(archive, 4 << 20)?;
    let id = Id {
        directory: hash("Forest"),
        frame: Some(1),
        kind: 4,
    };
    let ticket = loader.request(id)?;
    let data = ticket.recv()??;
    assert_eq!(points(&data)?.len(), 3);
    Ok(())
}
