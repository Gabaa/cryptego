use criterion::{black_box, criterion_group, criterion_main, Criterion};
use rand::thread_rng;
use stratego_p2p_core::commitment::pedersen::{PedersenCommitment, Randomness, Value};
use stratego_p2p_core::commitment::{AdditiveCommitmentScheme, CommitmentScheme};

pub fn criterion_benchmark(c: &mut Criterion) {
    c.bench_function("generate public parameters", |b| {
        b.iter(|| PedersenCommitment::generate_public_parameters(black_box(256)))
    });

    let pp = PedersenCommitment::generate_public_parameters(256);

    c.bench_function("check public parameters", |b| {
        b.iter(|| PedersenCommitment::check_public_parameters(black_box(&pp)))
    });

    let value = Value::from(10);

    c.bench_function("commit (without randomness)", |b| {
        b.iter(|| PedersenCommitment::commit(black_box(&pp), black_box(&value)))
    });

    let randomness = Randomness::random(&mut thread_rng());

    c.bench_function("commit (with randomness)", |b| {
        b.iter(|| {
            PedersenCommitment::commit_with_randomness(
                black_box(&pp),
                black_box(&value),
                black_box(&randomness),
            )
        })
    });

    let c1 = PedersenCommitment::commit(black_box(&pp), black_box(&value)).0;
    let c2 = PedersenCommitment::commit(black_box(&pp), black_box(&value)).0;

    c.bench_function("multiply commitments", |b| {
        b.iter(|| {
            PedersenCommitment::add_commitments(black_box(&pp), black_box(&c1), black_box(&c2))
        })
    });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
