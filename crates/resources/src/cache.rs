use super::*;
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
};
pub type Ticket = Receiver<Result<Arc<[u8]>>>;
type Request = (Id, SyncSender<Result<Arc<[u8]>>>);
pub struct Loader(SyncSender<Request>);
impl Loader {
    pub fn new(archive: Archive, budget: usize) -> Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<Request>(32);
        std::thread::Builder::new()
            .name("tanita-assets".into())
            .spawn(move || {
                let mut cache: VecDeque<(Id, Arc<[u8]>)> = VecDeque::new();
                let mut used = 0;
                for (id, reply) in rx {
                    let result = if let Some(i) = cache.iter().position(|v| v.0 == id) {
                        let item = cache.remove(i).unwrap();
                        let data = item.1.clone();
                        cache.push_back(item);
                        Ok(data)
                    } else {
                        archive.load(id).map(|bytes| {
                            let data: Arc<[u8]> = bytes.into();
                            if data.len() <= budget {
                                while used > budget - data.len() || cache.len() >= 4096 {
                                    used -= cache.pop_front().unwrap().1.len()
                                }
                                used += data.len();
                                cache.push_back((id, data.clone()));
                            }
                            data
                        })
                    };
                    let _ = reply.send(result);
                }
            })?;
        Ok(Self(tx))
    }
    pub fn request(&self, id: Id) -> Result<Ticket> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.0.try_send((id, tx)).map_err(|e| {
            Error::from(match e {
                TrySendError::Full(_) => ErrorKind::WouldBlock,
                TrySendError::Disconnected(_) => ErrorKind::BrokenPipe,
            })
        })?;
        Ok(rx)
    }
}
