// A conditional whose one side is a 64-bit number and whose other is not (`Ok(u64)` or an `Err`, after `?` folded the
// two returns into one): not a 64-bit local (pairs.rs `ty`), so the Err is not stored as a number. bytes'
// `try_get_int`.
#[derive(Debug, PartialEq)]
struct TooShort { requested: usize, available: usize }

fn fill(src: &mut &[u8], dst: &mut [u8]) -> Result<(), TooShort> {
    if src.len() < dst.len() { return Err(TooShort { requested: dst.len(), available: src.len() }) }
    dst.copy_from_slice(&src[..dst.len()]);
    *src = &src[dst.len()..];
    Ok(())
}
#[inline(never)]
fn get_uint(src: &mut &[u8], n: usize) -> Result<u64, TooShort> {
    let mut buf = [0u8; 8];
    fill(src, &mut buf[8 - n..])?;
    Ok(u64::from_be_bytes(buf))
}
#[inline(never)]
fn get_int(src: &mut &[u8], n: usize) -> Result<i64, TooShort> {
    let v = get_uint(src, n)?;
    let shift = 64 - 8 * n as u32;
    Ok(((v << shift) as i64) >> shift)
}
#[inline(never)]
fn mixed(k: u32, x: u64) -> Result<u64, String> { if k % 3 == 0 { Err(format!("k={k}")) } else { Ok(x ^ (k as u64) << 40) } }

fn main() {
    let mut a: &[u8] = &[0xff, 0xff, 0xff];
    println!("{:?}", get_int(&mut a, 3));
    let mut b: &[u8] = &[0x01, 0x02];
    println!("{:?}", get_int(&mut b, 3));
    let mut c: &[u8] = &[0x7f, 0, 0, 0, 0, 0, 0, 1, 9];
    println!("{:?} {:?}", get_uint(&mut c, 8), c);
    for k in 0..4 { println!("{:?}", mixed(k, u64::MAX - 7)) }
}
