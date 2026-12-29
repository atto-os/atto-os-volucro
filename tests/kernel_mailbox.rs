//! Integration: volucro tenant budgets against attos-kernel's
//! bounded `Mailbox`.
//!
//! `Budget.max_mailbox_slots` is the mailbox capacity a tenant's
//! actors may use, and `Budget.max_actors` bounds `admit_actor`.
//! A `Mailbox<N>` with `N == max_mailbox_slots` must accept exactly
//! that many messages and reject the next one, and actor admission
//! must stop at `max_actors`.

use attos_kernel::{ActorId as KernelActorId, Mailbox, MailboxError};
use attos_volucro::{
    ActorAdmission, ActorId, Budget, ProtectionDomainId, TenantRegistry,
};

#[test]
fn mailbox_capacity_matches_tenant_budget() {
    let budget = Budget {
        max_actors: 2,
        max_mailbox_slots: 4,
    };
    let mut registry: TenantRegistry<4> = TenantRegistry::default();
    let contract = registry
        .admit(ProtectionDomainId::new(1), budget)
        .unwrap();
    assert_eq!(contract.budget, budget);

    let mut mailbox: Mailbox<4> = Mailbox::new();
    assert_eq!(mailbox.capacity(), budget.max_mailbox_slots as usize);
    for tick in 0..4u64 {
        assert!(mailbox.push(tick).is_ok(), "push {tick} within budget");
    }
    assert_eq!(
        mailbox.push(4),
        Err(MailboxError::Overflow { capacity: 4 })
    );
    // Rejection leaves the mailbox unchanged.
    assert_eq!(mailbox.len(), 4);
}

#[test]
fn actor_admission_stops_at_max_actors() {
    let mut registry: TenantRegistry<4> = TenantRegistry::default();
    registry
        .admit(
            ProtectionDomainId::new(1),
            Budget {
                max_actors: 2,
                max_mailbox_slots: 4,
            },
        )
        .unwrap();
    assert!(matches!(
        registry.admit_actor(ProtectionDomainId::new(1)),
        ActorAdmission::Ok(_)
    ));
    assert!(matches!(
        registry.admit_actor(ProtectionDomainId::new(1)),
        ActorAdmission::Ok(_)
    ));
    assert!(matches!(
        registry.admit_actor(ProtectionDomainId::new(1)),
        ActorAdmission::BudgetExhausted(_)
    ));
    assert!(matches!(
        registry.admit_actor(ProtectionDomainId::new(99)),
        ActorAdmission::UnknownDomain(_)
    ));
}

#[test]
fn actor_ids_are_distinct_types_across_crates() {
    // Same numeric value, different identity spaces: volucro's
    // ActorId(u32) is a tenant actor, kernel's ActorId(u64) is a
    // kernel actor. Neither converts implicitly.
    fn volucro_id(a: ActorId) -> u32 {
        a.get()
    }
    fn kernel_id(a: KernelActorId) -> u64 {
        a.0
    }
    assert_eq!(volucro_id(ActorId::new(1)), 1);
    assert_eq!(kernel_id(KernelActorId(1)), 1);
}
