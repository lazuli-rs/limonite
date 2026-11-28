// enum and struct constructors used as functions (`.map(Ok)`, `Poll::map(Ok)`), for every representation
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind { Full, Disconnected }
#[derive(Debug, Clone, Copy, PartialEq)]
struct SendError { kind: Kind }
#[derive(Debug, PartialEq)]
struct Pending(std::marker::PhantomData<u8>);
#[derive(Debug)]
struct Wrap(u32);
fn main() {
    let ok: fn(()) -> Result<(), SendError> = Ok;
    let err: fn(SendError) -> Result<(), SendError> = Err;
    println!("{:?} {:?}", ok(()), err(SendError { kind: Kind::Disconnected }));
    let r: std::task::Poll<Result<(), SendError>> = std::task::Poll::Ready(()).map(Ok);
    println!("{:?} {}", r, r.is_ready());
    let v: Vec<Result<(), SendError>> = vec![(), ()].into_iter().map(Ok).collect();
    println!("{:?}", v);
    let p: Vec<Pending> = (0..2).map(|_| std::marker::PhantomData).map(Pending).collect();
    println!("{:?}", p);
    let w: Vec<Wrap> = (1..4).map(Wrap).collect();
    println!("{:?}", w);
    let s: Vec<Option<Kind>> = [Kind::Full, Kind::Disconnected].into_iter().map(Some).collect();
    println!("{:?}", s);
    let e: Vec<Result<u32, ()>> = [(), ()].into_iter().map(Err).collect();
    println!("{:?}", e);
}
