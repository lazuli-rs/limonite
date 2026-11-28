#![allow(dead_code, unused_variables)]
// Stub of a Solid binding: signatures only.
use std::marker::PhantomData;
pub struct Signal<T>(u32, PhantomData<T>);
impl<T> Clone for Signal<T>{fn clone(&self)->Self{*self}} impl<T> Copy for Signal<T>{}
impl<T:'static> Signal<T>{
  pub fn get(self)->T where T:Clone{todo!()} pub fn set(self,_:T){} pub fn update(self,_:impl FnOnce(&mut T)){} pub fn with<R>(self,_:impl FnOnce(&T)->R)->R{todo!()} }
pub fn signal<T:'static>(_:T)->Signal<T>{todo!()}
pub struct El;
pub struct Ev; impl Ev{pub fn value(&self)->String{todo!()}}
pub trait IntoView{} impl IntoView for El{} impl IntoView for &'static str{} impl IntoView for String{} impl<F:Fn()->R+'static,R:IntoView> IntoView for F{} impl<T:IntoView> IntoView for Option<T>{} impl<T:IntoView> IntoView for Vec<T>{}
impl El{ pub fn child(self,_:impl IntoView)->El{self} pub fn class(self,_:&'static str)->El{self} pub fn on_click(self,_:impl FnMut(Ev)+'static)->El{self} pub fn on_input(self,_:impl FnMut(Ev)+'static)->El{self} pub fn value(self,_:impl Fn()->String+'static)->El{self} }
pub fn div()->El{El} pub fn h2()->El{El} pub fn button()->El{El} pub fn p()->El{El} pub fn input()->El{El} pub fn em()->El{El} pub fn ul()->El{El} pub fn li()->El{El}

// The card from the size test.
pub fn card() -> El {
    let count = signal(0);
    let text = signal(String::new());
    div().class("card")
        .child(h2().child("Card"))
        .child(button().on_click(move |_| count.update(|c| *c += 1)).child("Add 1"))
        .child(p().child(move || format!("Count: {}", count.get())))
        .child(input().value(move || text.get()).on_input(move |e| text.set(e.value())))
        .child(move || (count.get() > 3).then(|| em().child("Over 3")))
        .child(ul().child(move || (0..count.get() % 5).map(|k| li().child(move || format!("Row {k}: {}", text.get()))).collect::<Vec<_>>()))
}
// What TypeScript writes as  type State = {kind:"loading"} | {kind:"ok",items:Item[]} | {kind:"err",message:string}
pub struct Item{pub name:String,pub price:u32}
pub enum State{Loading,Ok(Vec<Item>),Err(String)}
pub fn list(s:Signal<State>)->El{ ul().child(move || s.with(|s| match s {
    State::Loading => vec![li().child("Loading")],
    State::Ok(items) => items.iter().map(|i| li().child(format!("{}: {}",i.name,i.price))).collect(),
    State::Err(m) => vec![li().child(m.clone())],
})) }

#[cfg(feature="two_closures")]
pub fn greet(name:String)->El{
    div().child(button().on_click(move |_| println!("{name}")).child("a"))
         .child(button().on_click(move |_| println!("bye {name}")).child("b"))
}
#[cfg(feature="borrow")]
pub fn menu(items:&[Item])->El{ ul().child(move || items.iter().map(|i| li().child(i.name.clone())).collect::<Vec<_>>()) }
