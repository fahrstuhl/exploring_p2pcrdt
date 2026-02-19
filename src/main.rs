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

struct Peer {
    name: String,
    autocommit: AutoCommit,
    keypair: ed25519::Keypair,
    peer_state: HashMap<ed25519::PublicKey, sync::State>
}

// TODO: use libp2p chat to send messages
fn sync(peer1: &mut Peer, peer2: &mut Peer) -> Result<(), AutomergeError> {
    loop {
        let p2_on_p1_state = &mut peer2.peer_state.get_mut(&peer1.keypair.public()).unwrap();
        let p1_on_p2_state = &mut peer1.peer_state.get_mut(&peer2.keypair.public()).unwrap();

        let two_to_one = peer2.autocommit.sync().generate_sync_message(p2_on_p1_state);
        if let Some(message) = two_to_one.as_ref() {
            println!("two to one");
            peer1.autocommit.sync().receive_sync_message(p1_on_p2_state, message.clone())?;
        }

        let one_to_two = peer1.autocommit.sync().generate_sync_message(p1_on_p2_state);
        if let Some(message) = one_to_two.as_ref() {
            println!("one to two");
            peer2.autocommit.sync().receive_sync_message(p2_on_p1_state, message.clone())?;
        }
        if two_to_one.is_none() && one_to_two.is_none() {
            return Ok(())
        }
    }
}

fn load_peer(peername: &str) -> Result<Peer, Box<dyn error::Error>> {
    let keybytes = &mut std::fs::read(peername.to_string() + ".keypair")?;
    let autobytes = &mut std::fs::read(peername.to_string() + ".auto")?;
    let keypair = ed25519::Keypair::try_from_bytes(keybytes)?;
    let autocommit = AutoCommit::load(&autobytes)?;
    let peer_state = HashMap::new();
    Ok(Peer {
        name: peername.to_string(),
        autocommit,
        keypair,
        peer_state,
    })
}

fn create_peer(peername: &str) -> Result<Peer, Box<dyn error::Error>> {
    let keypair = ed25519::Keypair::generate();
    let keybytes = keypair.to_bytes();
    let mut autocommit = AutoCommit::new();
    let autobytes = autocommit.save();
    std::fs::write(peername.to_string() + ".keypair", keybytes)?;
    std::fs::write(peername.to_string() + ".auto", autobytes)?;
    let peer_state = HashMap::new();
    Ok(Peer {
        name: peername.to_string(),
        autocommit,
        keypair,
        peer_state,
    })
}

#[tokio::main]
async fn main() {
    let mut peer1 = load_peer("peer1").or_else(|_| create_peer("peer1")).unwrap();
    let mut peer2 = load_peer("peer2").or_else(|_| create_peer("peer2")).unwrap();
    // TODO: store and load state
    peer1.peer_state.insert(peer2.keypair.public(), sync::State::new());
    peer2.peer_state.insert(peer1.keypair.public(), sync::State::new());

    let quote = Quote {
        text: "glimmers".into()
    };
    match reconcile(&mut peer1.autocommit, &quote){
        Ok(_) => {},
        Err(e) => panic!("{e:?}"),
    };

    let quote: Quote = hydrate(&peer1.autocommit).unwrap();
    println!("Initial quote: {:?}", quote);

    sync(&mut peer1, &mut peer2).unwrap();

    let mut quote2: Quote = hydrate(&peer2.autocommit).unwrap();
    println!("Peer 2 received quote: {:?}", quote2);

    let m_index = quote2.text.as_str().char_indices().nth(3).unwrap().0;
    quote2.text.splice(m_index, 2, "tt");
    reconcile(&mut peer2.autocommit, quote2).unwrap();

    let mut quote: Quote = hydrate(&peer1.autocommit).unwrap();
    quote.text.splice(0, 0, "All that ");
    let end_index = quote.text.as_str().char_indices().last().unwrap().0;
    quote.text.splice(end_index + 1, 0, " is not gold");
    reconcile(&mut peer1.autocommit, &quote).unwrap();
    sync(&mut peer1, &mut peer2).unwrap();

    let quote: Quote = hydrate(&peer1.autocommit).unwrap();
    println!("Peer 1 received Quote edited by both: {:?}", quote);
}
