use mdns_sd::{Receiver, ServiceDaemon, ServiceEvent};
use std::{
    io,
    net::{IpAddr, TcpListener},
};

pub struct Discovery {
    daemon: ServiceDaemon,
    events: Receiver<ServiceEvent>,
}

impl Discovery {
    pub fn start() -> Result<Self, mdns_sd::Error> {
        let daemon = ServiceDaemon::new()?;
        let events = match daemon.browse("_mobsync._tcp.local.") {
            Ok(events) => events,
            Err(error) => {
                let _ = daemon.shutdown();
                return Err(error);
            }
        };
        Ok(Self { daemon, events })
    }

    pub fn drain_hints(&self) -> usize {
        self.events
            .try_iter()
            .filter(|event| matches!(event, ServiceEvent::ServiceResolved(_)))
            .count()
    }
}

impl Drop for Discovery {
    fn drop(&mut self) {
        let _ = self.daemon.stop_browse("_mobsync._tcp.local.");
        let _ = self.daemon.shutdown();
    }
}

/// Reserved for the pairing phase. Never accept application data on this socket
/// until the authenticated session implementation is available.
#[allow(dead_code)]
pub fn bind_listener(interface: IpAddr) -> io::Result<TcpListener> {
    let listener = TcpListener::bind((interface, 0))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}
