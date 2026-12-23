# Tenant Contracts (attos-volucro)

## Protection domains are not actors

`ProtectionDomainId` and `ActorId` are distinct newtypes: the same
number is a different identity in each space, and the compiler keeps
them apart. A domain outlives and contains its actors.

## Budgets

A `Budget { max_actors, max_mailbox_slots }` must be strictly
positive; `validate()` fails closed on zero fields
(`ZeroActors` / `ZeroMailboxSlots`). Admission validates the budget
first, so a bad budget is rejected before any registry mutation.

## Fail-closed registry

`TenantRegistry<N>` rejects duplicate domains and overflow
(`DuplicateDomain`, `Full`). `lookup` and `admit_actor` report
`UnknownDomain` explicitly — an unknown domain never resolves to a
default contract. Actor admission stops at the budget
(`BudgetExhausted`) and reports the contract state at the moment of
rejection.
