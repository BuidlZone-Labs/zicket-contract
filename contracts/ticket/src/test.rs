use super::*;
use crate::storage::DataKey;
use crate::types::{Ticket, TicketStatus};
use soroban_sdk::{
    testutils::{Address as _, Events as _},
    vec, Address, Env, Symbol, TryFromVal, TryIntoVal, Val,
};
fn setup_test_ticket(
    env: &Env,
    contract_id: &Address,
    organizer: &Address,
    owner: &Address,
    ticket_id: u64,
    status: TicketStatus,
) {
    setup_test_ticket_with_transferable(
        env,
        contract_id,
        organizer,
        owner,
        ticket_id,
        status,
        true,
    );
}
fn setup_test_ticket_with_transferable(
    env: &Env,
    contract_id: &Address,
    organizer: &Address,
    owner: &Address,
    ticket_id: u64,
    status: TicketStatus,
    is_transferable: bool,
) {
    let ticket = Ticket {
        ticket_id,
        event_id: Symbol::new(env, "event_1"),
        organizer: organizer.clone(),
        owner: owner.clone(),
        issued_at: 123456,
        status,
        is_transferable,
        is_used: false,
    };

    env.as_contract(contract_id, || {
        env.storage()
            .persistent()
            .set(&DataKey::Ticket(ticket_id), &ticket);
        // Use map-based indexing
        storage::add_owner_ticket(env, owner, ticket_id);
    });
}

#[test]
fn test_happy_path_transfer() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);
    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );
    client.transfer_ticket(&alice, &bob, &1);
    let bob_tickets = client.get_tickets_by_owner(&bob);
    assert_eq!(bob_tickets, vec![&env, 1]);
    let alice_tickets = client.get_tickets_by_owner(&alice);
    assert_eq!(alice_tickets, vec![&env]);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #403)")]
fn test_transfer_used_ticket() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);
    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Used,
    );
    client.transfer_ticket(&alice, &bob, &1);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #403)")]
fn test_transfer_cancelled_ticket() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);
    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Cancelled,
    );

    client.transfer_ticket(&alice, &bob, &1);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #404)")]
fn test_transfer_to_self() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let organizer = Address::generate(&env);

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );

    client.transfer_ticket(&alice, &alice, &1);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #11)")]
fn test_unauthorized_transfer() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let charlie = Address::generate(&env);
    let organizer = Address::generate(&env);

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );
    client.transfer_ticket(&bob, &charlie, &1);
}

#[test]
fn test_chain_transfer() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let charlie = Address::generate(&env);
    let organizer = Address::generate(&env);

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );

    client.transfer_ticket(&alice, &bob, &1);
    client.transfer_ticket(&bob, &charlie, &1);

    assert_eq!(client.get_tickets_by_owner(&alice), vec![&env]);
    assert_eq!(client.get_tickets_by_owner(&bob), vec![&env]);
    assert_eq!(client.get_tickets_by_owner(&charlie), vec![&env, 1]);
}

#[test]
fn test_use_ticket_happy_path() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let ticket_id = 1;

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &owner,
        ticket_id,
        TicketStatus::Valid,
    );
    client.use_ticket(&organizer, &owner, &ticket_id);
    let ticket: Ticket = env.as_contract(&contract_id, || {
        env.storage()
            .persistent()
            .get(&DataKey::Ticket(ticket_id))
            .expect("ticket should exist")
    });
    assert_eq!(ticket.status, TicketStatus::Used);
    assert!(ticket.is_used);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #43)")]
fn test_use_ticket_double_checkin() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let ticket_id = 1;
    let ticket = Ticket {
        ticket_id,
        event_id: Symbol::new(&env, "event_1"),
        organizer: organizer.clone(),
        owner: owner.clone(),
        issued_at: 123456,
        status: TicketStatus::Valid,
        is_transferable: true,
        is_used: true,
    };

    env.as_contract(&contract_id, || {
        env.storage()
            .persistent()
            .set(&DataKey::Ticket(ticket_id), &ticket);
    });
    client.use_ticket(&organizer, &owner, &ticket_id);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #11)")]
