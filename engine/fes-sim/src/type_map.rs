//! A hasher for maps keyed by `TypeId`: the id is already a well mixed hash, so the map folds its
//! words instead of running SipHash on every typed lookup. Only used for lookups; no map using it
//! is iterated, so the hasher cannot influence results.
use std::any::TypeId;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
pub struct TypeIdHasher(u64);

impl Hasher for TypeIdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn write_u64(&mut self, v: u64) {
        self.0 ^= v;
    }

    fn write_u128(&mut self, v: u128) {
        self.0 ^= (v as u64) ^ ((v >> 64) as u64);
    }
}

/// A map from a type to a value, looked up without SipHash.
pub type TypeMap<V> = HashMap<TypeId, V, BuildHasherDefault<TypeIdHasher>>;

/// A fast hasher for small integer keys (pairs of `i32`), for sets that are only probed, never
/// iterated, so that its order cannot influence results.
#[derive(Default)]
pub struct IntHasher(u64);

impl Hasher for IntHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u32(&mut self, v: u32) {
        self.write_u64(u64::from(v));
    }

    fn write_i32(&mut self, v: i32) {
        self.write_u64(u64::from(v as u32));
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

/// A set of small integer keys, probed only.
pub type IntSet<K> = std::collections::HashSet<K, BuildHasherDefault<IntHasher>>;

/// A map from small integer keys, probed only.
pub type IntMap<K, V> = HashMap<K, V, BuildHasherDefault<IntHasher>>;
