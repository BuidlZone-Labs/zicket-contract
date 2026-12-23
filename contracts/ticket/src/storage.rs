use soroban_sdk::{contracttype, Address, BytesN, Env, Symbol, Vec};

use crate::errors::TicketError;
use crate::types::Ticket;

/// TTL refresh threshold in ledgers (~30 days at 5s/ledger).
pub const TTL_THRESHOLD: u32 = 518_400;
/// TTL extension target in ledgers (~60 days at 5s/ledger), well within the
/// network maximum of 3,110,400 ledgers.
pub const TTL_BUMP: u32 = 1_036_800;
#[allow(dead_code)]
const CURRENT_VERSION: u32 = 1;

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum DataKey {
    Ticket(u64),
    /// Map-based: Individual owner-ticket relationship
    OwnerTicket(Address, u64),
    /// Map-based: Individual event-ticket relationship
    EventTicket(Symbol, u64),
    NextTicketId,
    ContractVersion,
    Admin,
    RecoveryKey(u64),
    PaymentsContract,
    EventContract,
    /// Indexed storage for owner tickets
    OwnerTicketIndex(Address, u64),
    OwnerTicketsCount(Address),
    /// Indexed storage for event tickets
    EventTicketIndex(Symbol, u64),
    EventTicketsCount(Symbol),
    AttendanceCredential(u64),
    IsPaused,
}

pub fn get_ticket(env: &Env, ticket_id: u64) -> Result<Ticket, TicketError> {
    let key = DataKey::Ticket(ticket_id);
    let ticket = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(TicketError::TicketNotFound)?;
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    Ok(ticket)
}

pub fn update_ticket(env: &Env, ticket: &Ticket) {
    let key = DataKey::Ticket(ticket.ticket_id);
    env.storage().persistent().set(&key, ticket);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
}

/// Add an owner-ticket relationship (map-based)
pub fn add_owner_ticket(env: &Env, owner: &Address, ticket_id: u64) {
    // Get the current count which will be the index for this ticket
    let count = get_owner_tickets_count(env, owner);

    // Store the membership with the index as the value
    env.storage()
        .persistent()
        .set(&DataKey::OwnerTicket(owner.clone(), ticket_id), &count);
    env.storage().persistent().extend_ttl(
        &DataKey::OwnerTicket(owner.clone(), ticket_id),
        TTL_THRESHOLD,
        TTL_BUMP,
    );

    // Also add to indexed list for retrieval
    let idx_key = DataKey::OwnerTicketIndex(owner.clone(), count);
    env.storage().persistent().set(&idx_key, &ticket_id);
    env.storage()
        .persistent()
        .extend_ttl(&idx_key, TTL_THRESHOLD, TTL_BUMP);

    let count_key = DataKey::OwnerTicketsCount(owner.clone());
    env.storage().persistent().set(&count_key, &(count + 1));
    env.storage()
        .persistent()
        .extend_ttl(&count_key, TTL_THRESHOLD, TTL_BUMP);
}

/// Check if an owner has a specific ticket (map-based lookup)
#[allow(dead_code)]
pub fn has_owner_ticket(env: &Env, owner: &Address, ticket_id: u64) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::OwnerTicket(owner.clone(), ticket_id))
}

