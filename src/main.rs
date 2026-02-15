use autosurgeon::{Reconcile, Hydrate, Text, hydrate, reconcile};
use automerge::{sync::{self, SyncDoc}};
#[derive(Debug, Reconcile, Hydrate)]
struct Quote {
    text: Text,
}

fn main() {
    let mut peer1 = automerge::AutoCommit::new();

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
    let mut peer2 = automerge::AutoCommit::new();
    let mut peer2_state = sync::State::new();
    loop {
        let two_to_one = peer2.sync().generate_sync_message(&mut peer2_state);
        if let Some(message) = two_to_one.as_ref() {
            println!("two to one");
            peer1.sync().receive_sync_message(&mut peer1_state, message.clone()).unwrap();
        }
        let one_to_two = peer1.sync().generate_sync_message(&mut peer1_state);
        if let Some(message) = one_to_two.as_ref() {
            println!("one to two");
            peer2.sync().receive_sync_message(&mut peer2_state, message.clone()).unwrap();
        }
        if two_to_one.is_none() && one_to_two.is_none() {
            break;
        }
    }
    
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
    loop {
        let two_to_one = peer2.sync().generate_sync_message(&mut peer2_state);
        if let Some(message) = two_to_one.as_ref() {
            println!("two to one");
            peer1.sync().receive_sync_message(&mut peer1_state, message.clone()).unwrap();
        }
        let one_to_two = peer1.sync().generate_sync_message(&mut peer1_state);
        if let Some(message) = one_to_two.as_ref() {
            println!("one to two");
            peer2.sync().receive_sync_message(&mut peer2_state, message.clone()).unwrap();
        }
        if two_to_one.is_none() && one_to_two.is_none() {
            break;
        }
    }

    let quote: Quote = hydrate(&peer1).unwrap();
    println!("Peer 1 received Quote edited by both: {:?}", quote);
}
