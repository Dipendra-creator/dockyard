//! Background workers. All Docker I/O happens on plain OS threads and results
//! are sent to the UI thread through an unbounded channel as `Msg`s.

use crate::app::{Msg, NotifyKind, RefreshSet};
use crate::docker::{CancelToken, Docker};
use futures::channel::mpsc::UnboundedSender;
use std::time::Duration;

pub type Tx = UnboundedSender<Msg>;

pub fn spawn(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name("docker-worker".into())
        .stack_size(512 * 1024)
        .spawn(f);
}

pub fn send(tx: &Tx, msg: Msg) {
    let _ = tx.unbounded_send(msg);
}

pub fn notify(tx: &Tx, kind: NotifyKind, text: impl Into<String>) {
    send(tx, Msg::Notify(kind, text.into()));
}

/// Keeps a connection to the engine alive: pings until reachable, loads all
/// data, then follows the events stream. Reconnects automatically.
pub fn supervisor(docker: Docker, tx: Tx, stop: CancelToken) {
    spawn(move || loop {
        if tx.is_closed() || stop.is_cancelled() {
            return;
        }
        match docker.ping() {
            Ok(()) => {
                send(&tx, Msg::Engine(true, String::new()));
                refresh(&docker, &tx, RefreshSet::all());
                let etx = tx.clone();
                let res = docker.stream_events(&stop, 7 * 86400, |ev| send(&etx, Msg::Event(ev)));
                if stop.is_cancelled() {
                    return;
                }
                if docker.ping().is_err() {
                    let err = res
                        .err()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "The Docker engine stopped".into());
                    send(&tx, Msg::Engine(false, err));
                }
                std::thread::sleep(Duration::from_millis(800));
            }
            Err(e) => {
                send(&tx, Msg::Engine(false, e.to_string()));
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    });
}

/// Fetches the requested resources in parallel.
pub fn refresh(docker: &Docker, tx: &Tx, what: RefreshSet) {
    if what.containers {
        let (d, tx) = (docker.clone(), tx.clone());
        spawn(move || match d.containers() {
            Ok(list) => send(&tx, Msg::Containers(list)),
            Err(e) => send(&tx, Msg::LoadError(format!("containers: {e}"))),
        });
    }
    if what.images {
        let (d, tx) = (docker.clone(), tx.clone());
        spawn(move || match d.images() {
            Ok(list) => send(&tx, Msg::Images(list)),
            Err(e) => send(&tx, Msg::LoadError(format!("images: {e}"))),
        });
    }
    if what.volumes {
        let (d, tx) = (docker.clone(), tx.clone());
        spawn(move || match d.volumes() {
            Ok(list) => send(&tx, Msg::Volumes(list)),
            Err(e) => send(&tx, Msg::LoadError(format!("volumes: {e}"))),
        });
    }
    if what.networks {
        let (d, tx) = (docker.clone(), tx.clone());
        spawn(move || match d.networks() {
            Ok(list) => send(&tx, Msg::Networks(list)),
            Err(e) => send(&tx, Msg::LoadError(format!("networks: {e}"))),
        });
    }
    if what.info {
        let (d, tx) = (docker.clone(), tx.clone());
        spawn(move || {
            if let Ok(info) = d.info() {
                send(&tx, Msg::Info(info));
            }
            if let Ok(v) = d.version() {
                send(&tx, Msg::Version(v));
            }
        });
    }
    if what.df {
        let (d, tx) = (docker.clone(), tx.clone());
        spawn(move || {
            if let Ok(df) = d.disk_usage() {
                send(&tx, Msg::Df(df));
            }
        });
    }
}
