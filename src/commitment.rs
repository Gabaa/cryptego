//! Commitment scheme used internally in the protocol.
//!
//! The commitment scheme is Pedersen commitments.

use crypto_bigint::{Integer, modular::runtime_mod::{DynResidue, DynResidueParams}, NonZero, RandomMod, U512, Uint, Zero};
use crypto_primes::{generate_safe_prime, is_prime, is_safe_prime};
use rand::rngs::OsRng;

pub enum Commitment<R: Integer, V: Integer> {
    Closed(R),
    Open(V),
}

pub trait CommitmentScheme {
    type Randomness;
    type Commitment;
    type Value;
    type PublicParameters;

    fn generate_public_parameters(security_parameter: usize) -> Self::PublicParameters;
    fn check_public_parameters(pp: &Self::PublicParameters) -> bool;
    fn commit_with_randomness(pp: &Self::PublicParameters, value: &Self::Value, randomness: &Self::Randomness) -> Self::Commitment;
    fn commit(pp: &Self::PublicParameters, value: &Self::Value) -> (Self::Commitment, Self::Randomness);
}

pub struct PedersenCommitment {}

impl CommitmentScheme for PedersenCommitment {
    type Randomness = U512;
    type Commitment = U512;
    type Value = U512;
    type PublicParameters = ParameterSet;

    fn generate_public_parameters(security_parameter: usize) -> ParameterSet {
        let p = generate_safe_prime(Some(security_parameter));
        let q = p >> 1;
        debug_assert!(is_prime(&q));

        let g = Self::gen_random_generator(p);
        let h = Self::gen_random_element(p);

        ParameterSet { p, q, g, h }
    }

    fn check_public_parameters(pp: &ParameterSet) -> bool {
        Some(pp)
            // q is prime
            .filter(|pp| is_prime(&pp.q))
            // p = 2 * q + 1
            .filter(|pp| pp.p >> 1 == pp.q)
            // p is safe prime - may repeat some work, but whatever
            .filter(|pp| is_safe_prime(&pp.p))
            // g is member of q-order subgroup of multiplicative group of integers mod p
            .filter(|pp| Self::test_membership(&pp.g, &pp.p, &pp.q))
            // g != 1
            .filter(|pp| pp.g != Uint::ONE)
            // h is member of q-order subgroup of multiplicative group of integers mod p
            .filter(|pp| Self::test_membership(&pp.h, &pp.p, &pp.q))
            .is_some()
    }

    fn commit_with_randomness(pp: &ParameterSet, value: &U512, randomness: &U512) -> U512 {
        debug_assert!(value < &pp.q);
        debug_assert!(randomness < &pp.q);

        let residue_params = DynResidueParams::new(&pp.p);

        let g = DynResidue::new(&pp.g, residue_params);
        let h = DynResidue::new(&pp.h, residue_params);

        (g.pow(&randomness) * h.pow(&value)).retrieve()
    }

    fn commit(pp: &ParameterSet, value: &U512) -> (U512, U512) {
        let r = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.q));
        (Self::commit_with_randomness(pp, &value, &r), r)
    }
}

impl PedersenCommitment {
    fn gen_random_generator(p: U512) -> U512 {
        // Rejection sampling
        loop {
            let g = Self::gen_random_element(p);
            if g != Uint::ONE {
                return g;
            }
        }
    }

    fn gen_random_element(p: U512) -> U512 {
        // Rejection sampling
        loop {
            // pick h in [1, p)
            let h = Uint::random_mod(&mut OsRng, &NonZero::from_uint(p));
            if h.is_zero().into() {
                continue;
            }

            // g = h^2 (mod p)
            return DynResidue::new(&h, DynResidueParams::new(&p))
                .square()
                .retrieve();
        }
    }

    fn test_membership(x: &U512, p: &U512, q: &U512) -> bool {
        if x.is_zero().into() || x > p {
            return false;
        }

        let x_pow_q = DynResidue::new(x, DynResidueParams::new(p))
            .pow(q)
            .retrieve();

        x_pow_q == Uint::ONE
    }
}

#[derive(Clone)]
pub struct ParameterSet {
    p: U512,
    q: U512,
    g: U512,
    h: U512,
}

impl ParameterSet {
    pub fn p(&self) -> &U512 {
        &self.p
    }

    pub fn q(&self) -> &U512 {
        &self.q
    }

    pub fn g(&self) -> &U512 {
        &self.g
    }

    pub fn h(&self) -> &U512 {
        &self.h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_produces_valid_params() {
        let pp = PedersenCommitment::generate_public_parameters(256);
        assert!(PedersenCommitment::check_public_parameters(&pp))
    }

    #[test]
    fn test_deterministic_commit() {
        let pp = PedersenCommitment::generate_public_parameters(256);
        let r = U512::random_mod(&mut OsRng, &NonZero::from_uint(pp.p));
        let c = PedersenCommitment::commit_with_randomness(&pp, &Uint::ONE, &r);
        for _ in 0..20 {
            assert_eq!(PedersenCommitment::commit_with_randomness(&pp, &Uint::ONE, &r), c)
        }
    }

    #[test]
    #[ignore = "debug_assert prevents r >= q"]
    fn test_expected_collisions() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        for i in 0..10u8 {
            let r1 = U512::from(i);
            let c1 = PedersenCommitment::commit_with_randomness(&pp, &Uint::ONE, &r1);
            let r2 = r1.wrapping_add(&pp.q);
            let c2 = PedersenCommitment::commit_with_randomness(&pp, &Uint::ONE, &r2);
            assert_eq!(c1, c2)
        }
    }
}