fn test_use_ticket_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let random_person = Address::generate(&env);
    let owner = Address::generate(&env);
    let ticket_id = 1;

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &owner,
        ticket_id,
        TicketStatus::Valid,
    );
    client.use_ticket(&random_person, &owner, &ticket_id);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #11)")]
fn test_use_ticket_wrong_owner_rejected() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let impostor_owner = Address::generate(&env);
    let ticket_id = 1;

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &owner,
        ticket_id,
        TicketStatus::Valid,
    );
    // The organizer alone cannot check the ticket in for someone other than
    // its actual owner -- the real owner never authorized this check-in.
    client.use_ticket(&organizer, &impostor_owner, &ticket_id);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #42)")]
fn test_use_ticket_cancelled() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let ticket_id = 1;

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &owner,
        ticket_id,
        TicketStatus::Cancelled,
    );
    client.use_ticket(&organizer, &owner, &ticket_id);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #403)")]
fn test_transfer_disabled_ticket() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);
    setup_test_ticket_with_transferable(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
        false,
    );
    client.transfer_ticket(&alice, &bob, &1);
}

#[test]
fn test_transfer_enabled_ticket() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);
    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );
    client.transfer_ticket(&alice, &bob, &1);
    let bob_tickets = client.get_tickets_by_owner(&bob);
    assert_eq!(bob_tickets, vec![&env, 1]);
    let alice_tickets = client.get_tickets_by_owner(&alice);
    assert_eq!(alice_tickets, vec![&env]);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #403)")]
fn test_transfer_used_ticket_via_is_used() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);
    let ticket = Ticket {
        ticket_id: 1,
        event_id: Symbol::new(&env, "event_1"),
        organizer: organizer.clone(),
        owner: alice.clone(),
        issued_at: 123456,
        status: TicketStatus::Valid,
        is_transferable: true,
        is_used: true,
    };

    env.as_contract(&contract_id, || {
        env.storage().persistent().set(&DataKey::Ticket(1), &ticket);
    });
    client.transfer_ticket(&alice, &bob, &1);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #43)")]
fn test_cancel_used_ticket_via_is_used() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let organizer = Address::generate(&env);
    let ticket = Ticket {
        ticket_id: 1,
        event_id: Symbol::new(&env, "event_1"),
        organizer: organizer.clone(),
        owner: owner.clone(),
        issued_at: 123456,
        status: TicketStatus::Valid,
        is_transferable: true,
        is_used: true,
    };

    env.as_contract(&contract_id, || {
        env.storage().persistent().set(&DataKey::Ticket(1), &ticket);
    });
    client.cancel_ticket(&1, &owner);
}

#[test]
fn test_set_recovery_key() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let organizer = Address::generate(&env);

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );

    let pub_key = soroban_sdk::BytesN::from_array(&env, &[1; 32]);
    client.set_recovery_key(&alice, &1, &pub_key);
    let stored_key: Option<soroban_sdk::BytesN<32>> = env.as_contract(&contract_id, || {
        env.storage().persistent().get(&DataKey::RecoveryKey(1))
    });
    assert_eq!(stored_key.unwrap().to_array(), pub_key.to_array());
}

#[test]
#[should_panic]
fn test_recover_ticket_invalid_signature() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );

    let pub_key = soroban_sdk::BytesN::from_array(&env, &[1; 32]);
    client.set_recovery_key(&alice, &1, &pub_key);

    let invalid_signature = soroban_sdk::BytesN::from_array(&env, &[2; 64]);
    client.recover_ticket(&1, &bob, &invalid_signature);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #3)")]
