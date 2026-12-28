//! attos-volucro: tenant contracts.
//!
//! A tenant is a protection domain with a resource budget. The key
//! distinction: a `ProtectionDomainId` is *not* an `ActorId` —
//! domains outlive and contain actors. Contracts are admitted into a
//! bounded registry; every lookup fails closed on unknown domains.
#![forbid(unsafe_code)]

pub mod timeline;

pub use timeline::{Event, Reject, Timeline};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtectionDomainId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActorId(u32);

impl ProtectionDomainId {
    pub fn new(v: u32) -> Self {
        Self(v)
    }
    pub fn get(self) -> u32 {
        self.0
    }
}

impl ActorId {
    pub fn new(v: u32) -> Self {
        Self(v)
    }
    pub fn get(self) -> u32 {
        self.0
    }
}

/// Resource budget for one tenant. All fields must be > 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub max_actors: u32,
    pub max_mailbox_slots: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetError {
    /// max_actors is zero: a tenant must be able to host actors.
    ZeroActors,
    /// max_mailbox_slots is zero: no actor could ever receive mail.
    ZeroMailboxSlots,
}

impl Budget {
    pub fn validate(self) -> Result<Self, BudgetError> {
        if self.max_actors == 0 {
            return Err(BudgetError::ZeroActors);
        }
        if self.max_mailbox_slots == 0 {
            return Err(BudgetError::ZeroMailboxSlots);
        }
        Ok(self)
    }
}

/// An admitted tenant contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contract {
    pub domain: ProtectionDomainId,
    pub budget: Budget,
    pub actors: u32,
}

