use autosurgeon::{Reconcile, Hydrate, Text, hydrate, reconcile};
use automerge::{AutoCommit, AutomergeError, sync::{self, SyncDoc}};
#[derive(Debug, Reconcile, Hydrate)]
struct Quote {
    text: Text,
}

fn sync(peer1: &mut AutoCommit, peer2: &mut AutoCommit, peer1_state: &mut automerge::sync::State, peer2_state: &mut automerge::sync::State) -> Result<(), AutomergeError> {
    loop {
        let two_to_one = peer2.sync().generate_sync_message(peer2_state);
        if let Some(message) = two_to_one.as_ref() {
            println!("two to one");
            peer1.sync().receive_sync_message(peer1_state, message.clone())?;
        }
        let one_to_two = peer1.sync().generate_sync_message(peer1_state);
        if let Some(message) = one_to_two.as_ref() {
            println!("one to two");
            peer2.sync().receive_sync_message(peer2_state, message.clone())?;
        }
        if two_to_one.is_none() && one_to_two.is_none() {
            return Ok(())
        }
    }
}

fn main() {
    let mut peer1 = AutoCommit::new();

    let quote = Quote {
        text: "glimmers".into()
    };
    match reconcile(&mut peer1, &quote){
        Ok(_) => {},
        Err(e) => panic!("{e:?}"),
    };

    let quote: Quote = hydrate(&peer1).unwrap();
    println!("Initial quote: {:?}", quote);

    // Create a state to track our sync with peer2
    let mut peer1_state = sync::State::new();
    let mut peer2 = AutoCommit::new();
    let mut peer2_state = sync::State::new();

    sync(&mut peer1, &mut peer2, &mut peer1_state, &mut peer2_state).unwrap();
    
    let mut quote2: Quote = hydrate(&peer2).unwrap();
    println!("Peer 2 received quote: {:?}", quote2);

    let m_index = quote2.text.as_str().char_indices().nth(3).unwrap().0;
    quote2.text.splice(m_index, 2, "tt");
    reconcile(&mut peer2, quote2).unwrap();

    let mut quote: Quote = hydrate(&peer1).unwrap();
    quote.text.splice(0, 0, "All that ");
    let end_index = quote.text.as_str().char_indices().last().unwrap().0;
    quote.text.splice(end_index + 1, 0, " is not gold");
    reconcile(&mut peer1, &quote).unwrap();
    sync(&mut peer1, &mut peer2, &mut peer1_state, &mut peer2_state).unwrap();

    let quote: Quote = hydrate(&peer1).unwrap();
    println!("Peer 1 received Quote edited by both: {:?}", quote);
}
