use rustia::{Rustia, RustiaBuilder};
use std::cell::RefCell;

pub const COMMON: &str = include_str!("../../common.luau");
pub const MINIGAME: &str = include_str!("../../minigame.luau");

pub fn make_vm() -> Rustia {
    let mut vm = RustiaBuilder::deterministic().build().expect("build vm");
    vm.load(COMMON).source_name("common.luau").exec().expect("load common");
    vm
}
pub fn tick(vm: &mut Rustia) -> f64 {
    vm.load("return tick()").source_name("tick.luau").eval().expect("tick")
}

thread_local! {
    static VM: RefCell<Option<Rustia>> = const { RefCell::new(None) };
}
#[no_mangle]
pub extern "C" fn spike_tick_once() -> f64 {
    VM.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() { *slot = Some(make_vm()); }
        tick(slot.as_mut().unwrap())
    })
}
#[no_mangle]
pub extern "C" fn spike_run_ticks(n: u32) -> f64 {
    let mut vm = make_vm();
    let mut h = 0.0;
    for _ in 0..n { h = tick(&mut vm); }
    h
}