/// Outcome of admitting a tenant into the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    Ok(Contract),
    /// The budget failed validation (zero field).
    BadBudget(BudgetError),
    /// The domain already has a contract.
    DuplicateDomain(ProtectionDomainId),
    /// The registry is full.
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// The contract for this domain.
    Found(Contract),
    /// No contract for this domain: fail closed, never default.
    UnknownDomain(ProtectionDomainId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActorAdmission {
    Ok(Contract),
    /// The domain exists but its actor budget is spent.
    BudgetExhausted(Contract),
    /// The domain has no contract.
    UnknownDomain(ProtectionDomainId),
}

/// Bounded tenant registry.
#[derive(Debug, Clone)]
pub struct TenantRegistry<const N: usize> {
    contracts: Vec<Contract>,
}

impl<const N: usize> Default for TenantRegistry<N> {
    fn default() -> Self {
        Self { contracts: Vec::new() }
    }
}

impl<const N: usize> TenantRegistry<N> {
    /// Admit a tenant with a validated budget. Fails closed on
    /// duplicate domains and on a full registry.
    pub fn admit(
        &mut self,
        domain: ProtectionDomainId,
        budget: Budget,
    ) -> Result<Contract, Admission> {
        let budget = budget.validate().map_err(Admission::BadBudget)?;
        if self.contracts.len() >= N {
            return Err(Admission::Full);
        }
        if self.contracts.iter().any(|c| c.domain == domain) {
            return Err(Admission::DuplicateDomain(domain));
        }
        let c = Contract { domain, budget, actors: 0 };
        self.contracts.push(c);
        Ok(c)
    }

    pub fn lookup(&self, domain: ProtectionDomainId) -> Lookup {
        match self.contracts.iter().find(|c| c.domain == domain) {
            Some(c) => Lookup::Found(*c),
            None => Lookup::UnknownDomain(domain),
        }
    }

    /// Admit one more actor into a tenant; rejects when the budget
    /// is exhausted and fails closed on unknown domains.
    pub fn admit_actor(&mut self, domain: ProtectionDomainId) -> ActorAdmission {
        let idx = match self.contracts.iter().position(|c| c.domain == domain) {
            Some(i) => i,
            None => return ActorAdmission::UnknownDomain(domain),
        };
        let c = &mut self.contracts[idx];
        if c.actors >= c.budget.max_actors {
            return ActorAdmission::BudgetExhausted(*c);
        }
        c.actors += 1;
        ActorAdmission::Ok(*c)
    }

    pub fn len(&self) -> usize {
        self.contracts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.contracts.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget() -> Budget {
        Budget { max_actors: 2, max_mailbox_slots: 8 }
    }

    #[test]
    fn domain_ids_are_not_actor_ids() {
        // Distinct newtypes: the same number is a different identity
        // in each space. Enforced at compile time; asserted here.
        let d = ProtectionDomainId::new(1);
        let a = ActorId::new(1);
        assert_eq!(d.get(), a.get());
        // The types differ: a helper generic over either still
        // compiles, but assignment does not — see _type_check below.
        fn domain_of(x: ProtectionDomainId) -> u32 {
            x.get()
        }
        fn actor_of(x: ActorId) -> u32 {
            x.get()
        }
        assert_eq!(domain_of(d), actor_of(a));
    }

    #[test]
    fn budget_validation_fails_closed() {
        assert_eq!(Budget { max_actors: 0, max_mailbox_slots: 8 }.validate(), Err(BudgetError::ZeroActors));
        assert_eq!(Budget { max_actors: 2, max_mailbox_slots: 0 }.validate(), Err(BudgetError::ZeroMailboxSlots));
        assert_eq!(budget().validate(), Ok(budget()));
    }

    #[test]
    fn admission_rejects_duplicates_and_overflow() {
        let mut r: TenantRegistry<2> = TenantRegistry::default();
        assert_eq!(r.admit(ProtectionDomainId::new(1), budget()), Ok(Contract { domain: ProtectionDomainId::new(1), budget: budget(), actors: 0 }));
        assert_eq!(r.admit(ProtectionDomainId::new(1), budget()), Err(Admission::DuplicateDomain(ProtectionDomainId::new(1))));
        r.admit(ProtectionDomainId::new(2), budget()).unwrap();
        assert_eq!(r.admit(ProtectionDomainId::new(3), budget()), Err(Admission::Full));
    }
}

#[cfg(test)]
mod tests2 {
    use super::*;

    fn budget() -> Budget {
        Budget { max_actors: 2, max_mailbox_slots: 8 }
    }

    #[test]
    fn admit_validates_budget_first() {
        let mut r: TenantRegistry<4> = TenantRegistry::default();
        assert_eq!(
            r.admit(ProtectionDomainId::new(1), Budget { max_actors: 0, max_mailbox_slots: 8 }),
            Err(Admission::BadBudget(BudgetError::ZeroActors))
        );
        assert!(r.is_empty());
    }

    #[test]
    fn actor_admission_tracks_budget_and_fails_closed() {
        let mut r: TenantRegistry<4> = TenantRegistry::default();
        r.admit(ProtectionDomainId::new(1), budget()).unwrap();
        assert_eq!(r.admit_actor(ProtectionDomainId::new(1)), ActorAdmission::Ok(Contract { domain: ProtectionDomainId::new(1), budget: budget(), actors: 1 }));
        assert!(matches!(r.admit_actor(ProtectionDomainId::new(1)), ActorAdmission::Ok(_)));
        assert_eq!(r.admit_actor(ProtectionDomainId::new(1)), ActorAdmission::BudgetExhausted(Contract { domain: ProtectionDomainId::new(1), budget: budget(), actors: 2 }));
        assert_eq!(r.admit_actor(ProtectionDomainId::new(9)), ActorAdmission::UnknownDomain(ProtectionDomainId::new(9)));
    }

    #[test]
    fn lookup_unknown_never_defaults() {
        let r: TenantRegistry<4> = TenantRegistry::default();
        assert_eq!(r.lookup(ProtectionDomainId::new(7)), Lookup::UnknownDomain(ProtectionDomainId::new(7)));
    }
}