fn test_recover_ticket_no_key_set() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let organizer = Address::generate(&env);

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &alice,
        1,
        TicketStatus::Valid,
    );

    let invalid_signature = soroban_sdk::BytesN::from_array(&env, &[2; 64]);
    client.recover_ticket(&1, &bob, &invalid_signature);
}

#[test]
fn test_initialize_success() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let payments_contract = Address::generate(&env);

    client.initialize(&admin, &payments_contract);

    let stored_admin = env
        .as_contract(&contract_id, || storage::get_admin(&env))
        .unwrap();
    assert_eq!(stored_admin, admin);

    let stored_payments = env
        .as_contract(&contract_id, || storage::get_payments_contract(&env))
        .unwrap();
    assert_eq!(stored_payments, payments_contract);
}

#[test]
fn test_initialize_already_initialized_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let payments_contract = Address::generate(&env);
    let attacker = Address::generate(&env);

    client.initialize(&admin, &payments_contract);

    let res = client.try_initialize(&attacker, &payments_contract);
    assert_eq!(res, Err(Ok(TicketError::Unauthorized)));
}

#[test]
fn test_set_payments_contract_uninitialized_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let attacker = Address::generate(&env);
    let payments_contract = Address::generate(&env);

    let res = client.try_set_payments_contract(&attacker, &payments_contract);
    assert_eq!(res, Err(Ok(TicketError::Unauthorized)));
}

#[test]
fn test_set_event_contract_uninitialized_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let attacker = Address::generate(&env);
    let event_contract = Address::generate(&env);

    let res = client.try_set_event_contract(&attacker, &event_contract);
    assert_eq!(res, Err(Ok(TicketError::Unauthorized)));
}

#[test]
fn test_set_event_contract_and_authorized_mint() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let payments_contract = Address::generate(&env);
    let event_contract = Address::generate(&env);
    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_1");

    client.initialize(&admin, &payments_contract);
    client.set_event_contract(&admin, &event_contract);

    // Verify stored event_contract matches configured address
    let stored_event_contract = env
        .as_contract(&contract_id, || storage::get_event_contract(&env))
        .unwrap();
    assert_eq!(stored_event_contract, event_contract);

    let ticket_id = client.mint_ticket(&event_id, &organizer, &owner);
    assert_eq!(ticket_id, 1);
    assert_eq!(client.get_tickets_by_owner(&owner), vec![&env, 1]);
}

#[test]
fn test_set_event_contract_unauthorized_admin() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let payments_contract = Address::generate(&env);
    let attacker = Address::generate(&env);
    let event_contract = Address::generate(&env);

    client.initialize(&admin, &payments_contract);
    let res = client.try_set_event_contract(&attacker, &event_contract);
    assert_eq!(res, Err(Ok(TicketError::Unauthorized)));
}

#[test]
fn test_mint_ticket_unauthorized_fails() {
    let env = Env::default();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_1");

    // Without auth mocked or provided, mint_ticket should fail authorization
    env.set_auths(&[]);
    let result = client.try_mint_ticket(&event_id, &organizer, &owner);
    assert!(result.is_err());
}

#[test]
fn test_attendance_credential_generation() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let ticket_id = 1;

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &owner,
        ticket_id,
        TicketStatus::Valid,
    );

    client.use_ticket(&organizer, &owner, &ticket_id);

    let credential_hash = client.get_attendance_credential(&ticket_id);

    // Verify hash manually
    let event_id = Symbol::new(&env, "event_1");
    let payload = (event_id, ticket_id, owner).to_xdr(&env);
    let expected_hash: soroban_sdk::BytesN<32> = env.crypto().sha256(&payload).into();

    assert_eq!(credential_hash, expected_hash);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #405)")]
fn test_get_attendance_credential_unused() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let ticket_id = 1;

    setup_test_ticket(
        &env,
        &contract_id,
        &organizer,
        &owner,
        ticket_id,
        TicketStatus::Valid,
    );

    // Should fail since ticket is unused
    client.get_attendance_credential(&ticket_id);
}

