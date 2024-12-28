//! Commitment scheme used internally in the protocol.
//!
//! The commitment scheme is Pedersen commitments.
//!
//! https://link.springer.com/chapter/10.1007/3-540-46766-1_9

use crate::commitment::{AdditiveCommitmentScheme, CommitmentScheme};
use crate::model::Rank;
use elliptic_curve::bigint::U256;
use elliptic_curve::group::prime::PrimeCurveAffine;
use elliptic_curve::{Field, Group};
use p256::{elliptic_curve::Curve, AffinePoint};
use p256::{NistP256, ProjectivePoint, Scalar};
use rand::{thread_rng, RngCore};
use serde::{Deserialize, Serialize};
use std::hash::Hash;
use std::ops::{Add, Sub};
use strum::IntoEnumIterator;

#[derive(Default, Debug)]
pub struct PedersenCommitment {}

impl CommitmentScheme for PedersenCommitment {
    type Randomness = Randomness;
    type Commitment = Commitment;
    type Value = Value;
    type PublicParameters = ParameterSet;

    fn generate_public_parameters(_security_parameter: usize) -> ParameterSet {
        let g = ProjectivePoint::random(&mut thread_rng()).to_affine();
        let h = ProjectivePoint::random(&mut thread_rng()).to_affine();
        ParameterSet { g, h }
    }

    fn check_public_parameters(_pp: &ParameterSet) -> bool {
        true
    }

    fn commit_with_randomness(
        pp: &ParameterSet,
        value: &Value,
        randomness: &Randomness,
    ) -> Commitment {
        Commitment((pp.g * value.0 + pp.h * randomness.0).to_affine())
    }

    fn commit(pp: &ParameterSet, value: &Value) -> (Commitment, Randomness) {
        let r = Randomness::random(&mut thread_rng());
        (Self::commit_with_randomness(pp, value, &r), r)
    }
}

impl AdditiveCommitmentScheme for PedersenCommitment {
    fn add_values(_pp: &ParameterSet, v1: &Value, v2: &Value) -> Value {
        v1 + v2
    }

    fn add_randomness(_pp: &ParameterSet, r1: &Randomness, r2: &Randomness) -> Randomness {
        r1 + r2
    }

    fn add_commitments(_pp: &ParameterSet, c: &Commitment, d: &Commitment) -> Commitment {
        c + d
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParameterSet {
    g: AffinePoint,
    h: AffinePoint,
}

impl ParameterSet {
    pub fn order(&self) -> U256 {
        NistP256::ORDER
    }

    pub fn g(&self) -> &AffinePoint {
        &self.g
    }

    pub fn h(&self) -> &AffinePoint {
        &self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Value(Scalar);

impl From<u32> for Value {
    fn from(x: u32) -> Value {
        Value(Scalar::from(x))
    }
}

impl From<Rank> for Value {
    fn from(rank: Rank) -> Value {
        Value(Scalar::from(rank as isize as u32))
    }
}

impl TryFrom<Value> for Rank {
    type Error = &'static str;

    fn try_from(value: Value) -> Result<Rank, Self::Error> {
        Rank::iter()
            .find(|&r| Value::from(r) == value)
            .ok_or("Value does not match a rank.")
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value(Scalar::from(b as u32))
    }
}

impl TryFrom<Value> for bool {
    type Error = &'static str;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        if value.0 == Scalar::ZERO {
            Ok(false)
        } else if value.0 == Scalar::ONE {
            Ok(true)
        } else {
            Err("Value is not zero or one.")
        }
    }
}

impl Add for Value {
    type Output = Value;

    fn add(self, other: Value) -> Value {
        Value(self.0 + other.0)
    }
}

impl Add for &Value {
    type Output = Value;

    fn add(self, rhs: &Value) -> Value {
        Value(self.0 + rhs.0)
    }
}

impl Sub for Value {
    type Output = Value;

    fn sub(self, rhs: Value) -> Value {
        Value(self.0 - rhs.0)
    }
}

impl Hash for Value {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write(self.0.to_bytes().as_ref());
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Randomness(Scalar);

impl Randomness {
    pub fn random(rng: &mut impl RngCore) -> Self {
        Randomness(Scalar::random(rng))
    }
}

impl Add for Randomness {
    type Output = Randomness;

    fn add(self, other: Randomness) -> Randomness {
        Randomness(self.0 + other.0)
    }
}

impl Add for &Randomness {
    type Output = Randomness;

    fn add(self, rhs: &Randomness) -> Randomness {
        Randomness(self.0 + rhs.0)
    }
}

impl Sub for Randomness {
    type Output = Randomness;

    fn sub(self, rhs: Randomness) -> Randomness {
        Randomness(self.0 - rhs.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Commitment(AffinePoint);

#[cfg(test)]
impl Commitment {
    pub(crate) fn random(rng: &mut impl RngCore) -> Self {
        Commitment(ProjectivePoint::random(rng).to_affine())
    }
}

impl Add for Commitment {
    type Output = Commitment;

    fn add(self, other: Commitment) -> Commitment {
        Commitment((self.0.to_curve() + other.0.to_curve()).to_affine())
    }
}

impl Add for &Commitment {
    type Output = Commitment;

    fn add(self, other: &Commitment) -> Commitment {
        Commitment((self.0.to_curve() + other.0.to_curve()).to_affine())
    }
}

impl Sub for Commitment {
    type Output = Commitment;

    fn sub(self, rhs: Commitment) -> Commitment {
        Commitment((self.0.to_curve() - rhs.0.to_curve()).to_affine())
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
            let r = Randomness::random(&mut thread_rng());
            let c = PedersenCommitment::commit_with_randomness(&pp, &Value(Scalar::ONE), &r);
            assert_eq!(
                PedersenCommitment::commit_with_randomness(&pp, &Value(Scalar::ONE), &r),
                c
            )
        }
    }

    /// Tests that C(a1, r1) + C(a2, r2) == C(a1 + a2, r1 + r2).
    #[test]
    fn homomorphic_addition() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        for _ in 0..20 {
            let a1 = Value::from(123);
            let (c1, r1) = PedersenCommitment::commit(&pp, &a1);
            let a2 = Value::from(456);
            let (c2, r2) = PedersenCommitment::commit(&pp, &a2);

            assert!(PedersenCommitment::open(
                &pp,
                &(a1 + a2),
                &(r1 + r2),
                &(c1 + c2)
            ));
        }
    }

    /// Tests that C(a1, r1) - C(a2, r2) == C(a1 - a2, r1 - r2).
    #[test]
    fn homomorphic_subtraction() {
        let pp = PedersenCommitment::generate_public_parameters(256);

        for _ in 0..20 {
            let a1 = Value::from(123);
            let (c1, r1) = PedersenCommitment::commit(&pp, &a1);
            let a2 = Value::from(456);
            let (c2, r2) = PedersenCommitment::commit(&pp, &a2);

            assert!(PedersenCommitment::open(
                &pp,
                &(a1 - a2),
                &(r1 - r2),
                &(c1 - c2)
            ));
        }
    }
}