/// Remove an owner-ticket relationship (map-based)
pub fn remove_owner_ticket(env: &Env, owner: &Address, ticket_id: u64) {
    // Get the stored index from the membership entry
    let membership_key = DataKey::OwnerTicket(owner.clone(), ticket_id);
    let stored_index: Option<u64> = env.storage().persistent().get(&membership_key);

    // Remove the membership entry
    env.storage().persistent().remove(&membership_key);

    // Only proceed with index removal if the membership existed
    if let Some(idx) = stored_index {
        let count = get_owner_tickets_count(env, owner);
        if count == 0 {
            // The count entry is missing/archived, so there is no valid index
            // bound to reconcile. Defensively remove this slot so a later add
            // cannot collide with a stale entry.
            env.storage()
                .persistent()
                .remove(&DataKey::OwnerTicketIndex(owner.clone(), idx));
            return;
        }

        // Swap with last element
        let last_idx = count - 1;
        if idx < last_idx {
            let last_key = DataKey::OwnerTicketIndex(owner.clone(), last_idx);
            if let Some(last_ticket_id) = env.storage().persistent().get::<DataKey, u64>(&last_key)
            {
                let current_key = DataKey::OwnerTicketIndex(owner.clone(), idx);
                env.storage()
                    .persistent()
                    .set(&current_key, &last_ticket_id);
                env.storage()
                    .persistent()
                    .extend_ttl(&current_key, TTL_THRESHOLD, TTL_BUMP);

                // Update the membership entry of the moved ticket to reflect its new index
                let moved_membership_key = DataKey::OwnerTicket(owner.clone(), last_ticket_id);
                env.storage().persistent().set(&moved_membership_key, &idx);
                env.storage().persistent().extend_ttl(
                    &moved_membership_key,
                    TTL_THRESHOLD,
                    TTL_BUMP,
                );
            }
        }

        // Remove the last element
        let last_key = DataKey::OwnerTicketIndex(owner.clone(), last_idx);
        env.storage().persistent().remove(&last_key);

        // Decrement count
        let count_key = DataKey::OwnerTicketsCount(owner.clone());
        env.storage().persistent().set(&count_key, &last_idx);
        env.storage()
            .persistent()
            .extend_ttl(&count_key, TTL_THRESHOLD, TTL_BUMP);
    }
}

/// Add an event-ticket relationship (map-based)
pub fn add_event_ticket(env: &Env, event_id: &Symbol, ticket_id: u64) {
    env.storage()
        .persistent()
        .set(&DataKey::EventTicket(event_id.clone(), ticket_id), &true);
    env.storage().persistent().extend_ttl(
        &DataKey::EventTicket(event_id.clone(), ticket_id),
        TTL_THRESHOLD,
        TTL_BUMP,
    );

    // Also add to indexed list for retrieval
    let count = get_event_tickets_count(env, event_id);
    let idx_key = DataKey::EventTicketIndex(event_id.clone(), count);
    env.storage().persistent().set(&idx_key, &ticket_id);
    env.storage()
        .persistent()
        .extend_ttl(&idx_key, TTL_THRESHOLD, TTL_BUMP);

    let count_key = DataKey::EventTicketsCount(event_id.clone());
    env.storage().persistent().set(&count_key, &(count + 1));
    env.storage()
        .persistent()
        .extend_ttl(&count_key, TTL_THRESHOLD, TTL_BUMP);
}

/// Check if an event has a specific ticket (map-based lookup)
#[allow(dead_code)]
pub fn has_event_ticket(env: &Env, event_id: &Symbol, ticket_id: u64) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::EventTicket(event_id.clone(), ticket_id))
}

/// Get the count of tickets for an event
pub fn get_event_tickets_count(env: &Env, event_id: &Symbol) -> u64 {
    let key = DataKey::EventTicketsCount(event_id.clone());
    let count: Option<u64> = env.storage().persistent().get(&key);
    if count.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    }
    count.unwrap_or(0)
}

/// Get the count of tickets owned by an address
pub fn get_owner_tickets_count(env: &Env, owner: &Address) -> u64 {
    let key = DataKey::OwnerTicketsCount(owner.clone());
    let count: Option<u64> = env.storage().persistent().get(&key);
    if count.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    }
    count.unwrap_or(0)
}

/// Get all tickets by owner using indexed storage
pub fn get_tickets_by_owner(env: &Env, owner: Address) -> Vec<u64> {
    let count = get_owner_tickets_count(env, &owner);
    let mut tickets = Vec::new(env);

    for i in 0..count {
        let idx_key = DataKey::OwnerTicketIndex(owner.clone(), i);
        if let Some(ticket_id) = env.storage().persistent().get(&idx_key) {
            env.storage()
                .persistent()
                .extend_ttl(&idx_key, TTL_THRESHOLD, TTL_BUMP);
            tickets.push_back(ticket_id);
        }
    }

    tickets
}