#[test]
fn test_batch_mint_ticket_success() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_1");

    let count = 8u32;
    let ticket_ids = client.batch_mint_ticket(&event_id, &organizer, &owner, &count);
    let published = env.events().all();
    assert_eq!(ticket_ids.len(), 8);

    for (i, ticket_id) in ticket_ids.iter().enumerate() {
        assert_eq!(ticket_id, (i + 1) as u64);
        let ticket = client.get_ticket(&ticket_id);
        assert_eq!(ticket.event_id, event_id);
        assert_eq!(ticket.organizer, organizer);
        assert_eq!(ticket.owner, owner);
        assert_eq!(ticket.status, TicketStatus::Valid);
        assert!(ticket.is_transferable);
        assert!(!ticket.is_used);
    }

    let owner_tickets = client.get_owner_tickets(&owner);
    assert_eq!(owner_tickets.len(), 8);

    let event_tickets = client.get_event_tickets(&event_id);
    assert_eq!(event_tickets.len(), 8);

    // Verify emitted ticket_minted events from batch_mint_ticket
    let mut minted_events = soroban_sdk::Vec::new(&env);
    for event in published.events().iter() {
        let soroban_sdk::xdr::ContractEventBody::V0(body) = &event.body;
        let is_minted = body.topics.iter().any(|t| {
            if let soroban_sdk::xdr::ScVal::Symbol(sym) = t {
                sym.0.as_slice() == b"ticket_minted"
            } else {
                false
            }
        });
        if is_minted {
            let data_val: Val = match Val::try_from_val(&env, &body.data) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let fields: soroban_sdk::Vec<Val> = match data_val.try_into_val(&env) {
                Ok(v) => v,
                Err(_) => continue,
            };
            minted_events.push_back(fields);
        }
    }
    assert_eq!(minted_events.len(), 8);

    for (i, fields) in minted_events.iter().enumerate() {
        let expected_ticket_id = (i + 1) as u64;
        let ev_ticket_id: u64 = fields.get(0).unwrap().try_into_val(&env).unwrap();
        let ev_event_id: Symbol = fields.get(1).unwrap().try_into_val(&env).unwrap();
        let ev_owner: Address = fields.get(2).unwrap().try_into_val(&env).unwrap();
        let ev_organizer: Address = fields.get(3).unwrap().try_into_val(&env).unwrap();

        assert_eq!(ev_ticket_id, expected_ticket_id);
        assert_eq!(ev_event_id, event_id);
        assert_eq!(ev_owner, owner);
        assert_eq!(ev_organizer, organizer);
    }
}

#[test]
fn test_batch_mint_ticket_max_batch_succeeds() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_max");

    // Verify that the maximum allowed batch size (MAX_BATCH_TICKET_MINT = 8) executes successfully
    let ticket_ids =
        client.batch_mint_ticket(&event_id, &organizer, &owner, &MAX_BATCH_TICKET_MINT);
    assert_eq!(ticket_ids.len(), MAX_BATCH_TICKET_MINT);

    let owner_tickets = client.get_owner_tickets(&owner);
    assert_eq!(owner_tickets.len(), MAX_BATCH_TICKET_MINT);

    let event_tickets = client.get_event_tickets(&event_id);
    assert_eq!(event_tickets.len(), MAX_BATCH_TICKET_MINT);
}

#[test]
fn test_batch_mint_ticket_exceeds_max_batch_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_1");

    let count = MAX_BATCH_TICKET_MINT + 1; // 9
    let result = client.try_batch_mint_ticket(&event_id, &organizer, &owner, &count);
    assert_eq!(result, Err(Ok(TicketError::InvalidInput)));
}

#[test]
fn test_batch_mint_ticket_zero_count_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_1");

    let result = client.try_batch_mint_ticket(&event_id, &organizer, &owner, &0);
    assert_eq!(result, Err(Ok(TicketError::InvalidInput)));
}

