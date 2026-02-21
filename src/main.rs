use core::error;
use std::collections::HashMap;

use libp2p::identity::ed25519::{self};
use tokio::{self};
use autosurgeon::{Reconcile, Hydrate, Text, hydrate, reconcile};
use automerge::{AutoCommit, AutomergeError, sync::{self, SyncDoc}};
#[derive(Debug, Reconcile, Hydrate)]
struct Quote {
    text: Text,
}

#[derive(Debug)]
struct LocalPeer {
    name: String,
    autocommit: AutoCommit,
    keypair: ed25519::Keypair,
    remotes: HashMap<String, RemotePeer>
}

#[derive(Debug)]
struct RemotePeer {
    name: String,
    public_key: ed25519::PublicKey,
    state: sync::State,
}

// TODO: use libp2p chat to send messages
impl LocalPeer {
    fn load_from_file(peername: &str) -> Result<Self, Box<dyn error::Error>> {
        let keybytes = &mut std::fs::read(peername.to_string() + ".keypair")?;
        let autobytes = &mut std::fs::read(peername.to_string() + ".auto")?;
        let keypair = ed25519::Keypair::try_from_bytes(keybytes)?;
        let autocommit = AutoCommit::load(&autobytes)?;
        let remotes = HashMap::new();
        Ok(LocalPeer {
            name: peername.to_string(),
            autocommit,
            keypair,
            remotes,
        })
    }

    fn store(&mut self) -> Result<(), Box<dyn error::Error>> {
        let keybytes = self.keypair.to_bytes();
        let autobytes = self.autocommit.save();
        std::fs::write(self.name.to_string() + ".keypair", keybytes)?;
        std::fs::write(self.name.to_string() + ".auto", autobytes)?;
        Ok(())
    }

    fn new(peername: &str) -> Result<Self, Box<dyn error::Error>> {
        let keypair = ed25519::Keypair::generate();
        let autocommit = AutoCommit::new();
        let remotes = HashMap::new();
        let mut local_peer = LocalPeer {
            name: peername.to_string(),
            autocommit,
            keypair,
            remotes,
        };
        local_peer.store()?;
        Ok(local_peer)
    }

    fn generate_sync_message(&mut self, peer_name: &str) -> Result<Option<sync::Message>, Box<dyn error::Error>> {
        let remote = self.remotes.get_mut(peer_name).ok_or("RemoteNotFound")?;
        Ok(self.autocommit.sync().generate_sync_message(&mut remote.state))
    }

    fn receive_sync_message(&mut self, peer_name: &str, msg: &sync::Message) -> Result<(), Box<dyn error::Error>> {
        let remote = self.remotes.get_mut(peer_name).ok_or("RemoteNotFound")?;
        println!("{} received message on state {:?}", self.name, remote.state);
        self.autocommit.sync().receive_sync_message(&mut remote.state, msg.clone())?;
        remote.store()?;
        self.store()?;
        Ok(())
    }
}

impl RemotePeer {
    fn load_from_file(name: &str) -> Result<Self, Box<dyn error::Error>> {
        let pubkeybytes = &mut std::fs::read(name.to_string() + ".pub")?;
        let statebytes = &mut std::fs::read(name.to_string() + ".state")?;
        let public_key = ed25519::PublicKey::try_from_bytes(pubkeybytes)?;
        let state = sync::State::decode(statebytes)?;
        Ok(Self { name: name.to_string(), public_key, state })
    }
    
    fn store(&self) -> Result<(), Box<dyn error::Error>> {
        let pubkeybytes = self.public_key.to_bytes();
        let statebytes = self.state.encode();
        std::fs::write(self.name.to_string() + ".pub", pubkeybytes)?;
        std::fs::write(self.name.to_string() + ".state", statebytes)?;
        Ok(())
    }
}

fn sync(peer1: &mut LocalPeer, peer2: &mut LocalPeer) -> Result<(), Box<dyn error::Error>> {
    loop {
        let two_to_one = peer2.generate_sync_message(&peer1.name)?;
        if let Some(message) = two_to_one.as_ref() {
            peer1.receive_sync_message(&peer2.name, &message)?;
        }
        let one_to_two = peer1.generate_sync_message(&peer2.name)?;
        if let Some(message) = one_to_two.as_ref() {
            peer2.receive_sync_message(&peer1.name, &message)?;
        }
        if two_to_one.is_none() && one_to_two.is_none() {
            break;
        }
    }
    Ok(())
}


#[tokio::main]
async fn main() {
    let mut peer1 = LocalPeer::load_from_file("peer1").or_else(|_| LocalPeer::new("peer1")).unwrap();
    let remote1 = RemotePeer::load_from_file(&peer1.name).unwrap_or(RemotePeer { name: peer1.name.clone(), public_key: peer1.keypair.public(), state: sync::State::new() });

    let mut peer2 = LocalPeer::load_from_file("peer2").or_else(|_| LocalPeer::new("peer2")).unwrap();
    let remote2 = RemotePeer::load_from_file(&peer2.name).unwrap_or(RemotePeer { name: peer2.name.clone(), public_key: peer2.keypair.public(), state: sync::State::new() });

    peer1.remotes.insert(remote2.name.clone(), remote2);
    peer2.remotes.insert(remote1.name.clone(), remote1);

    let quote = Quote {
        text: "glimmers".into()
    };
    reconcile(&mut peer1.autocommit, &quote).unwrap();
    peer1.store().unwrap();
    let quote: Quote = hydrate(&peer1.autocommit).unwrap();
    println!("Initial quote: {:?}", quote);

    sync(&mut peer1, &mut peer2).unwrap();

    let mut peer1 = LocalPeer::load_from_file("peer1").unwrap();
    let remote1 = RemotePeer::load_from_file(&peer1.name).unwrap();

    let mut peer2 = LocalPeer::load_from_file("peer2").unwrap();
    let remote2 = RemotePeer::load_from_file(&peer2.name).unwrap();

    peer1.remotes.insert(remote2.name.clone(), remote2);
    peer2.remotes.insert(remote1.name.clone(), remote1);

    let mut quote2: Quote = hydrate(&peer2.autocommit).unwrap();
    println!("Peer 2 received quote: {:?}", quote2);

    let m_index = quote2.text.as_str().char_indices().nth(3).unwrap().0;
    quote2.text.splice(m_index, 2, "tt");
    reconcile(&mut peer2.autocommit, quote2).unwrap();
    peer2.store().unwrap();

    let mut quote: Quote = hydrate(&peer1.autocommit).unwrap();
    quote.text.splice(0, 0, "All that ");
    let end_index = quote.text.as_str().char_indices().last().unwrap().0;
    quote.text.splice(end_index + 1, 0, " is not gold");
    reconcile(&mut peer1.autocommit, &quote).unwrap();
    peer1.store().unwrap();
    sync(&mut peer1, &mut peer2).unwrap();

    let quote: Quote = hydrate(&peer1.autocommit).unwrap();
    println!("Peer 1 received Quote edited by both: {:?}", quote);
}
