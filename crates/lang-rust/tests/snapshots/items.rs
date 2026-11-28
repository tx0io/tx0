#![allow(dead_code)]
//! Items of every kind.

extern crate alloc;
extern crate std as core_std;

use std::collections::{BTreeMap, hash_map::{self, Entry}};
use super::*;
pub(crate) use crate::a::b as _;

pub const LIMIT: usize = 10;
const _: () = ();
static mut COUNTER: u32 = 0;
pub(in crate::a) static NAME: &str = "n";

pub struct Unit;
struct Pair(pub u8, pub(crate) i32);
#[derive(Debug, Clone)]
pub struct Point<T: Copy = f64> {
    pub x: T,
    y: T,
}
union Bits {
    int: u32,
    float: f32,
}

enum Shape {
    Empty,
    Circle(f64),
    Rect { w: u32, h: u32 },
    #[default]
    Code = 3,
}

type Map<K> = BTreeMap<K, Vec<u8>>;

pub trait Area: Clone + Send where Self: Sized {
    type Output: Default;
    const SIDES: u8 = 0;
    fn area(&self) -> f64;
    fn name(&self) -> String {
        String::new()
    }
}

unsafe trait Raw {}
auto trait Marker {}

impl<T: Copy> Point<T> {
    pub const fn new(x: T, y: T) -> Self {
        Self { x, y }
    }
    fn by_value(self) {}
    fn by_mut(&mut self) {}
    fn boxed(self: Box<Self>) {}
    fn lifetime<'a>(&'a self) -> &'a T {
        &self.x
    }
}

impl Area for Shape {
    type Output = u8;
    fn area(&self) -> f64 {
        0.0
    }
}

unsafe impl Send for Bits {}
impl !Sync for Unit {}

mod inner {
    pub fn f() {}
}
mod outside;

extern "C" {
    fn abs(x: i32) -> i32;
    static errno: i32;
}

unsafe extern "C" {
    safe fn strlen(s: *const u8) -> usize;
}

pub async fn fetch() {}
pub unsafe extern "C" fn callback(x: i32, ...) {}
async unsafe fn both() {}
