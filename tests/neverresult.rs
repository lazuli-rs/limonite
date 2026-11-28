// Result<Never, ()> (only Err exists, zero-sized) inside enums and Options, as futures' MaybeDone holds it
#[derive(Debug)]
enum Never {}
#[derive(Debug)]
enum MaybeDone<T> { Future(u8), Done(T), Gone }
impl<T> MaybeDone<T> {
    fn take_output(&mut self) -> Option<T> {
        match &*self { MaybeDone::Done(_) => {} MaybeDone::Future(_) | MaybeDone::Gone => return None }
        match std::mem::replace(self, MaybeDone::Gone) { MaybeDone::Done(output) => Some(output), _ => unreachable!() }
    }
}
#[inline(never)]
fn make() -> Result<Never, ()> { Err(()) }
fn main() {
    let mut m: MaybeDone<Result<Never, ()>> = MaybeDone::Future(1);
    println!("{:?}", m.take_output().is_some());
    m = MaybeDone::Done(make());
    let out = m.take_output();
    println!("{:?} {:?}", out.is_some(), m);
    println!("{:?}", out.unwrap().is_err());
    let o: Option<Result<Never, ()>> = Some(Err(()));
    println!("{:?} {:?}", o, std::mem::size_of::<Option<Result<Never, ()>>>());
    let v: Vec<Result<Never, ()>> = vec![make(), make()];
    println!("{}", v.iter().filter(|r| r.is_err()).count());
}
