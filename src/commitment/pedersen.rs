//! Commitment scheme used internally in the protocol.
//!
//! The commitment scheme is Pedersen commitments.
//!
//! https://link.springer.com/chapter/10.1007/3-540-46766-1_9

use crate::commitment::{AdditiveCommitmentScheme, CommitmentScheme};
use crypto_bigint::{
    modular::runtime_mod::{DynResidue, DynResidueParams},
    NonZero, RandomMod, Uint, Zero, U512,
};
use crypto_primes::{generate_safe_prime, is_prime, is_safe_prime};
use rand::rngs::OsRng;

#[derive(Default, Debug)]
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

        let g = Self::gen_random_generator(p, q);
        let h = Self::gen_random_element(p, q);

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

        (g.pow(randomness) * h.pow(value)).retrieve()
    }

    fn commit(pp: &ParameterSet, value: &U512) -> (U512, U512) {
        let r = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.q));
        (Self::commit_with_randomness(pp, value, &r), r)
    }
}

impl PedersenCommitment {
    fn gen_random_generator(p: U512, q: U512) -> U512 {
        // Rejection sampling
        loop {
            let g = Self::gen_random_element(p, q);
            if g != Uint::ONE {
                return g;
            }
        }
    }

    fn gen_random_element(p: U512, q: U512) -> U512 {
        // Rejection sampling
        loop {
            // pick h in [1, p)
            let h = Uint::random_mod(&mut OsRng, &NonZero::from_uint(q));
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

impl AdditiveCommitmentScheme for PedersenCommitment {
    fn add_values(pp: &ParameterSet, v1: &U512, v2: &U512) -> U512 {
        v1.add_mod(v2, pp.q())
    }

    fn add_randomness(pp: &ParameterSet, r1: &U512, r2: &U512) -> U512 {
        r1.add_mod(r2, pp.q())
    }

    fn add_commitments(pp: &ParameterSet, c: &U512, d: &U512) -> U512 {
        c.mul_wide(d).0 % NonZero::from_uint(pp.p)
    }
}

#[derive(Clone, Debug)]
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
        for _ in 0..20 {
            let pp = PedersenCommitment::generate_public_parameters(256);
            let r = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.q));
            let c = PedersenCommitment::commit_with_randomness(&pp, &Uint::ONE, &r);
            assert_eq!(
                PedersenCommitment::commit_with_randomness(&pp, &Uint::ONE, &r),
                c
            )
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

    /// Tests that C(a1, r1) * C(a2, r2) == C(a1 + a2, r1 + r2).
    #[test]
    fn multiplication_equals_addition() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        for _ in 0..20 {
            let a1 = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.q));
            let (c1, r1) = PedersenCommitment::commit(&pp, &a1);
            let a2 = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.q));
            let (c2, r2) = PedersenCommitment::commit(&pp, &a2);
            let c = c1.mul_wide(&c2).0.rem(&NonZero::from_uint(pp.p));

            assert!(PedersenCommitment::open(
                &pp,
                &a1.add_mod(&a2, &pp.q),
                &r1.add_mod(&r2, &pp.q),
                &c
            ));
        }
    }

    /// Tests that C(a1, r1) / C(a2, r2) == C(a1 - a2, r1 - r2).
    #[test]
    fn division_equals_subtraction() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        for _ in 0..20 {
            let a1 = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.q));
            let (c1, r1) = PedersenCommitment::commit(&pp, &a1);
            let a2 = Uint::random_mod(&mut OsRng, &NonZero::from_uint(pp.q));
            let (c2, r2) = PedersenCommitment::commit(&pp, &a2);
            let c2_inv = c2.inv_mod(&pp.p);
            if !bool::from(c2_inv.1) {
                panic!("no inverse exists")
            }
            let c2_inv = c2_inv.0;
            let c = c1.mul_wide(&c2_inv).0.rem(&NonZero::from_uint(pp.p));

            assert!(PedersenCommitment::open(
                &pp,
                &a1.sub_mod(&a2, &pp.q),
                &r1.sub_mod(&r2, &pp.q),
                &c
            ));
        }
    }
}