/// Get all tickets by event using indexed storage
pub fn get_tickets_by_event(env: &Env, event_id: Symbol) -> Vec<u64> {
    let count = get_event_tickets_count(env, &event_id);
    let mut tickets = Vec::new(env);

    for i in 0..count {
        let idx_key = DataKey::EventTicketIndex(event_id.clone(), i);
        if let Some(ticket_id) = env.storage().persistent().get(&idx_key) {
            env.storage()
                .persistent()
                .extend_ttl(&idx_key, TTL_THRESHOLD, TTL_BUMP);
            tickets.push_back(ticket_id);
        }
    }

    tickets
}
pub fn get_contract_version(env: &Env) -> u32 {
    env.storage()
        .persistent()
        .get(&DataKey::ContractVersion)
        .unwrap_or(1)
}
pub fn set_contract_version(env: &Env, version: u32) {
    env.storage()
        .persistent()
        .set(&DataKey::ContractVersion, &version);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::ContractVersion, TTL_THRESHOLD, TTL_BUMP);
}
#[allow(dead_code)]
pub fn verify_version(env: &Env) -> Result<(), TicketError> {
    let version = get_contract_version(env);
    if version > CURRENT_VERSION {
        return Err(TicketError::UnsupportedVersion);
    }
    Ok(())
}

pub fn get_recovery_key(env: &Env, ticket_id: u64) -> Option<BytesN<32>> {
    let key = DataKey::RecoveryKey(ticket_id);
    let value = env.storage().persistent().get(&key);
    if value.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    }
    value
}

pub fn set_recovery_key(env: &Env, ticket_id: u64, public_key: &BytesN<32>) {
    let key = DataKey::RecoveryKey(ticket_id);
    env.storage().persistent().set(&key, public_key);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
}

pub fn remove_recovery_key(env: &Env, ticket_id: u64) {
    env.storage()
        .persistent()
        .remove(&DataKey::RecoveryKey(ticket_id));
}

pub fn get_attendance_credential(env: &Env, ticket_id: u64) -> Option<BytesN<32>> {
    let key = DataKey::AttendanceCredential(ticket_id);
    let value = env.storage().persistent().get(&key);
    if value.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    }
    value
}

pub fn set_attendance_credential(env: &Env, ticket_id: u64, hash: &BytesN<32>) {
    let key = DataKey::AttendanceCredential(ticket_id);
    env.storage().persistent().set(&key, hash);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
}

pub fn get_payments_contract(env: &Env) -> Result<Address, TicketError> {
    let key = DataKey::PaymentsContract;
    let address = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(TicketError::Unauthorized)?;
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    Ok(address)
}

pub fn set_payments_contract(env: &Env, payments_contract: &Address) {
    env.storage()
        .persistent()
        .set(&DataKey::PaymentsContract, payments_contract);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::PaymentsContract, TTL_THRESHOLD, TTL_BUMP);
}

pub fn get_event_contract(env: &Env) -> Result<Address, TicketError> {
    let key = DataKey::EventContract;
    let address = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(TicketError::Unauthorized)?;
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    Ok(address)
}

pub fn set_event_contract(env: &Env, event_contract: &Address) {
    env.storage()
        .persistent()
        .set(&DataKey::EventContract, event_contract);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::EventContract, TTL_THRESHOLD, TTL_BUMP);
}

pub fn get_admin(env: &Env) -> Result<Address, TicketError> {
    let key = DataKey::Admin;
    let address = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(TicketError::Unauthorized)?;
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_BUMP);
    Ok(address)
}

pub fn set_admin(env: &Env, admin: &Address) {
    env.storage().persistent().set(&DataKey::Admin, admin);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::Admin, TTL_THRESHOLD, TTL_BUMP);
}

pub fn is_paused(env: &Env) -> bool {
    env.storage()
        .persistent()
        .get(&DataKey::IsPaused)
        .unwrap_or(false)
}

pub fn set_paused(env: &Env, paused: bool) {
    env.storage()
        .persistent()
        .set(&DataKey::IsPaused, &paused);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::IsPaused, TTL_THRESHOLD, TTL_BUMP);
}
