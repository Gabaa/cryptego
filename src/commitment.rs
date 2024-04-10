//! Commitment scheme used internally in the protocol.
//!
//! The commitment scheme is Pedersen commitments.

use crypto_bigint::{
    modular::{
        runtime_mod::{DynResidue, DynResidueParams},
        Retrieve,
    },
    NonZero, RandomMod, Zero, U4096,
};
use crypto_primes::{generate_safe_prime, is_prime, is_safe_prime};
use rand::rngs::OsRng;

type Uint = U4096;

pub struct ParameterSet {
    p: Uint,
    q: Uint,
    g: Uint,
    h: Uint,
}

pub fn generate_public_parameters(security_parameter: usize) -> ParameterSet {
    let p = generate_safe_prime(Some(security_parameter));
    let q = p >> 1;
    debug_assert!(is_prime(&q));

    let g = gen_random_generator(p);
    let h = gen_random_element(p);

    ParameterSet { p, q, g, h }
}

pub fn check_public_parameters(pp: ParameterSet) -> bool {
    Some(pp)
        // q is prime
        .filter(|pp| is_prime(&pp.q))
        // p = 2 * q + 1
        .filter(|pp| pp.p >> 1 == pp.q)
        // p is safe prime - may repeat some work, but whatever
        .filter(|pp| is_safe_prime(&pp.p))
        // g is member of q-order subgroup of multiplicative group of integers mod p
        .filter(|pp| test_membership(&pp.g, &pp.p, &pp.q))
        // g != 1
        .filter(|pp| pp.g != Uint::ONE)
        // h is member of q-order subgroup of multiplicative group of integers mod p
        .filter(|pp| test_membership(&pp.h, &pp.p, &pp.q))
        .is_some()
}

fn commit(pp: &ParameterSet, value: bool, randomness: Uint) -> Uint {
    let residue_params = DynResidueParams::new(&pp.p);

    let g = DynResidue::new(&pp.g, residue_params);
    let h = DynResidue::new(&pp.h, residue_params);

    (g.pow(&randomness) * h.pow(&Uint::from(value as u8))).retrieve()
}

fn gen_random_generator(p: Uint) -> Uint {
    // Rejection sampling
    loop {
        let g = gen_random_element(p);
        if g != Uint::ONE {
            return g;
        }
    }
}

fn gen_random_element(p: Uint) -> Uint {
    // Rejection sampling
    loop {
        // pick h in [0, p)
        let h: Uint = Uint::random_mod(&mut OsRng, &NonZero::from_uint(p));
        if h.is_zero().into() {
            continue;
        }

        // g = h^2 (mod p)
        return DynResidue::new(&h, DynResidueParams::new(&p))
            .square()
            .retrieve();
    }
}

fn test_membership(x: &Uint, p: &Uint, q: &Uint) -> bool {
    if x.is_zero().into() || x > p {
        return false;
    }

    let x_pow_q = DynResidue::new(x, DynResidueParams::new(p))
        .pow(q)
        .retrieve();

    x_pow_q == Uint::ONE
}

pub struct Commitment<T> {
    value: Option<T>,
}

impl<T> Commitment<T> {
    pub fn is_opened(&self) -> bool {
        self.value.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_produces_valid_params() {
        let pp = generate_public_parameters(256);
        assert!(check_public_parameters(pp))
    }

    #[test]
    fn test_deterministic_commit() {
        let pp = generate_public_parameters(256);
        let r = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.p));
        let c = commit(&pp, true, r);
        for _ in 0..20 {
            assert_eq!(commit(&pp, true, r), c)
        }
    }
}