#[test]
fn test_batch_mint_ticket_simulation_and_budget() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_1");

    // Reset budget to default network limits
    env.cost_estimate().budget().reset_default();

    // Verify batch mint completes and stays well within Soroban CPU/memory budgets
    let count = MAX_BATCH_TICKET_MINT;
    let ticket_ids = client.batch_mint_ticket(&event_id, &organizer, &owner, &count);
    assert_eq!(ticket_ids.len(), MAX_BATCH_TICKET_MINT);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();
    assert!(cpu > 0);
    assert!(mem > 0);
    // Typical Soroban network limit is 100M CPU instructions and 40MB memory
    assert!(cpu < 100_000_000);
    assert!(mem < 40_000_000);
}

#[test]
fn test_batch_mint_ticket_unauthorized_fails() {
    let env = Env::default();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "event_1");

    env.set_auths(&[]);
    let result = client.try_batch_mint_ticket(&event_id, &organizer, &owner, &5);
    assert_eq!(result, Err(Err(soroban_sdk::InvokeError::Abort)));
}

// ── Emergency pause / circuit-breaker tests (issue #181) ──────────────────

#[test]
fn test_ticket_pause_and_unpause() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let payments_contract = Address::generate(&env);
    client.initialize(&admin, &payments_contract);

    assert!(!client.is_paused());
    client.pause(&admin);
    assert!(client.is_paused());
    client.unpause(&admin);
    assert!(!client.is_paused());
}

#[test]
fn test_ticket_non_admin_cannot_pause() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let non_admin = Address::generate(&env);
    client.initialize(&admin, &Address::generate(&env));

    let res = client.try_pause(&non_admin);
    assert_eq!(res.err(), Some(Ok(TicketError::Unauthorized)));
}

#[test]
fn test_ticket_non_admin_cannot_unpause() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let non_admin = Address::generate(&env);
    client.initialize(&admin, &Address::generate(&env));
    client.pause(&admin);

    let res = client.try_unpause(&non_admin);
    assert_eq!(res.err(), Some(Ok(TicketError::Unauthorized)));
}

#[test]
fn test_mint_ticket_reverts_while_paused() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "evt1");

    client.initialize(&admin, &Address::generate(&env));
    client.pause(&admin);

    let res = client.try_mint_ticket(&event_id, &organizer, &owner);
    assert_eq!(res.err(), Some(Ok(TicketError::ContractPaused)));
}

#[test]
fn test_batch_mint_ticket_reverts_while_paused() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "evt1");

    client.initialize(&admin, &Address::generate(&env));
    client.pause(&admin);

    let res = client.try_batch_mint_ticket(&event_id, &organizer, &owner, &2);
    assert_eq!(res.err(), Some(Ok(TicketError::ContractPaused)));
}

#[test]
fn test_transfer_ticket_reverts_while_paused() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let owner = Address::generate(&env);
    let recipient = Address::generate(&env);
    let organizer = Address::generate(&env);

    client.initialize(&admin, &Address::generate(&env));

    // Mint a ticket before pausing
    let ticket_id = client.mint_ticket(&Symbol::new(&env, "evt1"), &organizer, &owner).unwrap();

    client.pause(&admin);

    let res = client.try_transfer_ticket(&owner, &recipient, &ticket_id);
    assert_eq!(res.err(), Some(Ok(TicketError::ContractPaused)));
}

#[test]
fn test_mint_ticket_succeeds_after_unpause() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register(TicketContract, ());
    let client = TicketContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let organizer = Address::generate(&env);
    let owner = Address::generate(&env);
    let event_id = Symbol::new(&env, "evt1");

    client.initialize(&admin, &Address::generate(&env));
    client.pause(&admin);
    client.unpause(&admin);

    let ticket_id = client.mint_ticket(&event_id, &organizer, &owner).unwrap();
    let ticket = client.get_ticket(&ticket_id);
    assert_eq!(ticket.owner, owner);
}
